//! The Ciel scene block: the scene of the active tab's agent
//! (`gentle_core::ciel`), or the idle one when no agent is focused there,
//! at the foot of the expanded workspaces sidebar (below Agent and
//! Terminal) or at the very bottom of the right sidebar (below whichever
//! panel is open), as Configuration › Appearance › Workspace › Ciel scene
//! says. One web view shows it, on one side only, and loads the next scene
//! when the tab or the agent's state changes; it only exists while the
//! block is drawn (that side shown, with room for it).
//!
//! The native view draws above GPUI, so it steps aside while anything
//! covers the window (screens, dialogs, menus, popovers, drags, toasts),
//! while its sidebar slides, and while a measured tooltip or a floating
//! browser card overlaps it. It is only to look at: a click on it never
//! takes the keyboard from the app.

use std::cell::Cell;
use std::rc::Rc;

use gentle_core::ciel::{BLOCK_PAD, Placement, Scene, block_side};
use gpui_kit::FocusHandle;

use super::*;
use crate::features::browser::WebSurface;

/// The block's padding across, each side (`px_2`), at 100 %.
const BLOCK_INSET: f32 = 8.;

/// The key context of an open menu (gpui-component's `PopupMenu`, a
/// context menu or a dropdown): it holds the keyboard while open.
const MENU_CONTEXT: &str = "PopupMenu";

/// Bounds measured during a frame's prepaint, read when it paints or when
/// the next frame is laid out.
type Measured = Rc<Cell<Option<Bounds<Pixels>>>>;

#[derive(Default)]
pub(in super::super) struct CielBlock {
    /// The scene's page and the scene it loads, while the block is drawn.
    surface: Option<(Entity<WebSurface>, Scene)>,
    /// The room above the block as last laid out, on the side it was
    /// sought: the workspace list's area (left) or the right sidebar's
    /// panel (right).
    room: Measured,
    /// The side `room` belongs to.
    placed: Placement,
    /// The block's side this frame (at 100 %); `None` when it isn't drawn.
    side: Rc<Cell<Option<f32>>>,
    /// Something covers the window this frame: the page steps aside.
    concealed: bool,
    /// What held the keyboard last frame. A change (a menu opening) draws
    /// once more: an open menu is only known from a drawn frame.
    focus: Option<FocusHandle>,
}

/// The block's side for a room measured at `room`, given the block drawn
/// in that same layout (`drawn`): the room is the content's own plus the
/// block's, so the answer doesn't flip once the block takes it.
fn fit(room: Option<Bounds<Pixels>>, drawn: Option<f32>, rem: Pixels) -> Option<f32> {
    let room = room?;
    let scale = f32::from(rem) / 16.;
    let width = f32::from(room.size.width) / scale - 2. * BLOCK_INSET;
    let height = f32::from(room.size.height) / scale + drawn.map_or(0., |side| side + BLOCK_PAD);
    block_side(width, height)
}

/// A menu holds the keyboard (as of the last drawn frame).
fn menu_open(window: &Window) -> bool {
    window
        .context_stack()
        .iter()
        .any(|context| context.contains(MENU_CONTEXT))
}

impl Workspace {
    /// The scene the block shows: the active tab's focused pane's, idle for
    /// a terminal or any other pane, and with no tab.
    pub(in super::super) fn active_ciel_scene(&self) -> Scene {
        self.focused_pane()
            .and_then(|id| self.panes.get(&id))
            .map_or(Scene::Idle, |pane| pane.scene)
    }

    /// Decide this frame's block before the sidebars draw. `listed`: the
    /// chosen side is drawn (the expanded workspaces sidebar, not the
    /// compact rail; or the docked right sidebar); `concealed`: something
    /// covers the window or that sidebar is moving. A hidden block drops its
    /// page, so nothing keeps rendering.
    pub(in super::super) fn sync_ciel(
        &mut self,
        listed: bool,
        concealed: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let placement = crate::features::ciel::placement(cx);
        if placement != self.ciel.placed {
            // Measured on the other side: measure again where it goes.
            self.ciel.placed = placement;
            self.ciel.room.set(None);
            self.ciel.side.set(None);
        }
        let side = (listed && placement != Placement::Off)
            .then(|| {
                fit(
                    self.ciel.room.get(),
                    self.ciel.side.get(),
                    window.rem_size(),
                )
            })
            .flatten();
        self.ciel.side.set(side);
        self.ciel.concealed = concealed;
        if side.is_none() {
            self.ciel.focus = None;
            if let Some((surface, _)) = self.ciel.surface.take() {
                surface.update(cx, |surface, cx| surface.hide(cx));
            }
            return;
        }
        // A menu draws over the sidebars, and the page would cover it. (A
        // block is only drawn once a frame measured its room, so there is a
        // drawn frame to ask.)
        self.ciel.concealed |= menu_open(window);
        let focus = window.focused(cx);
        if focus != self.ciel.focus {
            self.ciel.focus = focus;
            window.on_next_frame(|window, _| window.refresh());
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

    /// Measures the room above the block on side `at` (put it inside the
    /// workspace list's area, or the right sidebar's panel): a change that
    /// adds or removes the block draws the next frame. Measures nothing
    /// while the block goes elsewhere.
    pub(in super::super) fn measure_ciel_room(
        &self,
        at: Placement,
        cx: &App,
    ) -> impl IntoElement + use<> {
        let wanted = crate::features::ciel::placement(cx) == at;
        let room = self.ciel.room.clone();
        let side = self.ciel.side.clone();
        canvas(
            move |bounds, window, cx| {
                if !wanted {
                    return;
                }
                // The measured tooltips are laid out after the window's root.
                crate::features::ciel::clear_tooltip(window, cx);
                let before = room.replace(Some(bounds));
                if before != Some(bounds)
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

    /// The block on side `at`, when this frame has one there
    /// ([`Self::sync_ciel`]).
    pub(in super::super) fn ciel_block(&self, at: Placement, cx: &App) -> Option<AnyElement> {
        if self.ciel.placed != at {
            return None;
        }
        let side = self.ciel.side.get()?;
        let surface = self
            .ciel
            .surface
            .as_ref()
            .map(|(surface, _)| surface.clone());
        let concealed = self.ciel.concealed;
        let cards = self.floating_card_geometry(cx);
        let cover = surface.clone();
        let id = match at {
            Placement::Right => "right-sidebar-ciel-scene",
            _ => "sidebar-ciel-scene",
        };
        Some(
            div()
                .flex_none()
                .px(rems(BLOCK_INSET / 16.))
                .pb(rems(BLOCK_PAD / 16.))
                .child(
                    div()
                        .id(id)
                        .debug_selector(move || id.into())
                        .relative()
                        .w_full()
                        .h(rems(side / 16.))
                        .rounded_lg()
                        .overflow_hidden()
                        // Before the page: by paint, this frame's tooltip
                        // and cards are measured.
                        .child(
                            canvas(
                                |_, _, _| {},
                                move |bounds, _, window, cx| {
                                    let Some(surface) = &cover else {
                                        return;
                                    };
                                    let over = |rect: Option<Bounds<Pixels>>| {
                                        rect.is_some_and(|rect| rect.intersects(&bounds))
                                    };
                                    let overlapped =
                                        over(crate::features::ciel::tooltip_bounds(window, cx))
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

    /// The right sidebar's `panel` (whichever is open), with the block at
    /// its very bottom when the choice puts it there.
    pub(in super::super) fn with_right_ciel(&self, panel: AnyElement, cx: &App) -> AnyElement {
        if crate::features::ciel::placement(cx) != Placement::Right {
            return panel;
        }
        v_flex()
            .size_full()
            .min_h_0()
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .child(self.measure_ciel_room(Placement::Right, cx))
                    .child(panel),
            )
            .children(self.ciel_block(Placement::Right, cx))
            .into_any_element()
    }

    #[cfg(test)]
    pub(in super::super) fn ciel_page(&self) -> Option<(Entity<WebSurface>, Scene)> {
        self.ciel.surface.clone()
    }

    /// The room above the block, as if measured where the choice puts it.
    #[cfg(test)]
    pub(in super::super) fn set_ciel_room(&mut self, room: Bounds<Pixels>, cx: &App) {
        self.ciel.placed = crate::features::ciel::placement(cx);
        self.ciel.room.set(Some(room));
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use gentle_core::ciel::{Placement, Scene};
    use gpui_kit::{
        AppContext as _, Bounds, Context, Entity, TestAppContext, VisualTestContext, Window, point,
        px, size,
    };

    use super::super::super::render::tests::drawn_workspace;
    use super::super::super::tab_panel::tests::with_workspace;
    use super::super::super::{Invisible, Space, TabLayout, Workspace};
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
            crate::features::ciel::set_for_test(Placement::Left, cx);
            let pane = file_tab(ws, "a.txt", window, cx);
            ws.set_ciel_room(room(800.), cx);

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
            crate::features::ciel::set_for_test(Placement::Off, cx);
            ws.sync_ciel(true, false, window, cx);
            assert!(ws.ciel_page().is_none());
        });
    }

    /// A folder for the right panel's file tree, removed after.
    struct Folder(std::path::PathBuf);

    impl Folder {
        fn new() -> Self {
            let dir = std::env::temp_dir().join(format!(
                "gentle-ciel-right-{}-{:?}",
                std::process::id(),
                std::thread::current().id()
            ));
            std::fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// A tall window with the expanded workspaces sidebar and the right
    /// panel (a file tree) both shown, the scene placed at `placement`.
    fn drawn(
        cx: &mut TestAppContext,
        folder: &Folder,
        placement: Placement,
    ) -> (Entity<Workspace>, VisualTestContext) {
        let space = Space::new("A".into(), folder.0.clone());
        let (workspace, mut cx) = drawn_workspace(cx, space, 1280., 1.);
        cx.simulate_resize(size(px(1280.), px(900.)));
        let root = folder.0.clone();
        cx.update(|window, cx| {
            cx.set_reduce_motion(true);
            crate::features::ciel::set_for_test(placement, cx);
            crate::features::files::init(cx);
            let tree = cx.new(|cx| crate::features::files::FileTreeView::new(root, window, cx));
            workspace.update(cx, |ws, cx| {
                ws.set_tab_layout(TabLayout::Vertical, cx);
                ws.sidebar = Some(tree);
                ws.sidebar_visible = true;
                cx.notify();
            });
        });
        redraw(&mut cx);
        (workspace, cx)
    }

    /// A few frames: the room is measured in one and the block drawn in
    /// the next.
    fn redraw(cx: &mut VisualTestContext) {
        for _ in 0..3 {
            cx.run_until_parked();
            cx.update(|window, cx| {
                window.refresh();
                let _ = window.draw(cx);
            });
        }
    }

    const LEFT: &str = "sidebar-ciel-scene";
    const RIGHT: &str = "right-sidebar-ciel-scene";

    #[gpui::test]
    fn the_right_placement_draws_the_block_in_the_right_panel_only(cx: &mut TestAppContext) {
        let folder = Folder::new();
        let (workspace, mut cx) = drawn(cx, &folder, Placement::Right);
        assert!(cx.debug_bounds("files-sidebar-panel").is_some());
        let block = cx
            .debug_bounds(RIGHT)
            .expect("the block in the right panel");
        let panel = cx.debug_bounds("files-sidebar-panel").unwrap();
        assert!(
            panel.contains(&block.origin) && block.bottom() <= panel.bottom(),
            "{block:?} inside {panel:?}"
        );
        assert!(
            cx.debug_bounds(LEFT).is_none(),
            "not in the workspaces sidebar"
        );
        workspace.read_with(&cx, |ws, _| assert!(ws.ciel_page().is_some()));

        // Hiding the right panel drops the block and its page.
        workspace.update_in(&mut cx, |ws, _, cx| {
            ws.sidebar_visible = false;
            cx.notify();
        });
        redraw(&mut cx);
        assert!(cx.debug_bounds(RIGHT).is_none());
        assert!(cx.debug_bounds(LEFT).is_none());
        workspace.read_with(&cx, |ws, _| assert!(ws.ciel_page().is_none()));
    }

    #[gpui::test]
    fn the_left_placement_draws_the_block_in_the_workspaces_sidebar_only(cx: &mut TestAppContext) {
        let folder = Folder::new();
        let (workspace, mut cx) = drawn(cx, &folder, Placement::Left);
        assert!(cx.debug_bounds("files-sidebar-panel").is_some());
        let block = cx
            .debug_bounds(LEFT)
            .expect("the block in the workspaces sidebar");
        let sidebar = cx.debug_bounds("tabs-slide-row").unwrap();
        assert!(
            sidebar.contains(&block.origin),
            "{block:?} inside {sidebar:?}"
        );
        assert!(cx.debug_bounds(RIGHT).is_none(), "not in the right panel");
        workspace.read_with(&cx, |ws, _| assert!(ws.ciel_page().is_some()));

        // Moved to the right: one page still, now there.
        cx.update(|_, cx| crate::features::ciel::set_for_test(Placement::Right, cx));
        redraw(&mut cx);
        assert!(cx.debug_bounds(LEFT).is_none());
        assert!(cx.debug_bounds(RIGHT).is_some());
        workspace.read_with(&cx, |ws, _| assert!(ws.ciel_page().is_some()));
    }

    #[gpui::test]
    fn off_draws_no_block_and_drops_the_page(cx: &mut TestAppContext) {
        let folder = Folder::new();
        let (workspace, mut cx) = drawn(cx, &folder, Placement::Right);
        workspace.read_with(&cx, |ws, _| assert!(ws.ciel_page().is_some()));
        cx.update(|_, cx| crate::features::ciel::set_for_test(Placement::Off, cx));
        redraw(&mut cx);
        assert!(cx.debug_bounds(LEFT).is_none());
        assert!(cx.debug_bounds(RIGHT).is_none());
        workspace.read_with(&cx, |ws, _| assert!(ws.ciel_page().is_none()));
    }

    #[gpui::test]
    fn a_short_sidebar_keeps_its_list_and_drops_the_block(cx: &mut TestAppContext) {
        let space = Space::new("A".into(), std::env::temp_dir());
        with_workspace(cx, vec![space], 0, |ws, window, cx| {
            crate::features::ciel::set_for_test(Placement::Left, cx);
            file_tab(ws, "a.txt", window, cx);
            ws.set_ciel_room(room(300.), cx);
            ws.sync_ciel(true, false, window, cx);
            assert!(ws.ciel_page().is_none(), "the list keeps priority");

            ws.set_ciel_room(room(800.), cx);
            ws.sync_ciel(true, false, window, cx);
            assert!(ws.ciel_page().is_some(), "a taller window shows it again");
        });
    }
}
