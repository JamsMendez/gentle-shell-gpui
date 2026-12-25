//! Vi (copy) mode of a terminal pane: the keys move a cursor over the
//! screen and its history, select, copy and search, and none reaches the
//! shell. [`ViKeys`](gentle_core::terminal_vi::ViKeys) tells what each key
//! means; this carries it out on the terminal.

use gentle_core::terminal_vi::{Command, Direction, Key, Motion, SelectionKind};
use gpui_kit::*;
use rio_vt::crosswords::grid::{Dimensions as _, Scroll};
use rio_vt::crosswords::pos::{Boundary, Column, Direction as Way, Line, Pos as GridPoint, Side};
use rio_vt::crosswords::search::RegexSearch;
use rio_vt::crosswords::vi_mode::ViMotion;
use rio_vt::crosswords::{Crosswords, Mode};
use rio_vt::selection::{Selection, SelectionType};

use super::{Listener, PADDING, TerminalView, keys};
use crate::shared::{language, ui};

impl TerminalView {
    /// Whether vi mode is on.
    pub(super) fn vi_active(&self) -> bool {
        self.term.lock().mode().contains(Mode::VI)
    }

    /// Leader `y`: vi mode on or off.
    pub(super) fn toggle_vi_mode(
        &mut self,
        _: &keys::ToggleViMode,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.vi_active() {
            self.leave_vi();
        } else {
            self.drop_first_interrupt(cx);
            self.vi_keys.reset();
            self.vi_no_match = false;
            let mut term = self.term.lock();
            term.selection = None;
            term.toggle_vi_mode();
        }
        cx.notify();
    }

    /// Esc, bound in vi mode so the workspace doesn't take it.
    pub(super) fn vi_escape(&mut self, _: &keys::ViEscape, _: &mut Window, cx: &mut Context<Self>) {
        self.vi_press(
            Key {
                name: "escape",
                text: None,
                ctrl: false,
            },
            cx,
        );
    }

    /// A key pressed in vi mode: what it types (a shifted letter as its
    /// capital), when it types something without Ctrl, Alt or the command
    /// key.
    pub(super) fn vi_key_down(&mut self, ks: &Keystroke, cx: &mut Context<Self>) {
        let m = &ks.modifiers;
        let typed = !m.control && !m.platform && !m.alt && !m.function;
        let single = (typed && ks.key.chars().count() == 1).then(|| {
            if m.shift {
                ks.key.to_uppercase()
            } else {
                ks.key.clone()
            }
        });
        let text = if typed {
            ks.key_char
                .as_deref()
                .filter(|text| !text.is_empty())
                .or(single.as_deref())
        } else {
            None
        };
        self.vi_press(
            Key {
                name: &ks.key,
                text,
                ctrl: m.control,
            },
            cx,
        );
    }

    fn vi_press(&mut self, key: Key<'_>, cx: &mut Context<Self>) {
        let command = self.vi_keys.press(key);
        self.vi_no_match = false;
        match command {
            Command::None | Command::SearchEdit | Command::SearchCancel => {}
            Command::Move(motion, count) => self.vi_move(motion, count),
            Command::ToggleSelection(kind) => self.vi_toggle_selection(kind),
            Command::Yank => {
                self.vi_yank(cx);
                self.leave_vi();
            }
            Command::Escape => {
                let dropped = self.term.lock().selection.take().is_some();
                if !dropped {
                    self.leave_vi();
                }
            }
            Command::Exit => self.leave_vi(),
            Command::Search { query, direction } => self.vi_search(&query, direction),
        }
        cx.notify();
    }

    /// Leave vi mode: the keys go to the shell again and the view returns
    /// to the live screen.
    fn leave_vi(&mut self) {
        self.vi_keys.reset();
        self.vi_no_match = false;
        let mut term = self.term.lock();
        if term.mode().contains(Mode::VI) {
            term.toggle_vi_mode();
        }
        term.selection = None;
        term.scroll_display(Scroll::Bottom);
    }

    fn vi_move(&mut self, motion: Motion, count: usize) {
        move_cursor(&mut self.term.lock(), motion, count);
    }

    /// `v`, `V`, Ctrl+V: start a selection of that kind at the vi cursor,
    /// drop it (the same kind again) or change its kind.
    fn vi_toggle_selection(&mut self, kind: SelectionKind) {
        let ty = match kind {
            SelectionKind::Char => SelectionType::Simple,
            SelectionKind::Line => SelectionType::Lines,
            SelectionKind::Block => SelectionType::Block,
        };
        let mut term = self.term.lock();
        let point = term.vi_mode_cursor.pos;
        match term.selection.as_ref().map(|selection| selection.ty) {
            Some(current) if current == ty => term.selection = None,
            Some(_) => {
                if let Some(selection) = term.selection.as_mut() {
                    selection.ty = ty;
                    selection.include_all();
                }
            }
            None => {
                // A selection that is not empty follows the vi cursor.
                let mut selection = Selection::new(ty, point, Side::Left);
                selection.include_all();
                term.selection = Some(selection);
            }
        }
    }

    /// `y`: the selection (the vi cursor's line when there is none) to the
    /// clipboard.
    fn vi_yank(&mut self, cx: &mut Context<Self>) {
        let text = {
            let mut term = self.term.lock();
            if term.selection.is_none() {
                let point = term.vi_mode_cursor.pos;
                let mut line = Selection::new(SelectionType::Lines, point, Side::Left);
                line.include_all();
                term.selection = Some(line);
            }
            term.selection_to_string()
        };
        if let Some(text) = text.filter(|text| !text.is_empty()) {
            cx.write_to_clipboard(ClipboardItem::new_string(text));
        }
    }

    /// Move the vi cursor to the next match of `query` (a regular
    /// expression, or its plain text when it isn't one) from the cursor,
    /// wrapping around; nothing found leaves it and says so.
    fn vi_search(&mut self, query: &str, direction: Direction) {
        self.vi_no_match = !search(&mut self.term.lock(), query, direction);
    }

    /// The VI badge at the pane's bottom left, with the open search prompt
    /// or a search that found nothing.
    pub(super) fn vi_badge(&self, cx: &App) -> Div {
        let badge = div()
            .absolute()
            .bottom(rems(PADDING / 16.))
            .left(rems(PADDING / 16.))
            .flex()
            .items_center()
            .gap_1()
            .child(ui::chip(
                language::text(cx, "terminal.vi.badge"),
                ui::accent(),
            ));
        if let Some(prompt) = self.vi_keys.prompt() {
            let lead = match prompt.direction {
                Direction::Forward => '/',
                Direction::Backward => '?',
            };
            badge.child(ui::chip(format!("{lead}{}", prompt.query), ui::fg()))
        } else if self.vi_no_match {
            badge.child(ui::chip(
                language::text(cx, "terminal.vi.no_match"),
                ui::warning(),
            ))
        } else {
            badge
        }
    }
}

/// Move the vi cursor, scrolling the view so it stays in sight (a motion
/// alone never scrolls).
fn move_cursor(term: &mut Crosswords<Listener>, motion: Motion, count: usize) {
    let count = count.clamp(1, i32::MAX as usize) as i32;
    let half = (term.screen_lines() as i32 / 2).max(1);
    let whole = (term.screen_lines() as i32).max(1);
    let page = match motion {
        Motion::HalfPageUp => Some(half),
        Motion::HalfPageDown => Some(-half),
        Motion::PageUp => Some(whole),
        Motion::PageDown => Some(-whole),
        _ => None,
    };
    if let Some(lines) = page {
        let lines = lines.saturating_mul(count);
        let cursor = term.vi_mode_cursor.scroll(&*term, lines);
        term.scroll_display(Scroll::Delta(lines));
        term.vi_goto_pos(cursor.pos);
        return;
    }
    let jump = match motion {
        Motion::Top => Some(GridPoint::new(term.topmost_line(), Column(0))),
        Motion::Bottom => Some(GridPoint::new(last_line(term), Column(0))),
        _ => None,
    };
    if let Some(point) = jump {
        term.vi_goto_pos(point);
        return;
    }
    let Some((motion, repeats)) = vi_motion(motion) else {
        return;
    };
    let repeats = if repeats { count } else { 1 };
    for _ in 0..repeats {
        let before = term.vi_mode_cursor.pos;
        term.vi_motion(motion);
        if term.vi_mode_cursor.pos == before {
            break;
        }
    }
    let point = term.vi_mode_cursor.pos;
    term.scroll_to_pos(point);
}

/// Move the vi cursor to the next match of `query` (a regular expression, or
/// its plain text when it isn't one) from the cursor, wrapping around and
/// scrolling the view to it; whether one was found (nothing found leaves the
/// cursor where it was).
fn search(term: &mut Crosswords<Listener>, query: &str, direction: Direction) -> bool {
    let regex = RegexSearch::new(query).or_else(|_| RegexSearch::new(&regex::escape(query)));
    let Ok(mut regex) = regex else {
        return false;
    };
    let cursor = term.vi_mode_cursor.pos;
    let (origin, way) = match direction {
        Direction::Forward => (cursor.add(&*term, Boundary::None, 1), Way::Right),
        Direction::Backward => (cursor.sub(&*term, Boundary::None, 1), Way::Left),
    };
    match term.search_next(&mut regex, origin, way, Side::Left, None) {
        Some(found) => {
            term.vi_goto_pos(*found.start());
            true
        }
        None => false,
    }
}

/// The terminal's motion for a vi motion, and whether a count repeats it;
/// `None` for the jumps and pages [`TerminalView::vi_move`] does itself.
fn vi_motion(motion: Motion) -> Option<(ViMotion, bool)> {
    Some(match motion {
        Motion::Up => (ViMotion::Up, true),
        Motion::Down => (ViMotion::Down, true),
        Motion::Left => (ViMotion::Left, true),
        Motion::Right => (ViMotion::Right, true),
        Motion::LineStart => (ViMotion::First, false),
        Motion::FirstNonBlank => (ViMotion::FirstOccupied, false),
        Motion::LineEnd => (ViMotion::Last, false),
        Motion::WordForward => (ViMotion::SemanticRight, true),
        Motion::WordBackward => (ViMotion::SemanticLeft, true),
        Motion::WordEnd => (ViMotion::SemanticRightEnd, true),
        Motion::BigWordForward => (ViMotion::WordRight, true),
        Motion::BigWordBackward => (ViMotion::WordLeft, true),
        Motion::BigWordEnd => (ViMotion::WordRightEnd, true),
        Motion::ScreenTop => (ViMotion::High, false),
        Motion::ScreenMiddle => (ViMotion::Middle, false),
        Motion::ScreenBottom => (ViMotion::Low, false),
        Motion::Bracket => (ViMotion::Bracket, false),
        Motion::ParagraphUp => (ViMotion::ParagraphUp, true),
        Motion::ParagraphDown => (ViMotion::ParagraphDown, true),
        Motion::Top
        | Motion::Bottom
        | Motion::HalfPageUp
        | Motion::HalfPageDown
        | Motion::PageUp
        | Motion::PageDown => return None,
    })
}

/// Where `G` goes: the last line with output, or the shell's cursor's line
/// when it is lower (blank rows below a short output are skipped).
fn last_line(term: &Crosswords<Listener>) -> Line {
    let cursor = term.grid.cursor.pos.row;
    let mut line = term.bottommost_line();
    while line > cursor && term.grid[line].is_clear() {
        line -= 1;
    }
    line
}

#[cfg(all(test, any(target_os = "linux", target_os = "macos")))]
mod tests {
    use gpui_kit::{
        Entity, Focusable as _, Modifiers, MouseButton, TestAppContext, VisualTestContext, point,
        px,
    };
    use rio_vt::crosswords::pos::{Column, Line, Pos as GridPoint};
    use rio_vt::performer::handler::Processor;

    use super::super::{TerminalView, WRITTEN, keys};

    fn silent_shell() -> (String, Vec<String>) {
        (
            "/bin/sh".to_string(),
            vec!["-c".to_string(), "exec sleep 30".to_string()],
        )
    }

    /// A focused terminal with the app's keys, showing three lines (the
    /// cursor after `$ ` on the third), and nothing sent to its shell yet.
    fn terminal(cx: &mut TestAppContext) -> (Entity<TerminalView>, VisualTestContext) {
        cx.executor().allow_parking();
        cx.update(gpui_kit::init);
        cx.update(|cx| crate::app::bind_keys_from(gentle_core::keymap::Keymap::default(), cx));
        let (view, cx) = cx.add_window_view(|window, cx| {
            TerminalView::with_shell(std::env::temp_dir(), silent_shell, window, cx)
        });
        let mut cx = cx.clone();
        cx.update(|window, cx| {
            window.activate_window();
            view.focus_handle(cx).focus(window, cx);
        });
        cx.run_until_parked();
        cx.update(|window, cx| {
            let _ = window.draw(cx);
        });
        cx.run_until_parked();
        view.update(&mut cx, |view, _| {
            let mut parser = Processor::default();
            parser.advance(&mut *view.term.lock(), b"hello world\r\nfoo bar\r\n$ ");
        });
        WRITTEN.with(|written| written.borrow_mut().clear());
        (view, cx)
    }

    fn written() -> Vec<u8> {
        WRITTEN.with(|written| written.borrow().clone())
    }

    fn vi_on(view: &Entity<TerminalView>, cx: &mut VisualTestContext) -> bool {
        view.read_with(&*cx, |view, _| view.vi_active())
    }

    fn vi_cursor(view: &Entity<TerminalView>, cx: &mut VisualTestContext) -> GridPoint {
        view.read_with(&*cx, |view, _| view.term.lock().vi_mode_cursor.pos)
    }

    fn has_selection(view: &Entity<TerminalView>, cx: &mut VisualTestContext) -> bool {
        view.read_with(&*cx, |view, _| view.term.lock().selection.is_some())
    }

    fn clipboard(cx: &mut VisualTestContext) -> Option<String> {
        cx.update(|_, cx| cx.read_from_clipboard().and_then(|item| item.text()))
    }

    /// Leader `y` turns vi mode on in the focused terminal, and off again.
    #[gpui::test]
    fn leader_y_toggles_vi_mode(cx: &mut TestAppContext) {
        let (view, mut cx) = terminal(cx);
        cx.simulate_keystrokes("ctrl-space y");
        assert!(vi_on(&view, &mut cx), "leader y did not turn vi mode on");
        cx.simulate_keystrokes("ctrl-space y");
        assert!(!vi_on(&view, &mut cx), "leader y did not turn vi mode off");
        assert_eq!(written(), b"");
    }

    /// In vi mode the keys move the vi cursor and none reaches the shell:
    /// letters, Enter, Tab, a paste.
    #[gpui::test]
    fn vi_keys_move_the_cursor_and_never_reach_the_shell(cx: &mut TestAppContext) {
        let (view, mut cx) = terminal(cx);
        cx.dispatch_action(keys::ToggleViMode);
        assert_eq!(
            vi_cursor(&view, &mut cx),
            GridPoint::new(Line(2), Column(2))
        );
        cx.simulate_keystrokes("k");
        assert_eq!(
            vi_cursor(&view, &mut cx),
            GridPoint::new(Line(1), Column(2))
        );
        cx.simulate_keystrokes("0 2 l");
        assert_eq!(
            vi_cursor(&view, &mut cx),
            GridPoint::new(Line(1), Column(2))
        );
        cx.simulate_keystrokes("a x enter tab space");
        cx.dispatch_action(keys::Paste);
        assert!(vi_on(&view, &mut cx));
        assert_eq!(written(), b"", "a key in vi mode reached the shell");
    }

    /// In vi mode the mouse is the pane's, even over a program that asked for
    /// it: a drag selects, and neither it nor a plain move is reported.
    #[gpui::test]
    fn the_mouse_in_vi_mode_never_reaches_the_program(cx: &mut TestAppContext) {
        let (view, mut cx) = terminal(cx);
        view.update(&mut cx, |view, _| {
            let mut parser = Processor::default();
            parser.advance(&mut *view.term.lock(), b"\x1b[?1003h\x1b[?1006h");
        });
        cx.dispatch_action(keys::ToggleViMode);
        let area = cx.debug_bounds("terminal-input").expect("the terminal");
        let from = area.origin + point(px(30.), px(20.));
        let to = area.origin + point(px(90.), px(20.));
        cx.simulate_mouse_move(from, None, Modifiers::none());
        cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
        cx.simulate_mouse_move(to, Some(MouseButton::Left), Modifiers::none());
        cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
        assert_eq!(written(), b"", "the mouse in vi mode reached the program");
        assert!(has_selection(&view, &mut cx), "the drag selected nothing");
    }

    /// Ctrl+C leaves vi mode, sends the shell nothing and arms no close.
    #[gpui::test]
    fn ctrl_c_leaves_vi_mode_and_sends_nothing(cx: &mut TestAppContext) {
        let (view, mut cx) = terminal(cx);
        cx.dispatch_action(keys::ToggleViMode);
        cx.simulate_keystrokes("ctrl-c");
        assert!(!vi_on(&view, &mut cx), "Ctrl+C did not leave vi mode");
        assert_eq!(written(), b"", "Ctrl+C in vi mode reached the shell");
        let armed = view.read_with(&cx, |view, _| view.double_interrupt.armed());
        assert_eq!(armed, None);
    }

    /// `v`, a motion and `y` copy the selection and leave vi mode; `y`
    /// with nothing selected copies the cursor's line.
    #[gpui::test]
    fn v_a_motion_and_y_copy_the_selection(cx: &mut TestAppContext) {
        let (view, mut cx) = terminal(cx);
        cx.dispatch_action(keys::ToggleViMode);
        cx.simulate_keystrokes("g g v e y");
        assert_eq!(clipboard(&mut cx).as_deref(), Some("hello"));
        assert!(!vi_on(&view, &mut cx), "y did not leave vi mode");
        assert!(!has_selection(&view, &mut cx));
        cx.dispatch_action(keys::ToggleViMode);
        cx.simulate_keystrokes("k y");
        assert_eq!(
            clipboard(&mut cx).as_deref().map(str::trim_end),
            Some("foo bar")
        );
        assert_eq!(written(), b"");
    }

    /// Esc drops a selection and stays in vi mode; Esc again leaves it.
    #[gpui::test]
    fn escape_drops_the_selection_then_leaves(cx: &mut TestAppContext) {
        let (view, mut cx) = terminal(cx);
        cx.dispatch_action(keys::ToggleViMode);
        cx.simulate_keystrokes("v h");
        assert!(has_selection(&view, &mut cx));
        cx.simulate_keystrokes("escape");
        assert!(!has_selection(&view, &mut cx), "Esc kept the selection");
        assert!(vi_on(&view, &mut cx), "Esc with a selection left vi mode");
        cx.simulate_keystrokes("escape");
        assert!(!vi_on(&view, &mut cx), "Esc without a selection stayed");
        assert_eq!(written(), b"");
    }

    /// `/foo` Enter moves the vi cursor to the match (wrapping past the
    /// end), `?hel` Enter searches back, and `n` repeats the last search.
    #[gpui::test]
    fn search_moves_the_cursor_to_the_match(cx: &mut TestAppContext) {
        let (view, mut cx) = terminal(cx);
        cx.dispatch_action(keys::ToggleViMode);
        cx.simulate_keystrokes("/ f o o enter");
        assert_eq!(
            vi_cursor(&view, &mut cx),
            GridPoint::new(Line(1), Column(0))
        );
        cx.simulate_keystrokes("? w o r enter");
        assert_eq!(
            vi_cursor(&view, &mut cx),
            GridPoint::new(Line(0), Column(6))
        );
        cx.simulate_keystrokes("/ o enter");
        assert_eq!(
            vi_cursor(&view, &mut cx),
            GridPoint::new(Line(0), Column(7))
        );
        cx.simulate_keystrokes("n");
        assert_eq!(
            vi_cursor(&view, &mut cx),
            GridPoint::new(Line(1), Column(1))
        );
        cx.simulate_keystrokes("/ z z z enter");
        assert_eq!(
            vi_cursor(&view, &mut cx),
            GridPoint::new(Line(1), Column(1))
        );
        assert!(view.read_with(&cx, |view, _| view.vi_no_match));
        assert!(vi_on(&view, &mut cx));
        assert_eq!(written(), b"");
    }

    /// A path dropped on the pane in vi mode is not typed into the shell:
    /// every write of the user's goes through the same gate as the keys.
    #[gpui::test]
    fn a_drop_in_vi_mode_never_reaches_the_shell(cx: &mut TestAppContext) {
        let (view, mut cx) = terminal(cx);
        cx.dispatch_action(keys::ToggleViMode);
        let paths = [std::env::temp_dir().join("dropped.txt")];
        cx.update(|window, cx| view.update(cx, |view, cx| view.drop_paths(&paths, window, cx)));
        cx.run_until_parked();
        assert!(vi_on(&view, &mut cx));
        assert_eq!(written(), b"", "a drop in vi mode reached the shell");
    }

    /// With vi mode off a typed key still reaches the shell and Ctrl+C
    /// still interrupts.
    #[gpui::test]
    fn without_vi_mode_keys_still_reach_the_shell(cx: &mut TestAppContext) {
        let (_view, mut cx) = terminal(cx);
        cx.simulate_keystrokes("a ctrl-c");
        assert_eq!(written(), b"a\x03");
    }
}

/// Vi mode on the engine alone, so it runs on every system: a terminal of
/// 20 x 4 cells whose history holds `l0` to `l8` above `l9`, `l10`, `l11`
/// and the shell's cursor on the last screen line.
#[cfg(test)]
mod engine_tests {
    use gentle_core::terminal_vi::{Direction, Motion};
    use rio_vt::crosswords::Crosswords;
    use rio_vt::crosswords::pos::{Column, Line, Pos};

    use super::super::Listener;
    use super::super::tests::term_with;
    use super::{move_cursor, search};

    fn history() -> Crosswords<Listener> {
        let text: String = (0..12).map(|n| format!("l{n}\r\n")).collect();
        let mut term = term_with(text.as_bytes());
        term.toggle_vi_mode();
        term
    }

    /// Where the vi cursor is, and how far the view is scrolled back.
    fn at(term: &Crosswords<Listener>) -> (Pos, usize) {
        (term.vi_mode_cursor.pos, term.display_offset())
    }

    fn pos(row: i32, col: usize) -> Pos {
        Pos::new(Line(row), Column(col))
    }

    /// `gg` goes to the history's first line and scrolls the view to it;
    /// `G` comes back to the shell's line and the live screen.
    #[test]
    fn top_and_bottom_scroll_the_view_with_the_cursor() {
        let mut term = history();
        assert_eq!(at(&term), (pos(3, 0), 0));
        move_cursor(&mut term, Motion::Top, 1);
        assert_eq!(at(&term), (pos(-9, 0), 9));
        move_cursor(&mut term, Motion::Bottom, 1);
        assert_eq!(at(&term), (pos(3, 0), 0));
    }

    /// Pages move the view and the cursor together, a count multiplies
    /// them, and neither goes past the history's ends.
    #[test]
    fn pages_move_the_view_and_the_cursor_and_stop_at_the_ends() {
        let mut term = history();
        move_cursor(&mut term, Motion::PageUp, 1);
        assert_eq!(at(&term), (pos(-1, 0), 4));
        move_cursor(&mut term, Motion::PageUp, 3);
        assert_eq!(at(&term), (pos(-9, 0), 9));
        move_cursor(&mut term, Motion::HalfPageDown, 1);
        assert_eq!(at(&term), (pos(-7, 0), 7));
        move_cursor(&mut term, Motion::PageDown, 5);
        assert_eq!(at(&term).1, 0);
        assert_eq!(term.vi_mode_cursor.pos.row, Line(3));
    }

    /// A match up in the history scrolls the view to it; a search wraps
    /// past the end; nothing found leaves the cursor and the view.
    #[test]
    fn search_reaches_into_the_history_and_wraps() {
        let mut term = history();
        assert!(search(&mut term, "l3", Direction::Backward));
        assert_eq!(at(&term), (pos(-6, 0), 6));
        // `l1` is on `l10`, `l11`, then (wrapping) on `l1` itself.
        assert!(search(&mut term, "l1", Direction::Forward));
        assert_eq!(term.vi_mode_cursor.pos, pos(1, 0));
        assert!(search(&mut term, "l1", Direction::Forward));
        assert_eq!(term.vi_mode_cursor.pos, pos(2, 0));
        assert!(search(&mut term, "l1", Direction::Forward));
        assert_eq!(at(&term), (pos(-8, 0), 8));
        assert!(!search(&mut term, "zzz", Direction::Forward));
        assert_eq!(at(&term), (pos(-8, 0), 8));
    }
}
