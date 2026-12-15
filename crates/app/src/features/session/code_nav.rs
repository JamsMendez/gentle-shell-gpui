//! Browsing the answers' code cards from the keyboard.
//!
//! The leader then `e` ([`BrowseCodeBlocks`]) moves the keyboard from the
//! composer to the newest code card of the conversation. While browsing, the
//! card the keyboard is on is outlined and kept in view: ↑ / `k` and ↓ / `j`
//! go to the previous and next card (stopping at either end), ↵ / `y` / `c`
//! copy its code, and Esc ([`super::Abort`]) or the same leader keys go back
//! to the composer. A click elsewhere (focus leaving the tab) ends it too.
//! Which cards exist, and in which order, comes from
//! [`gentle_core::transcript::code_cards`], under the key the view draws
//! each card with.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use gpui_kit::component::notification::Notification;
use gpui_kit::*;

use gentle_core::transcript::{Block, Item, adjacent_code_card, last_code_card};

use super::{BrowseCodeBlocks, CopyCodeBlock, NextCodeBlock, PrevCodeBlock, SessionView};
use crate::shared::language;

/// The session's key context while browsing: what [`super::CODE_NAV`]
/// matches.
pub(super) const KEY_CONTEXT: &str = "GentleSession code_nav";

/// A code card's key: its item, its text block and the fence's byte offset.
type CardKey = (usize, usize, usize);

/// Where each code card was drawn in the last frame (window coordinates).
pub(super) type CardBounds = Rc<RefCell<HashMap<CardKey, Bounds<Pixels>>>>;

/// Room left between a revealed card and the viewport's edge.
const REVEAL_MARGIN: f32 = 24.;

/// Frames a card not laid out yet is waited for after scrolling to its item.
const REVEAL_RETRIES: usize = 2;

impl SessionView {
    /// The leader then `e`: browse the code cards from the newest one, or stop
    /// browsing them.
    pub(super) fn browse_code_blocks(
        &mut self,
        _: &BrowseCodeBlocks,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.code_nav.is_some() {
            self.exit_code_nav(window, cx);
            return;
        }
        // A question from the agent keeps the keyboard.
        if !self.extension.dialogs.is_empty() {
            cx.propagate();
            return;
        }
        let Some(card) = last_code_card(&self.transcript.items) else {
            let none = language::text(cx, "session.code_nav.none");
            self.toast(Notification::info(none), cx);
            return;
        };
        window.focus(&self.focus_handle, cx);
        self.select_code_card(card.key, window, cx);
    }

    pub(super) fn next_code_block(
        &mut self,
        _: &NextCodeBlock,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.step_code_card(true, window, cx);
    }

    pub(super) fn prev_code_block(
        &mut self,
        _: &PrevCodeBlock,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.step_code_card(false, window, cx);
    }

    /// Copy the code of the card the keyboard is on; browsing goes on.
    pub(super) fn copy_code_block(
        &mut self,
        _: &CopyCodeBlock,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(key) = self.code_nav else {
            return;
        };
        if let Some(code) = self.code_card_text(key) {
            self.copy_text(code, cx);
        }
    }

    /// Stop browsing: the keyboard goes back to the composer.
    pub(super) fn exit_code_nav(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.set_code_nav(None);
        self.focus_composer(window, cx);
        cx.notify();
    }

    /// The card before or after the current one; past either end it stays.
    fn step_code_card(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(from) = self.code_nav else {
            return;
        };
        let key =
            adjacent_code_card(&self.transcript.items, from, forward).map_or(from, |card| card.key);
        self.select_code_card(key, window, cx);
    }

    fn select_code_card(&mut self, key: CardKey, window: &mut Window, cx: &mut Context<Self>) {
        self.set_code_nav(Some(key));
        cx.notify();
        self.reveal_code_card(key, REVEAL_RETRIES, window, cx);
    }

    /// The code inside the card at `key` (without its fences), as its copy
    /// button would copy it.
    fn code_card_text(&self, key: CardKey) -> Option<String> {
        use gpui_kit::base::text::editor_host::{BlockNode, parse_markdown};
        let (ix, block, _) = key;
        let card = gentle_core::transcript::item_code_cards(ix, self.transcript.items.get(ix)?)
            .into_iter()
            .find(|card| card.key == key)?;
        let Item::Assistant { blocks, .. } = self.transcript.items.get(ix)? else {
            return None;
        };
        let Block::Text(text) = blocks.get(block)? else {
            return None;
        };
        let source = text.get(card.range)?;
        parse_markdown(source, Default::default())
            .ok()?
            .into_iter()
            .find_map(|node| match node {
                BlockNode::CodeBlock(block) => Some(block.code().to_string()),
                _ => None,
            })
    }

    /// Scroll the card at `key` into view: nothing when it already shows
    /// whole, else its top just below the viewport's top (when above, or
    /// taller than the viewport) or its bottom just above the viewport's
    /// bottom. A card not drawn yet first brings its item's row in, and is
    /// looked for again on the next frames.
    fn reveal_code_card(
        &mut self,
        key: CardKey,
        retries: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.code_nav != Some(key) {
            return;
        }
        let state = self.list.state();
        // Row 0 is the conversation's header.
        let row = key.0 + 1;
        let card = self.code_card_bounds.borrow().get(&key).copied();
        if let (Some(card), Some(_)) = (card, state.bounds_for_item(row)) {
            let viewport = state.viewport_bounds();
            let margin = px(REVEAL_MARGIN);
            let fits = card.size.height <= viewport.size.height - margin * 2.;
            let delta = if card.top() >= viewport.top() && card.bottom() <= viewport.bottom() {
                None
            } else if card.top() < viewport.top() || !fits {
                Some(card.top() - (viewport.top() + margin))
            } else {
                Some(card.bottom() - (viewport.bottom() - margin))
            };
            if let Some(delta) = delta {
                state.scroll_by(delta);
                cx.notify();
            }
            return;
        }
        state.scroll_to(ListOffset {
            item_ix: row,
            offset_in_item: px(0.),
        });
        cx.notify();
        if retries > 0 {
            cx.on_next_frame(window, move |this, window, cx| {
                this.reveal_code_card(key, retries - 1, window, cx);
            });
        }
    }
}
