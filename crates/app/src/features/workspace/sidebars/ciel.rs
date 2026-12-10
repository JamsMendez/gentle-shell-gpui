//! The Ciel scene at the foot of the expanded sidebar, below Agent and
//! Terminal: the scene of the active tab's agent (`gentle_core::ciel`), or
//! the idle one when no agent is focused there. One web view shows it and
//! loads the next scene when the tab or the agent's state changes; it only
//! exists while the block is drawn (Configuration › Appearance › Workspace
//! › Ciel scene, an expanded sidebar with room for it).
//!
//! The native view draws above GPUI, so it steps aside while anything
//! covers the window (screens, dialogs, menus, popovers, drags, toasts),
//! while the sidebar slides, and while a tile's tooltip or a floating
//! browser card overlaps it. It is only to look at: a click on it never
//! takes the keyboard from the app.

use std::cell::Cell;
use std::rc::Rc;

use gentle_core::ciel::{BLOCK_PAD, Scene, block_side};

use super::*;
use crate::features::browser::WebSurface;

/// The block's padding across, each side (`px_2`), at 100 %.
const BLOCK_INSET: f32 = 8.;

/// Bounds measured during a frame's prepaint, read when it paints or when
/// the next frame is laid out.
type Measured = Rc<Cell<Option<Bounds<Pixels>>>>;

#[derive(Default)]
pub(in super::super) struct CielBlock {
    /// The scene's page and the scene it loads, while the block is drawn.
    surface: Option<(Entity<WebSurface>, Scene)>,
    /// The workspace list's area as last laid out (the room above the tiles).
    list: Measured,
    /// The block's side this frame (at 100 %); `None` when it isn't drawn.
    side: Rc<Cell<Option<f32>>>,
    /// Something covers the window this frame: the page steps aside.
    concealed: bool,
    /// The Agent or Terminal tile's tooltip, drawn this frame.
    tooltip: Measured,
}

/// The block's side for a list area measured at `list`, given the block
/// drawn in that same layout (`drawn`): the room is the list's own plus
/// the block's, so the answer doesn't flip once the block takes it.
fn fit(list: Option<Bounds<Pixels>>, drawn: Option<f32>, rem: Pixels) -> Option<f32> {
    let list = list?;
    let scale = f32::from(rem) / 16.;
    let width = f32::from(list.size.width) / scale - 2. * BLOCK_INSET;
    let room = f32::from(list.size.height) / scale + drawn.map_or(0., |side| side + BLOCK_PAD);
    block_side(width, room)
}

impl Workspace {
    /// The scene the sidebar shows: the active tab's focused pane's, idle
    /// for a terminal or any other pane, and with no tab.
    pub(in super::super) fn active_ciel_scene(&self) -> Scene {
        self.focused_pane()
            .and_then(|id| self.panes.get(&id))
            .map_or(Scene::Idle, |pane| pane.scene)
    }

    /// Decide this frame's block before the sidebar draws. `listed`: the
    /// expanded sidebar is drawn (not the compact rail); `concealed`:
    /// something covers the window or the sidebar is moving. A hidden block
    /// drops its page, so nothing keeps rendering.
    pub(in super::super) fn sync_ciel(
        &mut self,
        listed: bool,
        concealed: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let side = (listed && crate::features::ciel::shown(cx))
            .then(|| {
                fit(
                    self.ciel.list.get(),
                    self.ciel.side.get(),
                    window.rem_size(),
                )
            })
            .flatten();
        self.ciel.side.set(side);
        self.ciel.concealed = concealed;
        if side.is_none() {
            if let Some((surface, _)) = self.ciel.surface.take() {
                surface.update(cx, |surface, cx| surface.hide(cx));
            }
            return;
        }
        let scene = self.active_ciel_scene();
        match &mut self.ciel.surface {
            Some((surface, shown)) => {
                if *shown != scene {
                    *shown = scene;
                    let url = crate::features::ciel::scene_url(scene);
                    surface.update(cx, |surface, cx| surface.navigate(url, cx));
                }
                // Decorative: a page that took the keyboard (macOS) gives it
                // back to the app.
                if surface.read(cx).has_keyboard() {
                    crate::features::browser::reclaim_keyboard(window);
                }
            }
            None => {
                let url = crate::features::ciel::scene_url(scene);
                self.ciel.surface = Some((cx.new(|_| WebSurface::ciel(url)), scene));
            }
        }
    }

    /// Measures the workspace list's area (put it inside that area): a
    /// change that adds or removes the block draws the next frame.
    pub(super) fn measure_ciel_room(&self, cx: &App) -> impl IntoElement + use<> {
        let wanted = crate::features::ciel::shown(cx);
        let list = self.ciel.list.clone();
        let side = self.ciel.side.clone();
        let tooltip = self.ciel.tooltip.clone();
        canvas(
            move |bounds, window, _| {
                // The tiles' tooltip is laid out after the window's root.
                tooltip.set(None);
                let before = list.replace(Some(bounds));
                if wanted
                    && before != Some(bounds)
                    && fit(Some(bounds), side.get(), window.rem_size()) != side.get()
                {
                    window.on_next_frame(|window, _| window.refresh());
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0()
    }

    /// Where the tiles' tooltips report themselves.
    pub(super) fn ciel_tooltip(&self) -> Measured {
        self.ciel.tooltip.clone()
    }

    /// The block, when this frame has one ([`Self::sync_ciel`]).
    pub(super) fn ciel_block(&self, cx: &App) -> Option<AnyElement> {
        let side = self.ciel.side.get()?;
        let surface = self
            .ciel
            .surface
            .as_ref()
            .map(|(surface, _)| surface.clone());
        let concealed = self.ciel.concealed;
        let tooltip = self.ciel.tooltip.clone();
        let cards = self.floating_card_geometry(cx);
        let cover = surface.clone();
        Some(
            div()
                .flex_none()
                .px(rems(BLOCK_INSET / 16.))
                .pb(rems(BLOCK_PAD / 16.))
                .child(
                    div()
                        .id("sidebar-ciel-scene")
                        .debug_selector(|| "sidebar-ciel-scene".into())
                        .relative()
                        .w_full()
                        .h(rems(side / 16.))
                        .rounded_lg()
                        .bg(ui::well())
                        .overflow_hidden()
                        // Before the page: by paint, this frame's tooltip
                        // and cards are measured.
                        .child(
                            canvas(
                                |_, _, _| {},
                                move |bounds, _, _, cx| {
                                    let Some(surface) = &cover else {
                                        return;
                                    };
                                    let over = |rect: Option<Bounds<Pixels>>| {
                                        rect.is_some_and(|rect| rect.intersects(&bounds))
                                    };
                                    let overlapped = over(tooltip.get())
                                        || cards.iter().any(|card| over(card.card.get()));
                                    surface.update(cx, |surface, cx| {
                                        surface.set_covered(concealed || overlapped, cx)
                                    });
                                },
                            )
                            .absolute()
                            .inset_0(),
                        )
                        .children(surface),
                )
                .into_any_element(),
        )
    }

    /// Wrap a tile's tooltip so the block knows where it draws.
    pub(in super::super) fn measured_tooltip(
        tip: AnyView,
        into: Measured,
        cx: &mut App,
    ) -> AnyView {
        cx.new(|_| MeasuredTooltip { tip, into }).into()
    }

    #[cfg(test)]
    pub(in super::super) fn ciel_page(&self) -> Option<(Entity<WebSurface>, Scene)> {
        self.ciel.surface.clone()
    }

    #[cfg(test)]
    pub(in super::super) fn set_ciel_room(&self, list: Bounds<Pixels>) {
        self.ciel.list.set(Some(list));
    }
}

/// GPUI's tooltip, as placed, measured where it draws.
struct MeasuredTooltip {
    tip: AnyView,
    into: Measured,
}

impl Render for MeasuredTooltip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let into = self.into.clone();
        div().relative().child(self.tip.clone()).child(
            canvas(move |bounds, _, _| into.set(Some(bounds)), |_, _, _, _| {})
                .absolute()
                .inset_0(),
        )
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use gentle_core::ciel::Scene;
    use gpui_kit::{AppContext as _, Bounds, Context, TestAppContext, Window, point, px, size};

    use super::super::super::tab_panel::tests::with_workspace;
    use super::super::super::{Invisible, Space, Workspace};
    use crate::shared::pane::{PaneId, PaneItem, PaneKind};

    /// A tab holding one file pane, shown.
    fn file_tab(
        ws: &mut Workspace,
        name: &'static str,
        window: &mut Window,
        cx: &mut Context<Workspace>,
    ) -> PaneId {
        let item = PaneItem {
            kind: PaneKind::File,
            view: cx.new(|_| Invisible).into(),
            focus: cx.focus_handle(),
            title: Rc::new(move |_| name.into()),
            unsaved: None,
        };
        let id = ws.file_pane(item, ws.root().join(name), cx);
        ws.push_pane_tab(id, window, cx);
        id
    }

    /// The list area of a 260 px sidebar in a window `height` tall.
    fn room(height: f32) -> Bounds<gpui_kit::Pixels> {
        Bounds::new(point(px(0.), px(0.)), size(px(260.), px(height)))
    }

    #[gpui::test]
    fn the_scene_is_the_active_tabs_and_idle_without_an_agent(cx: &mut TestAppContext) {
        let space = Space::new("A".into(), std::env::temp_dir());
        with_workspace(cx, vec![space], 0, |ws, window, cx| {
            assert_eq!(ws.active_ciel_scene(), Scene::Idle, "no tab");
            let first = file_tab(ws, "a.txt", window, cx);
            assert_eq!(
                ws.active_ciel_scene(),
                Scene::Idle,
                "a pane without an agent"
            );
            let second = file_tab(ws, "b.txt", window, cx);
            ws.panes.get_mut(&first).unwrap().scene = Scene::Processing;
            ws.panes.get_mut(&second).unwrap().scene = Scene::Explorer;
            assert_eq!(ws.focused_pane(), Some(second));
            assert_eq!(ws.active_ciel_scene(), Scene::Explorer);

            ws.activate(0, window, cx);
            assert_eq!(ws.focused_pane(), Some(first));
            assert_eq!(ws.active_ciel_scene(), Scene::Processing);
        });
    }

    #[gpui::test]
    fn one_page_follows_the_scene_and_goes_when_hidden(cx: &mut TestAppContext) {
        let space = Space::new("A".into(), std::env::temp_dir());
        with_workspace(cx, vec![space], 0, |ws, window, cx| {
            crate::features::ciel::set_for_test(true, cx);
            let pane = file_tab(ws, "a.txt", window, cx);
            ws.set_ciel_room(room(800.));

            ws.sync_ciel(true, false, window, cx);
            let (page, scene) = ws.ciel_page().expect("the block shows");
            assert_eq!(scene, Scene::Idle);

            ws.panes.get_mut(&pane).unwrap().scene = Scene::Processing;
            ws.sync_ciel(true, false, window, cx);
            let (same, scene) = ws.ciel_page().unwrap();
            assert_eq!(scene, Scene::Processing);
            assert_eq!(same.entity_id(), page.entity_id(), "the page is reused");

            // Covered: the page stays, out of sight.
            ws.sync_ciel(true, true, window, cx);
            assert!(ws.ciel_page().is_some());

            // The compact rail, or no vertical sidebar: no page.
            ws.sync_ciel(false, false, window, cx);
            assert!(ws.ciel_page().is_none());

            // Back, then the setting off.
            ws.sync_ciel(true, false, window, cx);
            assert!(ws.ciel_page().is_some());
            crate::features::ciel::set_for_test(false, cx);
            ws.sync_ciel(true, false, window, cx);
            assert!(ws.ciel_page().is_none());
        });
    }

    #[gpui::test]
    fn a_short_sidebar_keeps_its_list_and_drops_the_block(cx: &mut TestAppContext) {
        let space = Space::new("A".into(), std::env::temp_dir());
        with_workspace(cx, vec![space], 0, |ws, window, cx| {
            crate::features::ciel::set_for_test(true, cx);
            file_tab(ws, "a.txt", window, cx);
            ws.set_ciel_room(room(300.));
            ws.sync_ciel(true, false, window, cx);
            assert!(ws.ciel_page().is_none(), "the list keeps priority");

            ws.set_ciel_room(room(800.));
            ws.sync_ciel(true, false, window, cx);
            assert!(ws.ciel_page().is_some(), "a taller window shows it again");
        });
    }
}
