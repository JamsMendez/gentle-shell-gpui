//! The Ciel scene block: the scene of the active tab's agent
//! (`gentle_core::ciel`), or the idle one when no agent is focused there,
//! at the foot of the expanded workspaces sidebar (below Agent and
//! Terminal), at the very bottom of the right sidebar (below whichever
//! panel is open) or at the bottom of the active agent's task panel (below
//! its cards, beside the composer), as Configuration › Appearance ›
//! Workspace › Ciel scene says. One web view shows it, in one place only,
//! and loads the next scene when the tab or the agent's state changes; it
//! only exists while the block is drawn (that place shown, with room for
//! it). The task panel is the session view's: the workspace lends it a
//! [`PanelSlot`] with the page, and keeps deciding the block's side and what
//! covers it.
//!
//! The native view draws above GPUI, so it steps aside while anything
//! covers the window (screens, dialogs, menus, popovers, drags, toasts),
//! while its sidebar slides, and while a measured tooltip or a floating
//! browser card overlaps it; in the task panel, also while the composer's
//! menus and prompts reach it or a sidebar or a maximized card covers the
//! panes. Meanwhile the block draws the scene's still in its place, under
//! what covers it: a picture of the page taken while it showed (once it has
//! drawn, then every couple of seconds while the window is active; see
//! [`still_due`]), dropped with the page and when the scene changes. It is
//! only to look at: a click on it never takes the keyboard from the app.
//!
//! An alert that shows plays its imported sound once, in the page (see
//! `features::ciel`), or natively with the native scenes; a kind with no
//! sound, or no block drawn, is silent.
//!
//! Under the scene, outside the page's bounds, a one-line caption names
//! the companion (`features::ciel::name_caption`); the block's room counts
//! it ([`block_room`]).
//!
//! With `NATIVE_SCENES` on (as it ships now), the block paints a native
//! scene (`features::ciel::NativeView`) in the page's place, in the same
//! place and size: the one `native_scene` picks for the scene above (Idle
//! while the agent waits, Explorer while it only runs read-only tools,
//! Raphael while the model reasons, Processing for the rest of its turn),
//! a new view when it changes, the last one's images dropped. A scene
//! stays at least `SCENE_HOLD_MS` (1 s; [`HeldScene`]): a change asked for
//! sooner keeps the shown view, and a timer redraws when the hold ends so
//! the scene wanted by then shows, the ones between skipped; alerts still
//! apply at once. Each task panel pane's scene holds on its own. The web view
//! has no Raphael page and shows Processing's for it (`Scene::page`). No web view and no still;
//! the followed alert draws natively over the scene (`NativeView::set_alert`; a scene change
//! keeps it, a new alert replaces it) and its sound plays natively
//! (`features::ciel::play_sound`).
//!
//! In the task panel with the native scenes, there is no one block: every
//! agent pane of the shown tab whose task panel is drawn (only the zoomed
//! one while a pane is zoomed) gets a scene of its own ([`PanelScene`]),
//! picked by its own agent's state, with its own alert
//! (`Pane::ciel_alert`: its agent's current state, so a failure that
//! already played out doesn't show again) and its own [`PanelSlot`]. A pane
//! that stops qualifying (another tab, closed, its panel hidden) gets its
//! place taken back and its scene's images dropped. Their sounds are the
//! panes' own (`Pane::follow_alerts`), never the block's.

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use std::time::{Duration, Instant};

use gentle_core::ciel::{
    Alert, AlertChange, AlertSignals, BLOCK_PAD, NativeScene, Placement, Scene, SceneSwitch,
    StillClock, alert_change, alert_ms, alert_script, block_room, block_side, scene_switch,
    sound_script, still_due,
};
use gpui_kit::{FocusHandle, RenderImage};

use super::*;
use crate::features::browser::WebSurface;
use crate::features::ciel::{Measured, NativeView, PanelSlot, ScenePage};

/// The block's padding across, each side (`px_2`), at 100 %. The task
/// panel's block has none: it spans the panel edge to edge.
const BLOCK_INSET: f32 = 8.;

/// The key context of an open menu (gpui-component's `PopupMenu`, a
/// context menu or a dropdown): it holds the keyboard while open.
const MENU_CONTEXT: &str = "PopupMenu";

/// How often the block asks whether the scene's still is due.
const STILL_TICK: Duration = Duration::from_millis(500);

/// How long a still may take to come back before another is asked for.
const STILL_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Default)]
pub(in super::super) struct CielBlock {
    /// The scene's page and the scene it loads, while the block is drawn.
    surface: Option<(Entity<WebSurface>, Scene)>,
    /// The native scene, while the block is drawn with `NATIVE_SCENES` on
    /// (in place of the page).
    native: Option<HeldScene>,
    /// The room above the block as last laid out, on the side it was
    /// sought: the workspace list's area (left), the right sidebar's
    /// panel (right) or the task panel's cards (panel).
    room: Measured,
    /// The side `room` belongs to. (In the task panel, it is the last
    /// panel measured: another agent's tab keeps the block, and the page,
    /// while its own panel is measured.)
    placed: Placement,
    /// The session the place in its task panel is lent to.
    lent: Option<Entity<SessionView>>,
    /// The task panel's block as laid out (panel).
    block: Measured,
    /// That pane's composer column as laid out (panel).
    composer: Measured,
    /// The block's side this frame (at 100 %); `None` when it isn't drawn.
    side: Rc<Cell<Option<f32>>>,
    /// Something covers the window this frame: the page steps aside.
    concealed: bool,
    /// What held the keyboard last frame. A change (a menu opening) draws
    /// once more: an open menu is only known from a drawn frame.
    focus: Option<FocusHandle>,
    /// The pane whose agent the scene follows, with its alert signals as
    /// last seen.
    watched: Option<(PaneId, AlertSignals)>,
    /// The alert on the page and when it started.
    alert: Option<(Alert, Instant)>,
    /// The scene's still: the page's picture as last taken, drawn in its
    /// place while something covers it.
    still: Option<Arc<RenderImage>>,
    /// The page's loads (a new page, another scene): a still of an earlier
    /// one is dropped when it comes back.
    load: u64,
    /// When the page showing started loading (once it runs).
    loaded_at: Option<Instant>,
    /// When this page's last still was asked for.
    still_at: Option<Instant>,
    /// A still was asked for and hasn't come back.
    taking: bool,
    /// Asks, while the page exists, whether a still is due.
    stills: Option<Task<()>>,
    /// The task panel's scenes, one per agent pane, with the native scenes
    /// (none of the fields above are used then).
    panels: HashMap<PaneId, PanelScene>,
}

/// An agent pane's own scene at the foot of its task panel.
struct PanelScene {
    /// The session its place is lent to.
    session: Entity<SessionView>,
    native: HeldScene,
    /// Its panel's cards area, its block and its composer, as laid out.
    room: Measured,
    block: Measured,
    composer: Measured,
    /// Its block's side this frame (at 100 %); `None` when it isn't drawn.
    side: Option<f32>,
}

/// A native scene on screen, held there at least `SCENE_HOLD_MS`
/// (`gentle_core::ciel::scene_switch`).
struct HeldScene {
    view: NativeView,
    /// When it started showing, on the executor's clock.
    since: Instant,
    /// Redraws the workspace when the hold ends, once a change waits for
    /// it: at most one for the view.
    wake: Option<Task<()>>,
}

impl HeldScene {
    /// A new view of `scene`, showing from now.
    fn new(scene: NativeScene, cx: &mut App) -> Self {
        HeldScene {
            view: NativeView::new(scene, cx),
            since: cx.background_executor().now(),
            wake: None,
        }
    }

    /// Bring it to `wanted`: at once when it has shown the hold, the last
    /// view's images dropped; sooner, it stays, and the hold's end redraws
    /// so the scene wanted by then shows (the ones between never do).
    fn follow(&mut self, wanted: NativeScene, window: &mut Window, cx: &mut Context<Workspace>) {
        let now = cx.background_executor().now();
        match scene_switch(ms_since(self.since, now), self.view.scene() != wanted) {
            SceneSwitch::Keep => {}
            SceneSwitch::Now => {
                // Another scene: the last one's images leave the atlas.
                self.view.release(window, cx);
                *self = HeldScene::new(wanted, cx);
            }
            SceneSwitch::Wait(ms) => {
                if self.wake.is_none() {
                    self.wake = Some(cx.spawn(async move |this, cx| {
                        cx.background_executor()
                            .timer(Duration::from_millis(ms))
                            .await;
                        let _ = this.update(cx, |_, cx| cx.notify());
                    }));
                }
            }
        }
    }
}

/// Milliseconds from `then` to `now`.
fn ms_since(then: Instant, now: Instant) -> u64 {
    u64::try_from(now.saturating_duration_since(then).as_millis()).unwrap_or(u64::MAX)
}

/// The block's side for a room measured at `room`, given the block drawn
/// in that same layout (`drawn`): the room is the content's own plus the
/// block's, so the answer doesn't flip once the block takes it.
fn fit(
    room: Option<Bounds<Pixels>>,
    drawn: Option<f32>,
    rem: Pixels,
    at: Placement,
) -> Option<f32> {
    let room = room?;
    let scale = f32::from(rem) / 16.;
    let inset = if at == Placement::Panel {
        0.
    } else {
        BLOCK_INSET
    };
    let width = f32::from(room.size.width) / scale - 2. * inset;
    let height = f32::from(room.size.height) / scale + drawn.map_or(0., block_room);
    block_side(width, height)
}

/// The sound `change` plays: a shown alert's, when one was imported for
/// its kind. None in the task panel: each pane queues its own there
/// (`Pane::follow_alerts`).
fn ciel_sound(change: Option<AlertChange>, cx: &App) -> Option<Alert> {
    if crate::features::ciel::placement(cx) == Placement::Panel {
        return None;
    }
    match change {
        Some(AlertChange::Show(alert)) => crate::features::ciel::sound(alert, cx).map(|_| alert),
        _ => None,
    }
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

    /// The active tab's focused agent while its task panel is drawn (as of
    /// the last frame): where the task panel placement puts the block.
    fn ciel_panel_session(&self, cx: &App) -> Option<Entity<SessionView>> {
        let id = self.focused_pane()?;
        let session = self.panes.get(&id)?.session.clone()?;
        session.read(cx).task_panel_shown().then_some(session)
    }

    /// Decide this frame's block before the sidebars draw. `listed`: the
    /// chosen place is drawn (the expanded workspaces sidebar, not the
    /// compact rail; the docked right sidebar; for the task panel, the
    /// panes, whose focused agent must show its panel too); `concealed`:
    /// something covers the window or that place is moving. A hidden block
    /// drops its page, so nothing keeps rendering.
    pub(in super::super) fn sync_ciel(
        &mut self,
        listed: bool,
        concealed: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let placement = crate::features::ciel::placement(cx);
        // A scene per agent pane: the one block below stays hidden.
        let per_pane = placement == Placement::Panel && crate::features::ciel::native_scenes(cx);
        if per_pane {
            self.sync_ciel_panels(listed, concealed, window, cx);
        } else {
            self.release_ciel_panels(window, cx);
        }
        let target = (placement == Placement::Panel && !per_pane)
            .then(|| self.ciel_panel_session(cx))
            .flatten();
        if placement != self.ciel.placed {
            // Measured on the other side: measure again where it goes.
            self.ciel.placed = placement;
            self.ciel.room.set(None);
            self.ciel.side.set(None);
        }
        let listed = listed && (placement != Placement::Panel || target.is_some());
        let side = (listed && placement != Placement::Off)
            .then(|| {
                fit(
                    self.ciel.room.get(),
                    self.ciel.side.get(),
                    window.rem_size(),
                    placement,
                )
            })
            .flatten();
        self.ciel.side.set(side);
        self.ciel.concealed = concealed;
        let alert = self.follow_ciel_alert(Instant::now());
        let native = crate::features::ciel::native_scenes(cx);
        if side.is_none() || native {
            self.ciel.focus = None;
            if let Some((surface, _)) = self.ciel.surface.take() {
                surface.update(cx, |surface, cx| surface.hide(cx));
                self.ciel.stills = None;
                self.forget_ciel_still(window);
            }
        }
        if (side.is_none() || !native)
            && let Some(scene) = self.ciel.native.take()
        {
            scene.view.release(window, cx);
        }
        if side.is_none() {
            self.lend_ciel_slot(target.filter(|_| listed), cx);
            return;
        }
        if native {
            // GPUI content: nothing to step aside from and no still. The
            // alert draws over the scene, and its sound plays here.
            let wanted = gentle_core::ciel::native_scene(self.active_ciel_scene());
            let held = (self.ciel.native).get_or_insert_with(|| HeldScene::new(wanted, cx));
            held.follow(wanted, window, cx);
            let scene = held.view.clone();
            scene.set_alert(self.ciel.alert, Instant::now(), cx);
            if let Some(sound) = ciel_sound(alert, cx) {
                crate::features::ciel::play_sound(sound, cx);
            }
            self.lend_ciel_slot(target, cx);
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
        let scene = self.active_ciel_scene().page();
        let on_load = self.ciel_alert_left(Instant::now());
        let sound = ciel_sound(alert, cx);
        let mut restarted = false;
        match &mut self.ciel.surface {
            Some((surface, shown)) => {
                if *shown != scene {
                    // The page loads afresh: the alert on it, and the sound
                    // it just started, come along.
                    *shown = scene;
                    let url = crate::features::ciel::scene_url(scene, on_load, sound);
                    surface.update(cx, |surface, cx| surface.navigate(url, cx));
                    restarted = true;
                } else if let Some(change) = alert {
                    surface.read(cx).evaluate(&alert_script(change));
                    if let Some(sound) = sound {
                        surface.read(cx).evaluate(&sound_script(sound));
                    }
                }
                // Decorative: a page that took the keyboard (macOS) gives it
                // back to the app.
                if surface.read(cx).has_keyboard() {
                    crate::features::browser::reclaim_keyboard(window);
                }
            }
            None => {
                let url = crate::features::ciel::scene_url(scene, on_load, sound);
                self.ciel.surface = Some((cx.new(|_| WebSurface::ciel(url)), scene));
                self.forget_ciel_still(window);
                self.ciel.stills = Some(cx.spawn_in(window, async move |this, cx| {
                    loop {
                        cx.background_executor().timer(STILL_TICK).await;
                        if this
                            .update_in(cx, |ws, window, cx| ws.take_ciel_still(window, cx))
                            .is_err()
                        {
                            return;
                        }
                    }
                }));
            }
        }
        if restarted {
            // Another scene: the last one's still goes.
            self.forget_ciel_still(window);
            self.ciel.loaded_at = Some(Instant::now());
        }
        self.lend_ciel_slot(target, cx);
    }

    /// The task panel's scenes this frame, with the native scenes: one for
    /// each agent pane of the shown tab whose task panel is drawn (the
    /// zoomed one alone while a pane is zoomed), while `listed`; each with
    /// its pane's scene and alert, and its session lent its own place. The
    /// rest are taken back and their images dropped.
    fn sync_ciel_panels(
        &mut self,
        listed: bool,
        concealed: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(before) = self.ciel.lent.take() {
            // Lent by the one block: each pane gets its own instead.
            before.update(cx, |before, cx| before.set_ciel_slot(None, cx));
        }
        let now = Instant::now();
        let leaves = match self.tab() {
            Some(tab) if listed => tab
                .state
                .zoomed_pane()
                .map_or_else(|| tab.leaves(), |zoomed| vec![zoomed]),
            _ => Vec::new(),
        };
        let wanted: Vec<_> = leaves
            .into_iter()
            .filter_map(|id| {
                let pane = self.panes.get(&id)?;
                let session = pane.session.clone()?;
                session.read(cx).task_panel_shown().then(|| {
                    let scene = gentle_core::ciel::native_scene(pane.scene);
                    (id, session, scene, pane.ciel_alert(now))
                })
            })
            .collect();
        let gone: Vec<PaneId> = (self.ciel.panels.keys().copied())
            .filter(|id| !wanted.iter().any(|(want, ..)| want == id))
            .collect();
        for id in gone {
            if let Some(panel) = self.ciel.panels.remove(&id) {
                Self::drop_panel_scene(panel, window, cx);
            }
        }
        let rem = window.rem_size();
        for (id, session, scene, alert) in wanted {
            let panel = self.ciel.panels.entry(id).or_insert_with(|| PanelScene {
                session: session.clone(),
                native: HeldScene::new(scene, cx),
                room: Measured::default(),
                block: Measured::default(),
                composer: Measured::default(),
                side: None,
            });
            if panel.session.entity_id() != session.entity_id() {
                // Another agent in the pane: the last one gives its place back.
                panel
                    .session
                    .update(cx, |before, cx| before.set_ciel_slot(None, cx));
                panel.session = session.clone();
            }
            panel.native.follow(scene, window, cx);
            panel.native.view.set_alert(alert, now, cx);
            panel.side = fit(panel.room.get(), panel.side, rem, Placement::Panel);
            if panel.side.is_none() {
                panel.block.set(None);
            }
            let slot = PanelSlot {
                room: panel.room.clone(),
                block: panel.block.clone(),
                composer: panel.composer.clone(),
                shown: (panel.side)
                    .map(|side| (side, ScenePage::Native(panel.native.view.clone()))),
                still: None,
                concealed,
            };
            session.update(cx, |session, cx| session.set_ciel_slot(Some(slot), cx));
        }
    }

    /// Take back every task panel's own scene: another placement, or the
    /// web scenes.
    fn release_ciel_panels(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        for (_, panel) in self.ciel.panels.drain() {
            Self::drop_panel_scene(panel, window, cx);
        }
    }

    /// Take `panel`'s place back from its session and drop its images.
    fn drop_panel_scene(panel: PanelScene, window: &mut Window, cx: &mut Context<Self>) {
        panel.native.view.release(window, cx);
        panel
            .session
            .update(cx, |session, cx| session.set_ciel_slot(None, cx));
    }

    /// Drop the scene's still and any still on its way: the page starts
    /// over (another scene, a new page) or goes.
    fn forget_ciel_still(&mut self, window: &mut Window) {
        if let Some(old) = self.ciel.still.take() {
            let _ = window.drop_image(old);
        }
        self.ciel.load += 1;
        self.ciel.loaded_at = None;
        self.ciel.still_at = None;
        self.ciel.taking = false;
    }

    /// Ask the page for its still when one is due ([`still_due`]): only
    /// while it runs and shows, uncovered.
    fn take_ciel_still(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((surface, _)) = self.ciel.surface.clone() else {
            return;
        };
        let now = Instant::now();
        let page = surface.read(cx);
        if !page.is_running() {
            self.ciel.loaded_at = None;
            return;
        }
        let loaded_at = *self.ciel.loaded_at.get_or_insert(now);
        let clock = StillClock {
            visible: self.ciel.side.get().is_some() && !self.ciel.concealed && !page.is_covered(),
            window_active: window.is_window_active(),
            taking: self.ciel.taking,
            since_load_ms: ms_since(loaded_at, now),
            since_still_ms: self.ciel.still_at.map(|at| ms_since(at, now)),
        };
        if !still_due(clock) {
            return;
        }
        let (tx, rx) = async_channel::bounded(1);
        let asked = page.screenshot(Box::new(move |png| {
            let _ = tx.try_send(png);
        }));
        if !asked {
            return;
        }
        self.ciel.taking = true;
        self.ciel.still_at = Some(now);
        let load = self.ciel.load;
        cx.spawn_in(window, async move |this, cx| {
            let timeout = cx.background_executor().timer(STILL_TIMEOUT);
            let png = smol::future::or(async { rx.recv().await.ok() }, async {
                timeout.await;
                None
            })
            .await
            .and_then(Result::ok);
            let still = match png {
                Some(png) => {
                    cx.background_spawn(async move { crate::features::ciel::decode_still(&png) })
                        .await
                }
                None => None,
            };
            let _ = this.update_in(cx, |ws, window, cx| {
                ws.keep_ciel_still(load, still, window, cx)
            });
        })
        .detach();
    }

    /// Keep a still that came back for load `load`, if the page hasn't
    /// started over since; it draws from the next frame the page is
    /// covered.
    fn keep_ciel_still(
        &mut self,
        load: u64,
        still: Option<RenderImage>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if load != self.ciel.load {
            return;
        }
        self.ciel.taking = false;
        let Some(still) = still else {
            return;
        };
        if let Some(old) = self.ciel.still.replace(Arc::new(still)) {
            let _ = window.drop_image(old);
        }
        let covered = self.ciel.concealed
            || self
                .ciel
                .surface
                .as_ref()
                .is_some_and(|(surface, _)| surface.read(cx).is_covered());
        if covered {
            cx.notify();
        }
    }

    /// Follow the active tab's focused pane's alert signals: what changes
    /// on the page ([`alert_change`]), now. A failure's alert is over once
    /// its time is up; a pane that isn't followed anymore (another tab,
    /// none) is followed from scratch.
    fn follow_ciel_alert(&mut self, now: Instant) -> Option<AlertChange> {
        if let Some((alert, at)) = self.ciel.alert
            && alert == Alert::Failed
            && now.saturating_duration_since(at) >= Duration::from_millis(alert_ms(alert))
        {
            self.ciel.alert = None;
        }
        let watched = self.focused_pane().map(|id| {
            let signals = self
                .panes
                .get(&id)
                .map_or_else(AlertSignals::default, |pane| AlertSignals {
                    failures: pane.failures,
                    waiting: pane.needs_you,
                });
            (id, signals)
        });
        let before = self
            .ciel
            .watched
            .zip(watched)
            .and_then(|((was, before), (id, _))| (was == id).then_some(before));
        let showing = self.ciel.alert.map(|(alert, _)| alert);
        self.ciel.watched = watched;
        let change = match watched {
            Some((_, signals)) => alert_change(before, signals, showing),
            None => showing.map(|_| AlertChange::Hide),
        };
        match change {
            Some(AlertChange::Show(alert)) => self.ciel.alert = Some((alert, now)),
            Some(AlertChange::Hide) => self.ciel.alert = None,
            None => {}
        }
        change
    }

    /// The alert on the page with the milliseconds it has left at `now`,
    /// for a page that loads now.
    fn ciel_alert_left(&self, now: Instant) -> Option<(Alert, u64)> {
        let (alert, at) = self.ciel.alert?;
        let spent =
            u64::try_from(now.saturating_duration_since(at).as_millis()).unwrap_or(u64::MAX);
        let left = alert_ms(alert).saturating_sub(spent);
        (left > 0).then_some((alert, left))
    }

    /// Lend the place at the bottom of its task panel to `session` (with
    /// the page, once the block has a side), and take it back from any
    /// other session: only the active tab's focused agent draws it.
    fn lend_ciel_slot(&mut self, session: Option<Entity<SessionView>>, cx: &mut Context<Self>) {
        let shown = self.ciel.side.get().zip(self.ciel_scene_page());
        if shown.is_none() {
            self.ciel.block.set(None);
        }
        if let Some(before) = self.ciel.lent.take()
            && session.as_ref().map(|s| s.entity_id()) != Some(before.entity_id())
        {
            before.update(cx, |before, cx| before.set_ciel_slot(None, cx));
        }
        if let Some(session) = session {
            let slot = PanelSlot {
                room: self.ciel.room.clone(),
                block: self.ciel.block.clone(),
                composer: self.ciel.composer.clone(),
                shown,
                still: self.ciel.still.clone(),
                concealed: self.ciel.concealed,
            };
            session.update(cx, |session, cx| session.set_ciel_slot(Some(slot), cx));
            self.ciel.lent = Some(session);
        }
    }

    /// Where the task panel's block is, checked as the window paints: it
    /// steps aside from what covers it (as [`Self::ciel_block`] does) and
    /// from the composer's menus, prompts and popovers. Last in the
    /// window's root, so the tooltips and cards it reads are measured.
    pub(in super::super) fn panel_ciel_cover(&self, cx: &App) -> Option<AnyElement> {
        if self.ciel.placed != Placement::Panel || self.ciel.side.get().is_none() {
            return None;
        }
        let (surface, _) = self.ciel.surface.clone()?;
        let concealed = self.ciel.concealed;
        let cards = self.floating_card_geometry(cx);
        let block = self.ciel.block.clone();
        let composer = self.ciel.composer.clone();
        Some(
            canvas(
                // The measured tooltips are laid out after the window's root.
                |_, window, cx| crate::features::ciel::clear_tooltip(window, cx),
                move |_, _, window, cx| {
                    let Some(bounds) = block.get() else {
                        return;
                    };
                    let over = |rect: Option<Bounds<Pixels>>| {
                        rect.is_some_and(|rect| rect.intersects(&bounds))
                    };
                    // The model, effort, mode and review pickers and the
                    // activity chips' cards open upward, beside the panel.
                    let popover = cx.has_global::<gpui_kit::base::GlobalState>()
                        && gpui_kit::base::GlobalState::is_in_deferred_context(cx);
                    let overlapped = popover
                        || over(composer.get())
                        || over(crate::features::ciel::tooltip_bounds(window, cx))
                        || cards.iter().any(|card| over(card.card.get()));
                    surface.update(cx, |surface, cx| {
                        surface.set_covered(concealed || overlapped, cx)
                    });
                },
            )
            .absolute()
            .size_0()
            .into_any_element(),
        )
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
                    && fit(Some(bounds), side.get(), window.rem_size(), at) != side.get()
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
        let still = surface.as_ref().and_then(|page| {
            crate::features::ciel::still_layer(
                &ScenePage::Web(page.clone()),
                self.ciel.still.as_ref(),
                concealed,
                cx,
            )
        });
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
                        // Under what covers the page, in its place.
                        .children(still)
                        .children(surface)
                        .children(self.ciel.native.as_ref().map(|held| held.view.clone())),
                )
                .child(crate::features::ciel::name_caption(cx))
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

    /// What the block shows, if anything: the native scene or the page.
    fn ciel_scene_page(&self) -> Option<ScenePage> {
        let native = self.ciel.native.as_ref().map(|held| held.view.clone());
        native.map(ScenePage::Native).or_else(|| {
            self.ciel
                .surface
                .as_ref()
                .map(|(page, _)| ScenePage::Web(page.clone()))
        })
    }

    #[cfg(test)]
    pub(in super::super) fn ciel_page(&self) -> Option<(Entity<WebSurface>, Scene)> {
        self.ciel.surface.clone()
    }

    /// The native scene the block paints, if any; in the task panel, the
    /// focused pane's own.
    #[cfg(test)]
    pub(in super::super) fn ciel_native(&self) -> Option<NativeView> {
        (self.ciel.native.as_ref())
            .map(|held| held.view.clone())
            .or_else(|| self.ciel_panel_native(self.focused_pane()?))
    }

    /// The native scene pane `pane`'s task panel shows, if any.
    #[cfg(test)]
    pub(in super::super) fn ciel_panel_native(&self, pane: PaneId) -> Option<NativeView> {
        self.ciel
            .panels
            .get(&pane)
            .map(|panel| panel.native.view.clone())
    }

    /// A still of the scene showing, as if it was just taken.
    #[cfg(test)]
    pub(in super::super) fn set_ciel_still(&mut self, still: RenderImage) {
        self.ciel.still = Some(Arc::new(still));
    }

    #[cfg(test)]
    pub(in super::super) fn has_ciel_still(&self) -> bool {
        self.ciel.still.is_some()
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
    fn the_alert_follows_the_focused_agents_failures_and_decisions(cx: &mut TestAppContext) {
        use gentle_core::ciel::{Alert, AlertChange};
        let space = Space::new("A".into(), std::env::temp_dir());
        with_workspace(cx, vec![space], 0, |ws, window, cx| {
            let first = file_tab(ws, "a.txt", window, cx);
            let t0 = std::time::Instant::now();
            ws.panes.get_mut(&first).unwrap().failures = 3;
            assert_eq!(ws.follow_ciel_alert(t0), None, "old failures");

            ws.panes.get_mut(&first).unwrap().failures = 4;
            assert_eq!(
                ws.follow_ciel_alert(t0),
                Some(AlertChange::Show(Alert::Failed))
            );
            assert_eq!(ws.ciel_alert_left(t0), Some((Alert::Failed, 5000)));
            let later = t0 + std::time::Duration::from_millis(1500);
            assert_eq!(ws.ciel_alert_left(later), Some((Alert::Failed, 3500)));

            // Its time is up: a decision now shows the warning.
            let up = t0 + std::time::Duration::from_secs(6);
            ws.panes.get_mut(&first).unwrap().needs_you = true;
            assert_eq!(
                ws.follow_ciel_alert(up),
                Some(AlertChange::Show(Alert::Warning))
            );
            assert_eq!(ws.follow_ciel_alert(up), None, "shown already");

            // Another tab: the last agent's alert goes.
            let second = file_tab(ws, "b.txt", window, cx);
            assert_eq!(ws.focused_pane(), Some(second));
            assert_eq!(ws.follow_ciel_alert(up), Some(AlertChange::Hide));
            assert_eq!(ws.ciel_alert_left(up), None);

            // Back to the one still waiting: its warning again.
            ws.activate(0, window, cx);
            assert_eq!(
                ws.follow_ciel_alert(up),
                Some(AlertChange::Show(Alert::Warning))
            );
            ws.panes.get_mut(&first).unwrap().needs_you = false;
            assert_eq!(ws.follow_ciel_alert(up), Some(AlertChange::Hide));
        });
    }

    #[gpui::test]
    fn in_the_task_panel_every_tabs_alerts_sound_seen_or_not(cx: &mut TestAppContext) {
        use super::super::super::Pane;
        use crate::features::ciel::{
            set_for_test, set_sound_for_test, take_sounds_queued_for_test,
        };
        use gentle_core::ciel::{Alert, AlertSignals};
        use std::time::{Duration, Instant};
        fn signals(pane: &Pane) -> AlertSignals {
            AlertSignals {
                failures: pane.failures,
                waiting: pane.needs_you,
            }
        }
        let space = Space::new("A".into(), std::env::temp_dir());
        with_workspace(cx, vec![space], 0, |ws, window, cx| {
            set_sound_for_test(Alert::Failed, Some("failed.wav"), cx);
            set_sound_for_test(Alert::Warning, Some("warning.ogg"), cx);
            set_for_test(Placement::Panel, cx);
            let hidden = file_tab(ws, "a.txt", window, cx);
            let shown = file_tab(ws, "b.txt", window, cx);
            assert_eq!(ws.focused_pane(), Some(shown));
            take_sounds_queued_for_test();
            let t0 = Instant::now();

            // A tab nobody looks at fails; the shown one asks.
            let pane = ws.panes.get_mut(&hidden).unwrap();
            let was = signals(pane);
            pane.failures = 1;
            pane.follow_alerts(was, t0, cx);
            let pane = ws.panes.get_mut(&shown).unwrap();
            let was = signals(pane);
            pane.needs_you = true;
            pane.follow_alerts(was, t0, cx);
            assert_eq!(take_sounds_queued_for_test(), ["failed.wav", "warning.ogg"]);

            // Still waiting: it sounded once.
            let pane = ws.panes.get_mut(&shown).unwrap();
            pane.follow_alerts(signals(pane), t0, cx);
            assert_eq!(take_sounds_queued_for_test(), Vec::<String>::new());

            // A tab failing again while its failure shows sounds once;
            // once it played out, again.
            let pane = ws.panes.get_mut(&hidden).unwrap();
            let was = signals(pane);
            pane.failures = 2;
            pane.follow_alerts(was, t0 + Duration::from_secs(1), cx);
            assert_eq!(take_sounds_queued_for_test(), Vec::<String>::new());
            // Each failure keeps its alert up: 5.5 s in is still within it.
            let was = signals(pane);
            pane.failures = 3;
            pane.follow_alerts(was, t0 + Duration::from_millis(5_500), cx);
            assert_eq!(take_sounds_queued_for_test(), Vec::<String>::new());
            let was = signals(pane);
            pane.failures = 4;
            pane.follow_alerts(was, t0 + Duration::from_secs(11), cx);
            assert_eq!(take_sounds_queued_for_test(), ["failed.wav"]);
            pane.failed_at = Some(t0);

            // Each pane shows its own agent's current state.
            assert_eq!(ws.panes[&hidden].ciel_alert(t0), Some((Alert::Failed, t0)));
            assert_eq!(ws.panes[&shown].ciel_alert(t0), Some((Alert::Warning, t0)));
            let later = t0 + Duration::from_secs(6);
            assert_eq!(ws.panes[&hidden].ciel_alert(later), None, "played out");
            assert_eq!(
                ws.panes[&shown].ciel_alert(later),
                Some((Alert::Warning, t0))
            );

            // The block doesn't play it again.
            let shows = Some(gentle_core::ciel::AlertChange::Show(Alert::Failed));
            assert_eq!(super::ciel_sound(shows, cx), None);

            // In a sidebar the block plays the active tab's alone.
            set_for_test(Placement::Left, cx);
            assert_eq!(super::ciel_sound(shows, cx), Some(Alert::Failed));
            let pane = ws.panes.get_mut(&hidden).unwrap();
            let was = signals(pane);
            pane.failures = 5;
            pane.follow_alerts(was, later, cx);
            assert_eq!(take_sounds_queued_for_test(), Vec::<String>::new());
            assert_eq!(
                ws.panes[&hidden].ciel_alert(later),
                Some((Alert::Failed, later))
            );
        });
    }

    #[gpui::test]
    fn a_shown_alert_plays_its_kinds_imported_sound_only(cx: &mut TestAppContext) {
        use gentle_core::ciel::{Alert, AlertChange};
        cx.update(|cx| {
            let show = |alert| Some(AlertChange::Show(alert));
            assert_eq!(
                super::ciel_sound(show(Alert::Failed), cx),
                None,
                "none imported"
            );
            crate::features::ciel::set_sound_for_test(Alert::Failed, Some("failed.wav"), cx);
            assert_eq!(
                super::ciel_sound(show(Alert::Failed), cx),
                Some(Alert::Failed)
            );
            assert_eq!(
                super::ciel_sound(show(Alert::Warning), cx),
                None,
                "the warning has none"
            );
            assert_eq!(super::ciel_sound(Some(AlertChange::Hide), cx), None);
            assert_eq!(super::ciel_sound(None, cx), None);
            crate::features::ciel::set_sound_for_test(Alert::Warning, Some("warning.ogg"), cx);
            assert_eq!(
                super::ciel_sound(show(Alert::Warning), cx),
                Some(Alert::Warning)
            );
            crate::features::ciel::set_sound_for_test(Alert::Failed, None, cx);
            assert_eq!(super::ciel_sound(show(Alert::Failed), cx), None, "cleared");
        });
    }

    #[gpui::test]
    fn one_page_follows_the_scene_and_goes_when_hidden(cx: &mut TestAppContext) {
        let space = Space::new("A".into(), std::env::temp_dir());
        with_workspace(cx, vec![space], 0, |ws, window, cx| {
            crate::features::ciel::set_for_test(Placement::Left, cx);
            crate::features::ciel::set_native_scenes_for_test(false, cx);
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

            // Reasoning has no page: Processing's stays, not reloaded.
            ws.panes.get_mut(&pane).unwrap().scene = Scene::Raphael;
            ws.sync_ciel(true, false, window, cx);
            let (same, scene) = ws.ciel_page().unwrap();
            assert_eq!(scene, Scene::Processing);
            assert_eq!(same.entity_id(), page.entity_id());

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
    /// panel (a file tree) both shown, the scene placed at `placement`, as
    /// a web page (`NATIVE_SCENES` off).
    fn drawn(
        cx: &mut TestAppContext,
        folder: &Folder,
        placement: Placement,
    ) -> (Entity<Workspace>, VisualTestContext) {
        drawn_as(cx, folder, placement, false)
    }

    /// [`drawn`], the scene `native` or a web page.
    fn drawn_as(
        cx: &mut TestAppContext,
        folder: &Folder,
        placement: Placement,
        native: bool,
    ) -> (Entity<Workspace>, VisualTestContext) {
        let space = Space::new("A".into(), folder.0.clone());
        let (workspace, mut cx) = drawn_workspace(cx, space, 1280., 1.);
        cx.simulate_resize(size(px(1280.), px(900.)));
        let root = folder.0.clone();
        cx.update(|window, cx| {
            cx.set_reduce_motion(true);
            crate::features::ciel::set_native_scenes_for_test(native, cx);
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

    const PANEL: &str = "task-panel-ciel-scene";

    /// A tab with an agent that has a task, its pane focused.
    fn agent_tab(
        workspace: &Entity<Workspace>,
        folder: &Folder,
        title: &str,
        cx: &mut VisualTestContext,
    ) -> Entity<crate::features::session::SessionView> {
        let dir = folder.0.clone();
        let title = title.to_string();
        workspace.update_in(cx, |ws, window, cx| {
            let session = cx.new(|cx| {
                crate::features::session::SessionView::new(dir.clone(), None, window, cx, false)
            });
            session.update(cx, |session, cx| {
                session.apply_todo(
                    vec![gentle_core::tools::TodoTask {
                        title,
                        status: "in_progress".into(),
                        note: None,
                    }],
                    cx,
                )
            });
            let id = ws.agent_pane(session.clone(), dir, None, window, cx);
            ws.push_pane_tab(id, window, cx);
            session
        })
    }

    /// A window `width` wide with an agent tab whose task list shows as
    /// the Panel, the scene placed at `placement`, as a web page
    /// (`NATIVE_SCENES` off).
    fn drawn_agent(
        cx: &mut TestAppContext,
        folder: &Folder,
        placement: Placement,
        width: f32,
    ) -> (
        Entity<Workspace>,
        VisualTestContext,
        Entity<crate::features::session::SessionView>,
    ) {
        drawn_agent_as(cx, folder, placement, width, false)
    }

    /// [`drawn_agent`], the scene `native` or a web page.
    fn drawn_agent_as(
        cx: &mut TestAppContext,
        folder: &Folder,
        placement: Placement,
        width: f32,
        native: bool,
    ) -> (
        Entity<Workspace>,
        VisualTestContext,
        Entity<crate::features::session::SessionView>,
    ) {
        let space = Space::new("A".into(), folder.0.clone());
        let (workspace, mut cx) = drawn_workspace(cx, space, width, 1.);
        cx.simulate_resize(size(px(width), px(900.)));
        cx.update(|_, cx| {
            cx.set_reduce_motion(true);
            crate::features::ciel::set_native_scenes_for_test(native, cx);
            cx.set_global(crate::features::session::InertTestBackend(
                Default::default(),
            ));
            crate::features::ciel::set_for_test(placement, cx);
            crate::features::session::todo_style::set_test_style(
                gentle_core::todo_view::TodoStyle::Panel,
                cx,
            );
        });
        let session = agent_tab(&workspace, folder, "Draw the scene", &mut cx);
        redraw_more(&mut cx);
        (workspace, cx, session)
    }

    /// Enough frames for the panel to show, its room to be measured and
    /// the block to be drawn in it.
    fn redraw_more(cx: &mut VisualTestContext) {
        for _ in 0..3 {
            redraw(cx);
        }
    }

    /// The block sits in the task panel, below its cards, edge to edge and
    /// centered; nowhere else.
    fn assert_in_the_panel(cx: &mut VisualTestContext) {
        let block = cx.debug_bounds(PANEL).expect("the block in the task panel");
        let panel = cx.debug_bounds("todo-panel").expect("the task panel");
        let cards = cx.debug_bounds("todo-panel-tasks-card").unwrap();
        assert!(
            block.left() >= panel.left()
                && block.right() <= panel.right()
                && block.top() >= panel.top()
                && block.bottom() <= panel.bottom(),
            "{block:?} inside {panel:?}"
        );
        assert!(block.top() >= cards.bottom(), "{block:?} below {cards:?}");
        let gaps = (block.left() - panel.left()) - (panel.right() - block.right());
        assert!(
            f32::from(gaps).abs() <= 1.,
            "centered: {block:?} in {panel:?}"
        );
        assert!(cx.debug_bounds(LEFT).is_none());
        assert!(cx.debug_bounds(RIGHT).is_none());
    }

    #[gpui::test]
    fn the_panel_placement_draws_the_block_at_the_task_panels_foot(cx: &mut TestAppContext) {
        let folder = Folder::new();
        let (workspace, mut cx, session) = drawn_agent(cx, &folder, Placement::Panel, 1280.);
        assert_in_the_panel(&mut cx);
        let (page, _) = workspace.read_with(&cx, |ws, _| ws.ciel_page().expect("one page"));
        page.read_with(&cx, |page, _| assert!(!page.is_covered()));
        session.read_with(&cx, |session, _| assert!(session.has_ciel_slot()));

        // Wide enough for the panel to float beside the conversation: the
        // block stays inside it.
        cx.simulate_resize(size(px(2000.), px(900.)));
        redraw_more(&mut cx);
        assert_in_the_panel(&mut cx);
        cx.simulate_resize(size(px(1280.), px(900.)));
        redraw_more(&mut cx);

        // Another agent's tab: its panel has the block, the hidden one not.
        let other = agent_tab(&workspace, &folder, "Another task", &mut cx);
        redraw_more(&mut cx);
        assert_in_the_panel(&mut cx);
        session.read_with(&cx, |session, _| assert!(!session.has_ciel_slot()));
        other.read_with(&cx, |other, _| assert!(other.has_ciel_slot()));

        // Back to the first, already drawn: one page, moved there.
        let (page, _) = workspace.read_with(&cx, |ws, _| ws.ciel_page().unwrap());
        workspace.update_in(&mut cx, |ws, window, cx| ws.activate(0, window, cx));
        redraw_more(&mut cx);
        assert_in_the_panel(&mut cx);
        session.read_with(&cx, |session, _| assert!(session.has_ciel_slot()));
        other.read_with(&cx, |other, _| assert!(!other.has_ciel_slot()));
        let (same, _) = workspace.read_with(&cx, |ws, _| ws.ciel_page().unwrap());
        assert_eq!(same.entity_id(), page.entity_id(), "the page is reused");
        workspace.update_in(&mut cx, |ws, window, cx| ws.activate(1, window, cx));
        redraw_more(&mut cx);
        other.read_with(&cx, |other, _| assert!(other.has_ciel_slot()));

        // Another task list style: no panel, no block, no page.
        cx.update(|_, cx| {
            crate::features::session::todo_style::set_test_style(
                gentle_core::todo_view::TodoStyle::Island,
                cx,
            );
        });
        other.update(&mut cx, |_, cx| cx.notify());
        redraw_more(&mut cx);
        assert!(cx.debug_bounds(PANEL).is_none());
        assert!(cx.debug_bounds(LEFT).is_none());
        assert!(cx.debug_bounds(RIGHT).is_none());
        workspace.read_with(&cx, |ws, _| assert!(ws.ciel_page().is_none()));
        other.read_with(&cx, |other, _| assert!(!other.has_ciel_slot()));
    }

    #[gpui::test]
    fn the_task_panel_has_no_block_with_another_placement(cx: &mut TestAppContext) {
        let folder = Folder::new();
        let (workspace, mut cx, session) = drawn_agent(cx, &folder, Placement::Off, 1280.);
        assert!(cx.debug_bounds("todo-panel").is_some());
        assert!(cx.debug_bounds(PANEL).is_none());
        session.read_with(&cx, |session, _| assert!(!session.has_ciel_slot()));
        workspace.read_with(&cx, |ws, _| assert!(ws.ciel_page().is_none()));

        // Chosen: it comes.
        cx.update(|_, cx| crate::features::ciel::set_for_test(Placement::Panel, cx));
        redraw_more(&mut cx);
        assert_in_the_panel(&mut cx);
    }

    #[gpui::test]
    fn the_panel_placement_opens_the_task_panel_with_no_tasks(cx: &mut TestAppContext) {
        let folder = Folder::new();
        let (workspace, mut cx, session) = drawn_agent(cx, &folder, Placement::Panel, 1280.);
        session.update(&mut cx, |session, cx| session.apply_todo(Vec::new(), cx));
        redraw_more(&mut cx);
        let block = cx.debug_bounds(PANEL).expect("the block with no tasks");
        let panel = cx.debug_bounds("todo-panel").expect("the task panel");
        assert!(
            block.left() >= panel.left()
                && block.right() <= panel.right()
                && block.top() >= panel.top()
                && block.bottom() <= panel.bottom(),
            "{block:?} inside {panel:?}"
        );
        assert!(cx.debug_bounds("todo-panel-tasks-card").is_none());
        session.read_with(&cx, |session, _| assert!(session.has_ciel_slot()));

        // Another placement: an agent with nothing to list has no panel.
        cx.update(|_, cx| crate::features::ciel::set_for_test(Placement::Off, cx));
        session.update(&mut cx, |_, cx| cx.notify());
        redraw_more(&mut cx);
        assert!(cx.debug_bounds("todo-panel").is_none());
        assert!(cx.debug_bounds(PANEL).is_none());
        workspace.read_with(&cx, |ws, _| assert!(ws.ciel_page().is_none()));
    }

    /// A still of the scene: a 2 × 2 picture, half transparent.
    fn still() -> gpui_kit::RenderImage {
        let mut picture = image::RgbaImage::new(2, 2);
        picture.put_pixel(0, 0, image::Rgba([255, 0, 0, 255]));
        let mut png = std::io::Cursor::new(Vec::new());
        image::DynamicImage::ImageRgba8(picture)
            .write_to(&mut png, image::ImageFormat::Png)
            .unwrap();
        crate::features::ciel::decode_still(png.get_ref()).unwrap()
    }

    const STILL: &str = crate::features::ciel::STILL_SELECTOR;

    /// Cover the window with a toast, as anything that covers it does.
    fn cover(cx: &mut VisualTestContext) {
        use gpui_kit::component::WindowExt as _;
        cx.update(|window, cx| {
            window.push_notification(
                gpui_kit::component::notification::Notification::info("covered"),
                cx,
            );
        });
    }

    /// `inner` lies within `outer`.
    fn within(inner: Bounds<gpui_kit::Pixels>, outer: Bounds<gpui_kit::Pixels>) -> bool {
        inner.left() >= outer.left()
            && inner.right() <= outer.right()
            && inner.top() >= outer.top()
            && inner.bottom() <= outer.bottom()
    }

    #[gpui::test]
    fn a_covered_block_draws_the_scenes_still_in_its_place(cx: &mut TestAppContext) {
        let folder = Folder::new();
        let (workspace, mut cx) = drawn(cx, &folder, Placement::Left);
        assert!(cx.debug_bounds(LEFT).is_some());
        assert!(cx.debug_bounds(STILL).is_none(), "no still yet");

        // Covered with no still yet: an empty block, as before.
        cover(&mut cx);
        redraw(&mut cx);
        let (page, _) = workspace.read_with(&cx, |ws, _| ws.ciel_page().unwrap());
        page.read_with(&cx, |page, _| assert!(page.is_covered()));
        assert!(cx.debug_bounds(LEFT).is_some(), "the block keeps its place");
        assert!(cx.debug_bounds(STILL).is_none());

        // With a still: drawn where the page was, under the toast.
        workspace.update(&mut cx, |ws, cx| {
            ws.set_ciel_still(still());
            cx.notify();
        });
        redraw(&mut cx);
        let block = cx.debug_bounds(LEFT).unwrap();
        let drawn = cx.debug_bounds(STILL).expect("the still while covered");
        assert!(within(drawn, block), "{drawn:?} inside {block:?}");
    }

    #[gpui::test]
    fn an_uncovered_block_shows_its_page_and_no_still(cx: &mut TestAppContext) {
        let folder = Folder::new();
        let (workspace, mut cx) = drawn(cx, &folder, Placement::Right);
        workspace.update(&mut cx, |ws, cx| {
            ws.set_ciel_still(still());
            cx.notify();
        });
        redraw(&mut cx);
        assert!(cx.debug_bounds(RIGHT).is_some());
        let (page, _) = workspace.read_with(&cx, |ws, _| ws.ciel_page().unwrap());
        page.read_with(&cx, |page, _| assert!(!page.is_covered()));
        assert!(cx.debug_bounds(STILL).is_none(), "the live page shows");

        cover(&mut cx);
        redraw(&mut cx);
        let block = cx.debug_bounds(RIGHT).unwrap();
        let drawn = cx.debug_bounds(STILL).expect("the still while covered");
        assert!(within(drawn, block), "{drawn:?} inside {block:?}");
    }

    #[gpui::test]
    fn the_task_panels_block_draws_the_still_while_covered(cx: &mut TestAppContext) {
        let folder = Folder::new();
        let (workspace, mut cx, _session) = drawn_agent(cx, &folder, Placement::Panel, 1280.);
        workspace.update(&mut cx, |ws, cx| {
            ws.set_ciel_still(still());
            cx.notify();
        });
        redraw_more(&mut cx);
        assert!(cx.debug_bounds(PANEL).is_some());
        assert!(cx.debug_bounds(STILL).is_none(), "the live page shows");

        cover(&mut cx);
        redraw_more(&mut cx);
        let block = cx.debug_bounds(PANEL).expect("the block keeps its place");
        let drawn = cx.debug_bounds(STILL).expect("the still while covered");
        assert!(within(drawn, block), "{drawn:?} inside {block:?}");
    }

    #[gpui::test]
    fn the_still_goes_with_its_scene_and_with_the_page(cx: &mut TestAppContext) {
        let space = Space::new("A".into(), std::env::temp_dir());
        with_workspace(cx, vec![space], 0, |ws, window, cx| {
            crate::features::ciel::set_for_test(Placement::Left, cx);
            crate::features::ciel::set_native_scenes_for_test(false, cx);
            let pane = file_tab(ws, "a.txt", window, cx);
            ws.set_ciel_room(room(800.), cx);
            ws.sync_ciel(true, false, window, cx);
            ws.set_ciel_still(still());

            // The same scene, covered or not: it stays.
            ws.sync_ciel(true, true, window, cx);
            ws.sync_ciel(true, false, window, cx);
            assert!(ws.has_ciel_still());

            // Another scene: the last one's still goes.
            ws.panes.get_mut(&pane).unwrap().scene = Scene::Processing;
            ws.sync_ciel(true, true, window, cx);
            assert!(!ws.has_ciel_still(), "a still of another scene");

            // Hidden: the page and its still go.
            ws.set_ciel_still(still());
            ws.sync_ciel(false, false, window, cx);
            assert!(ws.ciel_page().is_none());
            assert!(!ws.has_ciel_still());
        });
    }

    const CAPTION: &str = crate::features::ciel::CAPTION_SELECTOR;

    /// The companion's caption sits right under `block`, as wide as it,
    /// naming it `name` on one centered line.
    fn assert_caption_under(block: &'static str, name: &str, cx: &mut VisualTestContext) {
        let scene = cx.debug_bounds(block).expect("the block");
        let caption = cx.debug_bounds(CAPTION).expect("the name caption");
        assert!(
            f32::from(caption.top() - scene.bottom()).abs() <= 1.,
            "{caption:?} right under {scene:?}"
        );
        assert!(
            f32::from(caption.left() - scene.left()).abs() <= 1.
                && f32::from(caption.right() - scene.right()).abs() <= 1.,
            "{caption:?} as wide as {scene:?}"
        );
        let selector: &'static str = format!("{CAPTION}-{name}").leak();
        let text = cx
            .debug_bounds(selector)
            .unwrap_or_else(|| panic!("the caption says {name}"));
        assert!(within(text, caption), "{text:?} inside {caption:?}");
        let gaps = (text.left() - caption.left()) - (caption.right() - text.right());
        assert!(
            f32::from(gaps).abs() <= 1.,
            "centered: {text:?} in {caption:?}"
        );
    }

    #[gpui::test]
    fn the_companions_name_shows_under_the_block_in_every_place(cx: &mut TestAppContext) {
        let folder = Folder::new();
        let (_workspace, mut cx) = drawn(cx, &folder, Placement::Left);
        assert_caption_under(LEFT, "Companion", &mut cx);

        cx.update(|_, cx| {
            crate::features::ciel::set_companion_name_for_test(" Aria ", cx);
            crate::features::ciel::set_for_test(Placement::Right, cx);
        });
        redraw(&mut cx);
        assert_caption_under(RIGHT, "Aria", &mut cx);
        assert!(cx.debug_bounds("ciel-companion-name-Companion").is_none());
    }

    #[gpui::test]
    fn the_task_panels_block_names_the_companion_under_it(cx: &mut TestAppContext) {
        let folder = Folder::new();
        let (workspace, mut cx, _session) = drawn_agent(cx, &folder, Placement::Panel, 1280.);
        assert_caption_under(PANEL, "Companion", &mut cx);
        let panel = cx.debug_bounds("todo-panel").unwrap();
        let caption = cx.debug_bounds(CAPTION).unwrap();
        assert!(within(caption, panel), "{caption:?} inside {panel:?}");

        // Named, and covered: the still draws and the caption stays.
        cx.update(|_, cx| crate::features::ciel::set_companion_name_for_test("Aria", cx));
        workspace.update(&mut cx, |ws, cx| {
            ws.set_ciel_still(still());
            cx.notify();
        });
        cover(&mut cx);
        redraw_more(&mut cx);
        assert!(cx.debug_bounds(STILL).is_some(), "the still while covered");
        assert_caption_under(PANEL, "Aria", &mut cx);
    }

    #[gpui::test]
    fn a_covered_sidebar_block_keeps_its_caption_under_the_still(cx: &mut TestAppContext) {
        let folder = Folder::new();
        let (workspace, mut cx) = drawn(cx, &folder, Placement::Left);
        workspace.update(&mut cx, |ws, cx| {
            ws.set_ciel_still(still());
            cx.notify();
        });
        cover(&mut cx);
        redraw(&mut cx);
        assert!(cx.debug_bounds(STILL).is_some(), "the still while covered");
        assert_caption_under(LEFT, "Companion", &mut cx);
    }

    #[gpui::test]
    fn a_short_sidebar_keeps_its_list_and_drops_the_block(cx: &mut TestAppContext) {
        let space = Space::new("A".into(), std::env::temp_dir());
        with_workspace(cx, vec![space], 0, |ws, window, cx| {
            crate::features::ciel::set_for_test(Placement::Left, cx);
            crate::features::ciel::set_native_scenes_for_test(false, cx);
            file_tab(ws, "a.txt", window, cx);
            ws.set_ciel_room(room(300.), cx);
            ws.sync_ciel(true, false, window, cx);
            assert!(ws.ciel_page().is_none(), "the list keeps priority");

            ws.set_ciel_room(room(800.), cx);
            ws.sync_ciel(true, false, window, cx);
            assert!(ws.ciel_page().is_some(), "a taller window shows it again");
        });
    }

    const IDLE: &str = crate::features::ciel::idle::SELECTOR;
    const RAPHAEL: &str = crate::features::ciel::raphael::SELECTOR;
    const EXPLORER: &str = crate::features::ciel::explorer::SELECTOR;
    const PROCESSING: &str = crate::features::ciel::processing::SELECTOR;

    /// The native scene paints inside `block`, with no page and no still:
    /// the Idle one, as the agent waits.
    fn assert_native_in(
        block: &'static str,
        workspace: &Entity<Workspace>,
        cx: &mut VisualTestContext,
    ) {
        let bounds = cx.debug_bounds(block).expect("the block");
        let scene = cx.debug_bounds(IDLE).expect("the native scene");
        assert!(within(scene, bounds), "{scene:?} inside {bounds:?}");
        assert!(cx.debug_bounds(STILL).is_none(), "no still");
        workspace.read_with(cx, |ws, _| {
            assert!(ws.ciel_page().is_none(), "no web view");
            assert!(ws.ciel_native().is_some());
        });
    }

    #[gpui::test]
    fn the_native_scene_shows_in_each_sidebar_with_no_page_and_no_still(cx: &mut TestAppContext) {
        let folder = Folder::new();
        let (workspace, mut cx) = drawn_as(cx, &folder, Placement::Left, true);
        assert_native_in(LEFT, &workspace, &mut cx);
        assert_caption_under(LEFT, "Companion", &mut cx);
        assert!(cx.debug_bounds(RIGHT).is_none());

        // Covered: GPUI draws over it; it stays, with no still.
        cover(&mut cx);
        redraw(&mut cx);
        assert_native_in(LEFT, &workspace, &mut cx);
        assert_caption_under(LEFT, "Companion", &mut cx);

        cx.update(|_, cx| crate::features::ciel::set_for_test(Placement::Right, cx));
        redraw(&mut cx);
        assert_native_in(RIGHT, &workspace, &mut cx);
        assert!(cx.debug_bounds(LEFT).is_none());

        // Off: no block, no scene.
        cx.update(|_, cx| crate::features::ciel::set_for_test(Placement::Off, cx));
        redraw(&mut cx);
        assert!(cx.debug_bounds(IDLE).is_none());
        workspace.read_with(&cx, |ws, _| assert!(ws.ciel_native().is_none()));
    }

    #[gpui::test]
    fn the_native_block_keeps_the_web_blocks_place_size_and_caption(cx: &mut TestAppContext) {
        let folder = Folder::new();
        let (workspace, mut cx) = drawn(cx, &folder, Placement::Right);
        let web_block = cx.debug_bounds(RIGHT).expect("the web block");
        let web_caption = cx.debug_bounds(CAPTION).expect("its caption");
        workspace.read_with(&cx, |ws, _| assert!(ws.ciel_native().is_none()));

        cx.update(|_, cx| crate::features::ciel::set_native_scenes_for_test(true, cx));
        redraw(&mut cx);
        assert_native_in(RIGHT, &workspace, &mut cx);
        assert_eq!(cx.debug_bounds(RIGHT), Some(web_block));
        assert_eq!(cx.debug_bounds(CAPTION), Some(web_caption));
        assert_eq!(cx.debug_bounds(IDLE), Some(web_block), "it fills the block");
    }

    #[gpui::test]
    fn the_task_panel_paints_the_native_scene(cx: &mut TestAppContext) {
        let folder = Folder::new();
        let (workspace, mut cx, session) =
            drawn_agent_as(cx, &folder, Placement::Panel, 1280., true);
        assert_in_the_panel(&mut cx);
        assert_native_in(PANEL, &workspace, &mut cx);
        assert_caption_under(PANEL, "Companion", &mut cx);
        session.read_with(&cx, |session, _| assert!(session.has_ciel_slot()));

        cover(&mut cx);
        redraw_more(&mut cx);
        assert_native_in(PANEL, &workspace, &mut cx);
        assert_caption_under(PANEL, "Companion", &mut cx);
    }

    #[gpui::test]
    fn alerts_keep_the_native_scene_and_the_agents_state_picks_it(cx: &mut TestAppContext) {
        use gentle_core::ciel::{Alert, NativeScene};
        let space = Space::new("A".into(), std::env::temp_dir());
        with_workspace(cx, vec![space], 0, |ws, window, cx| {
            crate::features::ciel::set_for_test(Placement::Left, cx);
            crate::features::ciel::set_native_scenes_for_test(true, cx);
            crate::features::ciel::set_sound_for_test(Alert::Failed, Some("failed.wav"), cx);
            let pane = file_tab(ws, "a.txt", window, cx);
            ws.set_ciel_room(room(800.), cx);
            ws.sync_ciel(true, false, window, cx);
            let scene = ws.ciel_native().expect("the native scene");
            assert_eq!(scene.scene(), NativeScene::Idle, "the agent waits");
            assert!(ws.ciel_page().is_none());

            // A failure, a decision, a covered window: the same scene, no
            // page, no still.
            ws.panes.get_mut(&pane).unwrap().failures = 1;
            ws.sync_ciel(true, false, window, cx);
            ws.panes.get_mut(&pane).unwrap().needs_you = true;
            ws.sync_ciel(true, true, window, cx);
            let same = ws.ciel_native().expect("still shown");
            assert_eq!(same.entity_id(), scene.entity_id());
            assert!(ws.ciel_page().is_none());
            assert!(!ws.has_ciel_still());
            let _ = crate::features::ciel::take_sounds_played_for_test(cx);

            // Exploring: Explorer, in a view of its own (each scene here has
            // shown its second first).
            hold_passes(ws);
            ws.panes.get_mut(&pane).unwrap().scene = Scene::Explorer;
            ws.sync_ciel(true, false, window, cx);
            let exploring = ws.ciel_native().expect("the exploring scene");
            assert_eq!(exploring.scene(), NativeScene::Explorer);
            assert_ne!(exploring.entity_id(), scene.entity_id());
            assert!(ws.ciel_page().is_none());

            // Reasoning: Raphael, in a view of its own.
            hold_passes(ws);
            ws.panes.get_mut(&pane).unwrap().scene = Scene::Raphael;
            ws.sync_ciel(true, false, window, cx);
            let reasoning = ws.ciel_native().expect("the reasoning scene");
            assert_eq!(reasoning.scene(), NativeScene::Raphael);
            assert_ne!(reasoning.entity_id(), exploring.entity_id());
            assert!(ws.ciel_page().is_none());

            // Working: Processing, in a view of its own.
            hold_passes(ws);
            ws.panes.get_mut(&pane).unwrap().scene = Scene::Processing;
            ws.sync_ciel(true, false, window, cx);
            let working = ws.ciel_native().expect("the working scene");
            assert_eq!(working.scene(), NativeScene::Processing);
            assert_ne!(working.entity_id(), reasoning.entity_id());
            assert!(ws.ciel_page().is_none());

            // Hidden: it goes.
            ws.sync_ciel(false, false, window, cx);
            assert!(ws.ciel_native().is_none());
        });
    }

    #[gpui::test]
    fn the_native_scene_draws_the_alert_and_plays_its_imported_sound(cx: &mut TestAppContext) {
        use gentle_core::ciel::Alert;
        use gentle_core::scenes::alert::AlertKind;
        use std::time::Duration;
        let space = Space::new("A".into(), std::env::temp_dir());
        with_workspace(cx, vec![space], 0, |ws, window, cx| {
            crate::features::ciel::set_for_test(Placement::Left, cx);
            crate::features::ciel::set_native_scenes_for_test(true, cx);
            crate::features::ciel::set_sound_for_test(Alert::Failed, Some("failed.wav"), cx);
            crate::features::ciel::set_sound_for_test(Alert::Warning, None, cx);
            let _ = crate::features::ciel::take_sounds_played_for_test(cx);
            let pane = file_tab(ws, "a.txt", window, cx);
            ws.set_ciel_room(room(800.), cx);
            ws.sync_ciel(true, false, window, cx);
            let shown = |ws: &Workspace, cx: &gpui_kit::App| ws.ciel_native().unwrap().alert(cx);
            assert_eq!(shown(ws, cx), None, "nothing to alert");

            // A decision waits: the warning, for an hour; no sound imported
            // for it, so none plays.
            ws.panes.get_mut(&pane).unwrap().needs_you = true;
            ws.sync_ciel(true, false, window, cx);
            let warning = shown(ws, cx).expect("the warning");
            assert_eq!(warning.kind, AlertKind::Warning);
            assert_eq!(warning.duration, Duration::from_secs(3600));
            assert!(crate::features::ciel::take_sounds_played_for_test(cx).is_empty());

            // Answered: it goes at once.
            ws.panes.get_mut(&pane).unwrap().needs_you = false;
            ws.sync_ciel(true, false, window, cx);
            assert_eq!(shown(ws, cx), None, "answered");

            // Waiting again, then a tool fails: the failure replaces the
            // warning, for five seconds, and its imported sound plays once.
            ws.panes.get_mut(&pane).unwrap().needs_you = true;
            ws.sync_ciel(true, false, window, cx);
            assert_eq!(shown(ws, cx).unwrap().kind, AlertKind::Warning);
            ws.panes.get_mut(&pane).unwrap().failures = 1;
            ws.sync_ciel(true, false, window, cx);
            let failed = shown(ws, cx).expect("the failure");
            assert_eq!(failed.kind, AlertKind::Failed);
            assert_eq!(failed.duration, Duration::from_secs(5));
            assert_eq!(
                crate::features::ciel::take_sounds_played_for_test(cx),
                ["failed.wav"]
            );
            ws.sync_ciel(true, false, window, cx);
            assert!(
                crate::features::ciel::take_sounds_played_for_test(cx).is_empty(),
                "once"
            );

            // Another scene: a new view, the same alert over it.
            let before = ws.ciel_native().unwrap();
            hold_passes(ws);
            ws.panes.get_mut(&pane).unwrap().scene = Scene::Processing;
            ws.sync_ciel(true, false, window, cx);
            let after = ws.ciel_native().unwrap();
            assert_ne!(after.entity_id(), before.entity_id());
            assert_eq!(after.alert(cx), Some(failed));

            // Another tab: the alert follows the focused pane, and goes.
            file_tab(ws, "b.txt", window, cx);
            ws.sync_ciel(true, false, window, cx);
            assert_eq!(shown(ws, cx), None);
            assert!(crate::features::ciel::take_sounds_played_for_test(cx).is_empty());
        });
    }

    #[gpui::test]
    fn the_alert_overlay_draws_inside_the_native_block(cx: &mut TestAppContext) {
        const ALERT: &str = crate::features::ciel::painter::ALERT_SELECTOR;
        let folder = Folder::new();
        let (workspace, mut cx) = drawn_as(cx, &folder, Placement::Left, true);
        assert!(cx.debug_bounds(ALERT).is_none(), "no alert");
        workspace.update_in(&mut cx, |ws, window, cx| {
            let pane = file_tab(ws, "a.txt", window, cx);
            ws.panes.get_mut(&pane).unwrap().needs_you = true;
            cx.notify();
        });
        redraw(&mut cx);
        let block = cx.debug_bounds(LEFT).expect("the block");
        let overlay = cx.debug_bounds(ALERT).expect("the warning's overlay");
        assert!(within(overlay, block), "{overlay:?} inside {block:?}");
    }

    #[gpui::test]
    fn a_scene_change_drops_the_last_scenes_images(cx: &mut TestAppContext) {
        use gentle_core::ciel::NativeScene;
        let folder = Folder::new();
        let (workspace, mut cx) = drawn_as(cx, &folder, Placement::Left, true);
        let idle = workspace
            .read_with(&cx, |ws, _| ws.ciel_native())
            .expect("the Idle scene");
        assert_eq!(idle.scene(), NativeScene::Idle);
        assert!(cx.update(|_, cx| idle.images_held(cx)) > 0, "it drew");

        let pane = workspace.update_in(&mut cx, |ws, window, cx| {
            let pane = file_tab(ws, "a.txt", window, cx);
            hold_passes(ws);
            ws.panes.get_mut(&pane).unwrap().scene = Scene::Raphael;
            cx.notify();
            pane
        });
        redraw(&mut cx);
        let raphael = workspace
            .read_with(&cx, |ws, _| ws.ciel_native())
            .expect("the Raphael scene");
        assert_eq!(raphael.scene(), NativeScene::Raphael);
        let block = cx.debug_bounds(LEFT).expect("the block");
        let scene = cx.debug_bounds(RAPHAEL).expect("Raphael draws");
        assert!(within(scene, block), "{scene:?} inside {block:?}");
        assert!(cx.debug_bounds(IDLE).is_none());
        assert_eq!(cx.update(|_, cx| idle.images_held(cx)), 0, "Idle's went");
        assert!(cx.update(|_, cx| raphael.images_held(cx)) > 0, "it drew");

        // Waiting again: a new Idle view, and Raphael's images go.
        workspace.update(&mut cx, |ws, cx| {
            hold_passes(ws);
            ws.panes.get_mut(&pane).unwrap().scene = Scene::Idle;
            cx.notify();
        });
        redraw(&mut cx);
        let again = workspace
            .read_with(&cx, |ws, _| ws.ciel_native())
            .expect("the Idle scene again");
        assert_eq!(again.scene(), NativeScene::Idle);
        assert_ne!(again.entity_id(), idle.entity_id());
        assert_eq!(cx.update(|_, cx| raphael.images_held(cx)), 0);
        assert!(cx.debug_bounds(IDLE).is_some());

        // Exploring: the Explorer scene, and the new Idle's images go.
        workspace.update(&mut cx, |ws, cx| {
            hold_passes(ws);
            ws.panes.get_mut(&pane).unwrap().scene = Scene::Explorer;
            cx.notify();
        });
        redraw(&mut cx);
        let explorer = workspace
            .read_with(&cx, |ws, _| ws.ciel_native())
            .expect("the Explorer scene");
        assert_eq!(explorer.scene(), NativeScene::Explorer);
        let block = cx.debug_bounds(LEFT).expect("the block");
        let scene = cx.debug_bounds(EXPLORER).expect("Explorer draws");
        assert!(within(scene, block), "{scene:?} inside {block:?}");
        assert!(cx.debug_bounds(IDLE).is_none());
        assert_eq!(cx.update(|_, cx| again.images_held(cx)), 0, "Idle's went");
        assert!(cx.update(|_, cx| explorer.images_held(cx)) > 0, "it drew");

        // Working: Processing, and Explorer's images go.
        workspace.update(&mut cx, |ws, cx| {
            hold_passes(ws);
            ws.panes.get_mut(&pane).unwrap().scene = Scene::Processing;
            cx.notify();
        });
        redraw(&mut cx);
        let working = workspace
            .read_with(&cx, |ws, _| ws.ciel_native())
            .expect("the Processing scene");
        assert_eq!(working.scene(), NativeScene::Processing);
        let block = cx.debug_bounds(LEFT).expect("the block");
        let scene = cx.debug_bounds(PROCESSING).expect("Processing draws");
        assert!(within(scene, block), "{scene:?} inside {block:?}");
        assert_eq!(cx.update(|_, cx| explorer.images_held(cx)), 0);
        assert!(cx.debug_bounds(EXPLORER).is_none());
        assert!(cx.update(|_, cx| working.images_held(cx)) > 0, "it drew");

        // Reasoning again: Raphael, and Processing's images go.
        workspace.update(&mut cx, |ws, cx| {
            hold_passes(ws);
            ws.panes.get_mut(&pane).unwrap().scene = Scene::Raphael;
            cx.notify();
        });
        redraw(&mut cx);
        let reasoning = workspace
            .read_with(&cx, |ws, _| ws.ciel_native())
            .expect("the Raphael scene again");
        assert_eq!(reasoning.scene(), NativeScene::Raphael);
        assert_eq!(cx.update(|_, cx| working.images_held(cx)), 0);
        assert!(cx.debug_bounds(PROCESSING).is_none());
        assert!(cx.debug_bounds(RAPHAEL).is_some());
    }

    /// The pane of `session`.
    fn pane_of(ws: &Workspace, session: &Entity<crate::features::session::SessionView>) -> PaneId {
        *ws.panes
            .iter()
            .find(|(_, pane)| pane.session.as_ref() == Some(session))
            .expect("its pane")
            .0
    }

    /// An agent's pane and its session.
    type AgentPane = (PaneId, Entity<crate::features::session::SessionView>);

    /// Two agents split side by side in one tab, both with a task, the
    /// scene placed in the task panel as native scenes.
    fn split_agents(
        cx: &mut TestAppContext,
        folder: &Folder,
    ) -> (Entity<Workspace>, VisualTestContext, [AgentPane; 2]) {
        let (workspace, mut cx, first) = drawn_agent_as(cx, folder, Placement::Panel, 2400., true);
        let dir = folder.0.clone();
        let second = workspace.update_in(&mut cx, |ws, window, cx| {
            let session = cx.new(|cx| {
                crate::features::session::SessionView::new(dir.clone(), None, window, cx, false)
            });
            session.update(cx, |session, cx| {
                session.apply_todo(
                    vec![gentle_core::tools::TodoTask {
                        title: "Split".into(),
                        status: "in_progress".into(),
                        note: None,
                    }],
                    cx,
                )
            });
            let id = ws.agent_pane(session.clone(), dir, None, window, cx);
            let focused = ws.focused_pane().unwrap();
            ws.split_built_pane(
                focused,
                id,
                super::super::super::SplitAxis::Horizontal,
                false,
                window,
                cx,
            );
            session
        });
        redraw_more(&mut cx);
        let panes = workspace.read_with(&cx, |ws, _| {
            [
                (pane_of(ws, &first), first.clone()),
                (pane_of(ws, &second), second.clone()),
            ]
        });
        (workspace, cx, panes)
    }

    #[gpui::test]
    fn in_the_task_panel_each_split_agent_shows_its_own_scene(cx: &mut TestAppContext) {
        use gentle_core::ciel::NativeScene;
        let folder = Folder::new();
        let (workspace, mut cx, [(a, first), (b, second)]) = split_agents(cx, &folder);
        workspace.update(&mut cx, |ws, cx| {
            hold_passes(ws);
            ws.panes.get_mut(&a).unwrap().scene = Scene::Explorer;
            ws.panes.get_mut(&b).unwrap().scene = Scene::Processing;
            cx.notify();
        });
        redraw_more(&mut cx);
        let views = workspace.read_with(&cx, |ws, _| {
            [ws.ciel_panel_native(a), ws.ciel_panel_native(b)]
        });
        let [Some(one), Some(two)] = views else {
            panic!(
                "a scene for each agent: {views:?}",
                views = views.map(|v| v.is_some())
            );
        };
        assert_eq!(one.scene(), NativeScene::Explorer);
        assert_eq!(two.scene(), NativeScene::Processing);
        first.read_with(&cx, |s, _| {
            assert_eq!(s.ciel_shown(), Some(one.entity_id()))
        });
        second.read_with(&cx, |s, _| {
            assert_eq!(s.ciel_shown(), Some(two.entity_id()))
        });
        assert!(cx.update(|_, cx| one.images_held(cx)) > 0, "it drew");
        assert!(cx.update(|_, cx| two.images_held(cx)) > 0, "it drew");
    }

    #[gpui::test]
    fn each_split_agents_scene_shows_its_own_current_alert(cx: &mut TestAppContext) {
        use gentle_core::scenes::alert::AlertKind;
        use std::time::{Duration, Instant};
        let folder = Folder::new();
        let (workspace, mut cx, [(a, _), (b, _)]) = split_agents(cx, &folder);
        let now = Instant::now();
        workspace.update(&mut cx, |ws, cx| {
            // A failure that played out, and a decision still waiting.
            let failed = ws.panes.get_mut(&a).unwrap();
            failed.failures = 1;
            failed.failed_at = now.checked_sub(Duration::from_secs(6));
            let waits = ws.panes.get_mut(&b).unwrap();
            waits.needs_you = true;
            waits.waiting_since = Some(now);
            cx.notify();
        });
        redraw_more(&mut cx);
        let alerts = workspace.read_with(&cx, |ws, cx| {
            [a, b].map(|id| {
                ws.ciel_panel_native(id)
                    .map(|view| view.alert(cx).map(|a| a.kind))
            })
        });
        assert_eq!(alerts, [Some(None), Some(Some(AlertKind::Warning))]);

        // A fresh failure: its own pane shows it.
        workspace.update(&mut cx, |ws, cx| {
            ws.panes.get_mut(&a).unwrap().failed_at = Some(Instant::now());
            cx.notify();
        });
        redraw_more(&mut cx);
        let kind = workspace.read_with(&cx, |ws, cx| {
            ws.ciel_panel_native(a)
                .and_then(|view| view.alert(cx))
                .map(|a| a.kind)
        });
        assert_eq!(kind, Some(AlertKind::Failed));
    }

    #[gpui::test]
    fn another_tab_takes_back_the_split_agents_scenes(cx: &mut TestAppContext) {
        let folder = Folder::new();
        let (workspace, mut cx, [(a, first), (b, second)]) = split_agents(cx, &folder);
        let views = workspace.read_with(&cx, |ws, _| {
            [ws.ciel_panel_native(a), ws.ciel_panel_native(b)].map(Option::unwrap)
        });
        let other = agent_tab(&workspace, &folder, "Another task", &mut cx);
        redraw_more(&mut cx);
        first.read_with(&cx, |s, _| assert!(!s.has_ciel_slot()));
        second.read_with(&cx, |s, _| assert!(!s.has_ciel_slot()));
        other.read_with(&cx, |s, _| assert!(s.ciel_shown().is_some()));
        workspace.read_with(&cx, |ws, _| {
            assert!(ws.ciel_panel_native(a).is_none());
            assert!(ws.ciel_panel_native(b).is_none());
        });
        for view in &views {
            assert_eq!(cx.update(|_, cx| view.images_held(cx)), 0, "released");
        }

        // In a sidebar: one block, the focused agent's, and no slots.
        workspace.update_in(&mut cx, |ws, window, cx| {
            ws.set_tab_layout(TabLayout::Vertical, cx);
            ws.activate(0, window, cx)
        });
        cx.update(|_, cx| crate::features::ciel::set_for_test(Placement::Left, cx));
        redraw_more(&mut cx);
        for session in [&first, &second, &other] {
            session.read_with(&cx, |s, _| assert!(!s.has_ciel_slot()));
        }
        workspace.read_with(&cx, |ws, _| {
            assert!(ws.ciel_native().is_some(), "one block");
            assert!(ws.ciel_panel_native(a).is_none());
            assert!(ws.ciel_panel_native(b).is_none());
        });
    }

    /// Let the shown scenes' hold (`SCENE_HOLD_MS`) pass: the next scene
    /// change applies at once.
    /// (The shown scenes are made that much older: advancing the executor's
    /// clock inside an update would run their wake-ups there.)
    fn hold_passes(ws: &mut Workspace) {
        let hold = std::time::Duration::from_millis(gentle_core::ciel::SCENE_HOLD_MS);
        let panels = ws.ciel.panels.values_mut().map(|panel| &mut panel.native);
        for held in ws.ciel.native.iter_mut().chain(panels) {
            held.since = held.since.checked_sub(hold).expect("an earlier instant");
        }
    }

    /// Let `ms` pass on the test clock (`SCENE_HOLD_MS` and the timers).
    fn pass(ms: u64, cx: &mut VisualTestContext) {
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(ms));
    }

    #[gpui::test]
    fn a_scene_shows_at_least_a_second_then_jumps_to_the_latest(cx: &mut TestAppContext) {
        use gentle_core::ciel::{NativeScene, SCENE_HOLD_MS};
        use gentle_core::scenes::alert::AlertKind;
        let folder = Folder::new();
        let (workspace, mut cx) = drawn_as(cx, &folder, Placement::Left, true);
        let pane = workspace.update_in(&mut cx, |ws, window, cx| file_tab(ws, "a.txt", window, cx));
        redraw(&mut cx);
        let idle = workspace.read_with(&cx, |ws, _| ws.ciel_native()).unwrap();
        assert_eq!(idle.scene(), NativeScene::Idle);
        let shown = |cx: &mut VisualTestContext| {
            workspace
                .read_with(cx, |ws, _| ws.ciel_native())
                .expect("a scene")
        };

        // Within the second: Explorer, then Raphael; Idle stays.
        pass(300, &mut cx);
        workspace.update(&mut cx, |ws, cx| {
            ws.panes.get_mut(&pane).unwrap().scene = Scene::Explorer;
            cx.notify();
        });
        redraw(&mut cx);
        assert_eq!(shown(&mut cx).entity_id(), idle.entity_id(), "held");
        workspace.update(&mut cx, |ws, cx| {
            ws.panes.get_mut(&pane).unwrap().scene = Scene::Raphael;
            cx.notify();
        });
        redraw(&mut cx);
        assert_eq!(shown(&mut cx).entity_id(), idle.entity_id(), "held");

        // An alert during the hold: over the held scene at once.
        workspace.update(&mut cx, |ws, cx| {
            ws.panes.get_mut(&pane).unwrap().needs_you = true;
            cx.notify();
        });
        redraw(&mut cx);
        let kind = workspace.read_with(&cx, |ws, cx| {
            ws.ciel_native().and_then(|v| v.alert(cx)).map(|a| a.kind)
        });
        assert_eq!(kind, Some(AlertKind::Warning), "the alert is immediate");
        assert_eq!(shown(&mut cx).entity_id(), idle.entity_id(), "still held");

        // The second is up: a frame is asked for, and it shows the latest
        // scene (Raphael), Explorer skipped.
        let notified = Rc::new(std::cell::Cell::new(false));
        cx.update(|_, cx| {
            let notified = notified.clone();
            cx.observe(&workspace, move |_, _| notified.set(true))
                .detach()
        });
        pass(SCENE_HOLD_MS - 300, &mut cx);
        cx.run_until_parked();
        assert!(notified.get(), "the hold's end redraws");
        redraw(&mut cx);
        let raphael = shown(&mut cx);
        assert_eq!(raphael.scene(), NativeScene::Raphael);
        assert_ne!(raphael.entity_id(), idle.entity_id());
        let kind = workspace.read_with(&cx, |ws, cx| {
            ws.ciel_native().and_then(|v| v.alert(cx)).map(|a| a.kind)
        });
        assert_eq!(kind, Some(AlertKind::Warning), "the alert came along");

        // Raphael has shown a second: the next change applies at once.
        pass(SCENE_HOLD_MS, &mut cx);
        workspace.update(&mut cx, |ws, cx| {
            ws.panes.get_mut(&pane).unwrap().scene = Scene::Processing;
            cx.notify();
        });
        redraw(&mut cx);
        let working = shown(&mut cx);
        assert_eq!(working.scene(), NativeScene::Processing, "at once");

        // Away and back within the second: nothing changes after it.
        workspace.update(&mut cx, |ws, cx| {
            ws.panes.get_mut(&pane).unwrap().scene = Scene::Explorer;
            cx.notify();
        });
        redraw(&mut cx);
        workspace.update(&mut cx, |ws, cx| {
            ws.panes.get_mut(&pane).unwrap().scene = Scene::Processing;
            cx.notify();
        });
        redraw(&mut cx);
        pass(SCENE_HOLD_MS, &mut cx);
        redraw(&mut cx);
        assert_eq!(shown(&mut cx).entity_id(), working.entity_id());
    }

    #[gpui::test]
    fn each_split_agents_scene_holds_on_its_own(cx: &mut TestAppContext) {
        use gentle_core::ciel::{NativeScene, SCENE_HOLD_MS};
        let folder = Folder::new();
        let (workspace, mut cx, [(a, _), (b, _)]) = split_agents(cx, &folder);
        let scenes = |cx: &mut VisualTestContext| {
            workspace.read_with(cx, |ws, _| {
                [a, b].map(|id| ws.ciel_panel_native(id).expect("its scene"))
            })
        };
        let [idle_a, idle_b] = scenes(&mut cx);
        assert_eq!(idle_a.scene(), NativeScene::Idle);
        assert_eq!(idle_b.scene(), NativeScene::Idle);

        // A works within its first second: held.
        workspace.update(&mut cx, |ws, cx| {
            ws.panes.get_mut(&a).unwrap().scene = Scene::Explorer;
            cx.notify();
        });
        redraw_more(&mut cx);
        assert_eq!(scenes(&mut cx)[0].entity_id(), idle_a.entity_id(), "held");

        // The second is up: A shows Explorer; B, untouched, keeps Idle.
        pass(SCENE_HOLD_MS, &mut cx);
        redraw_more(&mut cx);
        let [explorer, still_b] = scenes(&mut cx);
        assert_eq!(explorer.scene(), NativeScene::Explorer);
        assert_eq!(still_b.entity_id(), idle_b.entity_id());

        // Both change now: A's Explorer just showed and holds; B's Idle has
        // shown more than a second and gives way at once.
        workspace.update(&mut cx, |ws, cx| {
            ws.panes.get_mut(&a).unwrap().scene = Scene::Processing;
            ws.panes.get_mut(&b).unwrap().scene = Scene::Processing;
            cx.notify();
        });
        redraw_more(&mut cx);
        let [held_a, working_b] = scenes(&mut cx);
        assert_eq!(held_a.entity_id(), explorer.entity_id(), "A holds");
        assert_eq!(working_b.scene(), NativeScene::Processing, "B at once");

        pass(SCENE_HOLD_MS, &mut cx);
        cx.run_until_parked();
        redraw_more(&mut cx);
        assert_eq!(scenes(&mut cx)[0].scene(), NativeScene::Processing);
    }
}
