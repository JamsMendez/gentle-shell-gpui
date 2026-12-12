//! The native scene painter: the frames of a native Companion scene
//! ([`SceneModel`]: [`raphael`](super::raphael), [`idle`](super::idle),
//! [`explorer`](super::explorer), [`processing`](super::processing))
//! painted with GPUI. Ordinary GPUI content: tooltips, menus and dialogs
//! draw over it, so it needs no still.
//!
//! A frame's display list (`gentle_core::scenes::kit::frame` documents the
//! ops) maps to GPUI as follows:
//! - circles: rounded quads;
//! - polygon batches: one filled path per batch, tessellated with the
//!   nonzero rule so overlaps fill once; a batch of one convex triangle or
//!   quad is filled as a fan of its own points instead, the same area
//!   without the tessellator ([`tessellate`]). Rings only turn from frame to
//!   frame, so a batch is tessellated once and its triangles are turned
//!   while it stays the same turned shape ([`rigid_turn`]);
//! - polylines: stroked paths; GPUI's stroker has butt caps and miter
//!   joins only, so round caps are half discs added to the path
//!   ([`round_cap`]) and joins stay mitered (the scenes' turns are
//!   shallow);
//! - segments: two triangles each ([`segment_quad`], what the stroker
//!   would make), lines of one 8-bit alpha step sharing a path
//!   ([`AlphaStepGroups`], ascending steps), with round caps as above;
//! - a polygon batch or polyline that has kept its shape, only turning,
//!   for [`MASK_AFTER`] frames (rings and their borders) is baked as an
//!   alpha mask instead (an SVG GPUI rasterizes once into its atlas,
//!   [`turning_mask`]) and drawn as one turned sprite: path vertices are
//!   GPUI's main cost per frame, and the rings have tens of thousands;
//! - stamps: images baked by the scene ([`SceneModel::bake`]), each painted
//!   in an element of its own at the stamp's alpha (GPUI applies alpha to an
//!   image only as an element's opacity). An image that holds still is
//!   baked on the UI thread once and cached by id; one of a stream
//!   ([`SceneModel::stream`]: Raphael's and Processing's nebula, Idle's and
//!   Explorer's globe and fan) is
//!   baked off the UI thread, one at a time, while the newest ready one of
//!   that stream keeps drawing, and replaces it in GPUI's atlas.
//!
//! Frames follow the display's refresh, at most the chosen rate a second
//! (`companionFps`: 30, or 60 by default, [`RAPHAEL_FPS`]; read on every
//! refresh, so a change applies at once; [`RaphaelPacer`] skips refreshes
//! of a faster display), and show the
//! scene at the time elapsed since it started, so it moves at the same
//! speed at any frame rate. It moves while the block is drawn and the
//! window lets motion run (in front, or behind with Animate in the
//! background: `backdrop::window_lets_move`), and not with reduced motion;
//! otherwise it holds its last frame. A window that holds motion also
//! holds the scene's clock ([`MotionClock`]): a redraw meanwhile (a
//! stream's image baked, the window refreshed) shows the frame it held
//! instead of the scene further on, so nothing keeps drawing it, and once
//! motion runs again the scene resumes from that frame. A block that isn't
//! drawn asks for no frames. The view is cached where it is placed
//! (`ScenePage`), so the window's other redraws reuse its last frame.
//!
//! An alert ([`SceneView::set_alert`]) draws its overlay
//! (`gentle_core::scenes::alert::overlay`) over the scene with the same
//! shape painting, keeping shapes of its own. While a failure shakes, the
//! scene draws moved and scaled ([`Shake::apply`]) under no overlay, and
//! its clock stands still ([`SceneClock`]): it resumes where it stopped.
//! Frames keep coming while the alert shakes or reveals, even with reduced
//! motion, so it never holds a shaken frame; the alert's end draws again.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::fmt::Debug;
use std::hash::{Hash, Hasher as _};
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gentle_core::ciel::{
    AlphaStepGroups, MaskInk, MotionClock, PaintRun, RaphaelPacer, TurningMask, device_snap,
    paint_runs, rigid_turn, round_cap, segment_quad, stream_to_bake, turning_mask,
};
use gentle_core::scenes::alert::AlertKind;
use gentle_core::scenes::alert::overlay::{AlertScene, Overlay, SceneClock, State};
use gentle_core::scenes::kit::frame::{Frame, Op, Point as At, Rgb};
use gentle_core::scenes::kit::raster::Bitmap;
use gpui_kit::{
    AnyElement, App, Bounds, Context, Corners, FillOptions, FillRule, Hsla,
    InteractiveElement as _, IntoElement, ParentElement as _, Path, PathBuilder, PathStyle, Pixels,
    Point, Radians, Render, RenderImage, Rgba, ScaledPixels, SharedString, Styled as _, Task,
    TransformationMatrix, Window, canvas, div, fill, point, px, size,
};

#[cfg(doc)]
use gentle_core::ciel::RAPHAEL_FPS;
#[cfg(doc)]
use gentle_core::scenes::alert::overlay::Shake;

/// A native scene the painter draws: its frames and how its images bake.
pub trait SceneModel: Default + 'static {
    /// The scene's baked-image id ([`Op::Stamp`]).
    type Image: Copy + Eq + Hash + Debug + Send + 'static;

    /// The debug selector of the scene, where it draws.
    const SELECTOR: &'static str;

    /// The scene under an alert, for the reach of its title.
    const ALERT_SCENE: AlertScene;

    /// The display list at `ms` of scene time for a `width x height`
    /// logical-pixel frame shown at `scale_factor`.
    fn frame(&self, ms: f64, width: f32, height: f32, scale_factor: f32) -> Frame<Self::Image>;

    /// The stream `image` belongs to, if it changes as the scene runs
    /// (baked off the UI thread, the newest ready one drawn meanwhile);
    /// `None` for an image that holds still (baked once, cached).
    fn stream(image: &Self::Image) -> Option<u8>;

    /// The pixels of `image` (straight RGBA).
    fn bake(image: &Self::Image) -> Bitmap;
}

/// The debug selector of the alert overlay, where it draws.
pub const ALERT_SELECTOR: &str = "ciel-alert-overlay";

/// Baked images kept at most (beside the streams). One size of a scene
/// stamps about 50 over a minute; a resize brings others, and the least
/// recently drawn go.
const IMAGE_CACHE_MAX: usize = 64;

/// How far, in pixels, a turned ring may stray from its tessellated shape
/// turned: past it, the ring is tessellated again.
const TURN_TOLERANCE: f32 = 0.01;

/// Frames a polygon batch or polyline keeps its shape (only turning)
/// before it draws from a baked mask: a shape that keeps changing, as while a resize is
/// dragged, stays triangles and bakes nothing.
const MASK_AFTER: u32 = 30;

/// A solid triangle's coverage coordinates in a GPUI path.
const SOLID: (Point<f32>, Point<f32>, Point<f32>) = (point(0., 1.), point(0., 1.), point(0., 1.));

/// A baked image and the frame that last drew it.
struct Cached {
    image: Arc<RenderImage>,
    used: u64,
}

/// One stream of images: the newest baked (drawn until a newer one is
/// ready) and the one being baked off the UI thread.
struct Stream<I> {
    ready: Option<(I, Arc<RenderImage>)>,
    baking: Option<(I, Task<()>)>,
}

impl<I> Default for Stream<I> {
    fn default() -> Self {
        Self {
            ready: None,
            baking: None,
        }
    }
}

/// A polygon batch or polyline as last seen: how it is inked, its shape
/// then, and the triangles that fill a batch once (none for a line).
struct Kept {
    ink: MaskInk,
    reference: Vec<Vec<At>>,
    triangles: Vec<[At; 3]>,
    /// Frames in a row it has been the reference turned.
    held: u32,
    /// The reference baked as a mask, and where for: the frame origin's
    /// rest past whole device pixels ([`device_snap`]) and the scale.
    mask: Option<(Mask, (f32, f32, f32))>,
}

impl Kept {
    fn new(shapes: &[Vec<At>], ink: MaskInk) -> Self {
        Self::with_reference(shapes.to_vec(), ink)
    }

    /// Kept anew as [`Kept::new`] would, reusing the reference's room.
    fn renew(&mut self, shapes: &[Vec<At>], ink: MaskInk) {
        let mut reference = std::mem::take(&mut self.reference);
        shapes.clone_into(&mut reference);
        *self = Self::with_reference(reference, ink);
    }

    /// A fresh slot for `reference`: the one place every field is set, so
    /// [`Kept::new`] and [`Kept::renew`] cannot drift apart.
    fn with_reference(reference: Vec<Vec<At>>, ink: MaskInk) -> Self {
        Self {
            ink,
            triangles: if ink == MaskInk::Fill {
                tessellate(&reference)
            } else {
                Vec::new()
            },
            reference,
            held: 0,
            mask: None,
        }
    }
}

/// A [`TurningMask`] and its key in GPUI's atlas: a digest of the SVG, so
/// the same shape baked again finds the tile already rasterized.
struct Mask {
    shape: TurningMask,
    key: SharedString,
}

impl Mask {
    fn new(shape: TurningMask) -> Self {
        let mut digest = std::collections::hash_map::DefaultHasher::new();
        shape.svg.hash(&mut digest);
        let key = format!("ciel-scene-mask-{:016x}", digest.finish()).into();
        Self { shape, key }
    }
}

/// An alert over a native scene: its kind, when it started and how long
/// it lasts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SceneAlert {
    pub kind: AlertKind,
    pub started: Instant,
    pub duration: Duration,
}

/// A native scene in the Companion block.
pub struct SceneView<S: SceneModel> {
    scene: S,
    /// When the view started: its clock is the milliseconds since.
    started: Instant,
    /// The scene's time on that clock, held back by the alerts' shakes,
    /// and the alert showing.
    clock: SceneClock,
    /// The scene's time past the alerts, held while the window holds
    /// motion ([`Self::frame_ms`]).
    motion: MotionClock,
    /// The scene's time (past the alerts) the last frame drew at.
    drawn_at: Option<f64>,
    /// The alert showing ([`Self::set_alert`]).
    alert: Option<SceneAlert>,
    /// Draws again when the alert is over.
    alert_end: Option<Task<()>>,
    /// The overlay's polygon batches as last seen (as `kept`).
    overlay_kept: Rc<RefCell<Vec<Option<Kept>>>>,
    /// The block's size as last laid out, in logical pixels.
    size: Rc<Cell<Option<(f32, f32)>>>,
    /// Frames drawn, for the image cache's least recently drawn.
    drawn: u64,
    images: HashMap<S::Image, Cached>,
    /// The scene's streams of images, by [`SceneModel::stream`].
    streams: HashMap<u8, Stream<S::Image>>,
    /// The frame's polygon batches and polylines as last seen, in frame
    /// order.
    kept: Rc<RefCell<Vec<Option<Kept>>>>,
    /// Decides which refreshes of the display paint a new frame.
    pacer: RaphaelPacer,
    /// The display's next refresh will ask the pacer.
    asked: bool,
}

impl<S: SceneModel> Default for SceneView<S> {
    fn default() -> Self {
        Self::new()
    }
}

impl<S: SceneModel> SceneView<S> {
    pub fn new() -> Self {
        Self {
            scene: S::default(),
            started: Instant::now(),
            clock: SceneClock::default(),
            motion: MotionClock::default(),
            drawn_at: None,
            alert: None,
            alert_end: None,
            overlay_kept: Rc::default(),
            size: Rc::default(),
            drawn: 0,
            images: HashMap::new(),
            streams: HashMap::new(),
            kept: Rc::default(),
            pacer: RaphaelPacer::default(),
            asked: false,
        }
    }

    /// Drop every image from GPUI's atlas: the block goes, or shows
    /// another scene (and with it the view, so a refresh already asked
    /// for finds nothing to draw). The masks' tiles stay in the atlas
    /// (GPUI has no way to drop one); their keys are digests of their
    /// shape, so the scene shown again at that size reuses them.
    pub fn release(&mut self, window: &mut Window) {
        for (_, cached) in self.images.drain() {
            let _ = window.drop_image(cached.image);
        }
        for (_, stream) in self.streams.drain() {
            if let Some((_, image)) = stream.ready {
                let _ = window.drop_image(image);
            }
        }
        self.kept.borrow_mut().clear();
        self.overlay_kept.borrow_mut().clear();
    }

    /// Show `alert` over the scene from `now` on (`None`: none). The same
    /// alert again changes nothing; another replaces it, and what the last
    /// one's shake held the scene back stays.
    pub fn set_alert(&mut self, alert: Option<SceneAlert>, now: Instant, cx: &mut Context<Self>) {
        if alert == self.alert {
            return;
        }
        self.alert = alert;
        let now_ms = self.ms_at(now);
        let overlay = alert.map(|alert| {
            Overlay::new(
                alert.kind,
                self.ms_at(alert.started),
                alert.duration.as_secs_f64() * 1000.,
            )
        });
        self.clock.set_alert(overlay, now_ms);
        self.overlay_kept.borrow_mut().clear();
        // With no frames asked for (reduced motion, a window that holds
        // still), its end still draws.
        self.alert_end = alert.map(|alert| {
            let left = (alert.started + alert.duration).saturating_duration_since(now);
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(left).await;
                let _ = this.update(cx, |_, cx| cx.notify());
            })
        });
        cx.notify();
    }

    /// The alert over the scene, if one is set and not over at `ms`.
    fn overlay_at(&self, ms: f64) -> Option<Overlay> {
        self.clock.alert().filter(|overlay| !overlay.finished(ms))
    }

    /// The alert showing, for a test.
    #[cfg(test)]
    pub fn alert(&self) -> Option<SceneAlert> {
        self.alert
    }

    /// The scene's time at `ms` of the view's clock, for a test.
    #[cfg(test)]
    pub fn scene_ms(&self, ms: f64) -> f64 {
        self.motion.ms(self.clock.scene_ms(ms))
    }

    /// The scene's time for a frame drawn at `ms` of the view's clock, the
    /// window letting motion run (`moving`) or not. Held, the scene stays
    /// at the last frame drawn, so a redraw shows it again; running again,
    /// it goes on from there.
    pub fn frame_ms(&mut self, ms: f64, moving: bool) -> f64 {
        let unheld = self.clock.scene_ms(ms);
        if moving {
            self.motion.run(unheld);
        } else {
            self.motion.hold(self.drawn_at.unwrap_or(unheld));
        }
        self.drawn_at = Some(unheld);
        self.motion.ms(unheld)
    }

    /// When the view started, for a test.
    #[cfg(test)]
    pub fn started(&self) -> Instant {
        self.started
    }

    /// The images this view holds in GPUI's atlas: cached, and the newest
    /// of each stream.
    #[cfg(test)]
    pub fn images_held(&self) -> usize {
        self.images.len()
            + self
                .streams
                .values()
                .filter(|stream| stream.ready.is_some())
                .count()
    }

    /// The picture a stamp of `id` draws, if there is one yet. A missing
    /// image that holds still is baked now (a few milliseconds, once per
    /// id); one of a stream is baked off the UI thread.
    fn image(
        &mut self,
        id: S::Image,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Arc<RenderImage>> {
        if let Some(stream) = S::stream(&id) {
            return self.streamed_image(stream, id, window, cx);
        }
        let drawn = self.drawn;
        if let Some(cached) = self.images.get_mut(&id) {
            cached.used = drawn;
            return Some(cached.image.clone());
        }
        let image = Arc::new(render_image(&S::bake(&id))?);
        self.images.insert(
            id,
            Cached {
                image: image.clone(),
                used: drawn,
            },
        );
        Some(image)
    }

    /// The newest image of `stream` ready (however old), starting the bake
    /// of the one the frame wants when none of that stream is on its way.
    fn streamed_image(
        &mut self,
        stream: u8,
        wanted: S::Image,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Arc<RenderImage>> {
        let slot = self.streams.entry(stream).or_default();
        let ready = slot.ready.as_ref().map(|(id, _)| *id);
        let baking = slot.baking.as_ref().map(|(id, _)| *id);
        if let Some(id) = stream_to_bake(wanted, ready, baking) {
            let making = cx
                .background_executor()
                .spawn(async move { render_image(&S::bake(&id)) });
            let task = cx.spawn_in(window, async move |this, cx| {
                let image = making.await;
                let _ = this.update_in(cx, |view, window, cx| {
                    view.stream_baked(stream, id, image, window, cx)
                });
            });
            slot.baking = Some((id, task));
        }
        slot.ready.as_ref().map(|(_, image)| image.clone())
    }

    /// A bake of `stream` came back: it replaces the one drawn.
    fn stream_baked(
        &mut self,
        stream: u8,
        id: S::Image,
        image: Option<RenderImage>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let slot = self.streams.entry(stream).or_default();
        slot.baking = None;
        let Some(image) = image else {
            return;
        };
        if let Some((_, old)) = slot.ready.replace((id, Arc::new(image))) {
            let _ = window.drop_image(old);
        }
        // A frame already asked for shows it; else it draws now.
        if !self.asked {
            cx.notify();
        }
    }

    /// Past [`IMAGE_CACHE_MAX`], the least recently drawn images leave the
    /// atlas (never one this frame draws).
    fn evict(&mut self, window: &mut Window) {
        while self.images.len() > IMAGE_CACHE_MAX {
            let Some(oldest) = self
                .images
                .iter()
                .filter(|(_, cached)| cached.used < self.drawn)
                .min_by_key(|(_, cached)| cached.used)
                .map(|(id, _)| *id)
            else {
                return;
            };
            if let Some(cached) = self.images.remove(&oldest) {
                let _ = window.drop_image(cached.image);
            }
        }
    }

    /// Milliseconds since the view started: its clock.
    fn elapsed_ms(&self) -> f64 {
        self.ms_at(Instant::now())
    }

    /// `at` on the view's clock (negative before it started).
    fn ms_at(&self, at: Instant) -> f64 {
        match at.checked_duration_since(self.started) {
            Some(since) => since.as_secs_f64() * 1000.,
            None => -(self.started.duration_since(at).as_secs_f64() * 1000.),
        }
    }

    /// Have the display's next refresh ask whether a new frame is due
    /// ([`RaphaelPacer`]); asking again before it comes changes nothing.
    #[track_caller]
    fn ask_refresh(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.asked {
            return;
        }
        self.asked = true;
        crate::shared::diagnostics::frame_at(std::panic::Location::caller());
        let view = cx.weak_entity();
        window.on_next_frame(move |window, cx| {
            let _ = view.update(cx, |view, cx| view.refreshed(window, cx));
        });
    }

    /// The display refreshed: draw a new frame when one is due, else wait
    /// for the next refresh.
    fn refreshed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.asked = false;
        if self
            .pacer
            .paint_at(self.elapsed_ms(), super::companion_fps(cx).fps())
        {
            cx.notify();
        } else {
            self.ask_refresh(window, cx);
        }
    }
}

impl<S: SceneModel> Render for SceneView<S> {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let elapsed_ms = self.elapsed_ms();
        let lets_move = crate::shared::backdrop::window_lets_move(window, cx);
        let scene_ms = self.frame_ms(elapsed_ms, lets_move);
        // Until the block is laid out once, an empty frame (0 x 0).
        let (width, height) = self.size.get().unwrap_or((0., 0.));
        let mut frame = self
            .scene
            .frame(scene_ms, width, height, window.scale_factor());
        let overlay = self.overlay_at(elapsed_ms);
        if let Some(shake) = overlay.and_then(|overlay| overlay.shake(elapsed_ms)) {
            shake.apply(&mut frame);
        }
        let frame = Rc::new(frame);
        let overlay_frame = overlay
            .map(|overlay| overlay.frame::<S::Image>(elapsed_ms, width, height, S::ALERT_SCENE));
        self.drawn += 1;

        let measured = self.size.clone();
        let mut scene = div()
            .debug_selector(|| S::SELECTOR.into())
            .size_full()
            .relative()
            .child(
                canvas(
                    move |bounds, window, _| {
                        let now = (f32::from(bounds.size.width), f32::from(bounds.size.height));
                        // A new size draws again (also with reduced motion).
                        if measured.replace(Some(now)) != Some(now) {
                            window.on_next_frame(|window, _| window.refresh());
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0(),
            );
        // The polygon batches and polylines before each run, so each run
        // knows what it kept.
        let mut kept_before = 0;
        for run in paint_runs(&frame.ops) {
            let element = match run {
                PaintRun::Shapes(range) => {
                    let first_kept = kept_before;
                    kept_before += frame.ops[range.clone()]
                        .iter()
                        .filter(|op| matches!(op, Op::Polygons { .. } | Op::Polyline { .. }))
                        .count();
                    shapes_element(frame.clone(), range, first_kept, self.kept.clone())
                }
                PaintRun::Stamp(at) => {
                    let Op::Stamp {
                        image,
                        centre,
                        half_size,
                        alpha,
                    } = frame.ops[at]
                    else {
                        continue;
                    };
                    let Some(picture) = self.image(image, window, cx) else {
                        continue;
                    };
                    stamp_element(picture, centre, half_size, alpha)
                }
            };
            scene = scene.child(element);
        }
        if let Some(overlay) = overlay_frame {
            let ops = 0..overlay.ops.len();
            scene = scene.child(
                div()
                    .debug_selector(|| ALERT_SELECTOR.into())
                    .absolute()
                    .inset_0()
                    .child(shapes_element(
                        Rc::new(overlay),
                        ops,
                        0,
                        self.overlay_kept.clone(),
                    )),
            );
        }
        self.evict(window);
        // An alert that shakes or reveals runs to its end in any case.
        let alert_moves = overlay.is_some_and(|overlay| {
            matches!(overlay.state(elapsed_ms), State::Shaking | State::Revealing)
        });
        if alert_moves || (!cx.reduce_motion() && lets_move) {
            self.ask_refresh(window, cx);
        }
        scene
    }
}

/// The ops in `range` (shapes only), painted in order.
fn shapes_element<I: 'static>(
    frame: Rc<Frame<I>>,
    range: Range<usize>,
    first_kept: usize,
    kept: Rc<RefCell<Vec<Option<Kept>>>>,
) -> AnyElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, cx| {
            paint_shapes(&frame, range.clone(), first_kept, bounds, &kept, window, cx)
        },
    )
    .absolute()
    .inset_0()
    .into_any_element()
}

/// A baked image centred at `centre`, `2 * half_size` across, at `alpha`.
fn stamp_element(picture: Arc<RenderImage>, centre: At, half_size: f32, alpha: f32) -> AnyElement {
    div()
        .absolute()
        .inset_0()
        .opacity(alpha.clamp(0., 1.))
        .child(
            canvas(
                |_, _, _| {},
                move |bounds, _, window, _| {
                    let at = Bounds::new(
                        point(
                            bounds.origin.x + px(centre.x - half_size),
                            bounds.origin.y + px(centre.y - half_size),
                        ),
                        size(px(2. * half_size), px(2. * half_size)),
                    );
                    let _ = window.paint_image(bounds, at, Corners::default(), picture, 0, false);
                },
            )
            .absolute()
            .inset_0(),
        )
        .into_any_element()
}

/// `color` at `alpha`.
fn color(color: Rgb, alpha: f32) -> Hsla {
    Rgba {
        r: f32::from(color.r) / 255.,
        g: f32::from(color.g) / 255.,
        b: f32::from(color.b) / 255.,
        a: alpha.clamp(0., 1.),
    }
    .into()
}

/// `paint` (as [`color`] makes it) at `alpha` instead: the very colour
/// [`color`] gives at `alpha`, without working out its hue again.
fn with_alpha(paint: Hsla, alpha: f32) -> Hsla {
    Hsla {
        a: alpha.clamp(0., 1.),
        ..paint
    }
}

/// Paint the shapes of `frame.ops[range]` in `bounds`. Each op paints in a
/// layer of its own: one draw order for its many primitives (instead of
/// each one placed in GPUI's bounds tree) while the ops keep theirs (GPUI
/// draws a layer's quads before its paths).
fn paint_shapes<I>(
    frame: &Frame<I>,
    range: Range<usize>,
    first_kept: usize,
    bounds: Bounds<Pixels>,
    kept: &RefCell<Vec<Option<Kept>>>,
    window: &mut Window,
    cx: &App,
) {
    let (ox, oy) = (f32::from(bounds.origin.x), f32::from(bounds.origin.y));
    let at = |p: At| point(px(ox + p.x), px(oy + p.y));
    let centre = At {
        x: frame.width / 2.,
        y: frame.height / 2.,
    };
    let mut kept_index = first_kept;
    // Reused by every batch of segments of the run.
    let mut groups = AlphaStepGroups::default();
    for op in &frame.ops[range] {
        window.paint_layer(bounds, |window| match op {
            Op::Circles {
                color: rgb,
                circles,
            } => {
                let opaque = color(*rgb, 1.);
                for circle in circles {
                    let r = circle.radius;
                    let square = Bounds::new(
                        at(At {
                            x: circle.centre.x - r,
                            y: circle.centre.y - r,
                        }),
                        size(px(2. * r), px(2. * r)),
                    );
                    let paint = with_alpha(opaque, circle.alpha);
                    window.paint_quad(fill(square, paint).corner_radii(px(r)));
                }
            }
            Op::Polygons {
                color: rgb,
                alpha,
                polygons,
            } => {
                let mut kept = kept.borrow_mut();
                let (shape, turn) = keep(&mut kept, kept_index, polygons, MaskInk::Fill, centre);
                kept_index += 1;
                let paint = color(*rgb, *alpha);
                if let Some(turn) = turn
                    && shape.held >= MASK_AFTER
                    && paint_mask(shape, turn, centre, (ox, oy), paint, window, cx)
                {
                    return;
                }
                let turned_now;
                let triangles = match turn {
                    Some(turn) => {
                        turned_now = turned(&shape.triangles, turn, centre);
                        &turned_now
                    }
                    None => &shape.triangles,
                };
                if let Some(path) = triangle_path(triangles, at) {
                    window.paint_path(path, paint);
                }
            }
            Op::Polyline {
                color: rgb,
                alpha,
                width,
                closed,
                points,
            } => {
                let paint = color(*rgb, *alpha);
                let ink = MaskInk::Stroke {
                    width: *width,
                    closed: *closed,
                };
                let mut kept = kept.borrow_mut();
                let line = std::slice::from_ref(points);
                let (shape, turn) = keep(&mut kept, kept_index, line, ink, centre);
                kept_index += 1;
                if let Some(turn) = turn
                    && shape.held >= MASK_AFTER
                    && paint_mask(shape, turn, centre, (ox, oy), paint, window, cx)
                {
                    return;
                }
                let [first, rest @ ..] = points.as_slice() else {
                    return;
                };
                let mut builder = PathBuilder::stroke(px(*width));
                builder.move_to(at(*first));
                for p in rest {
                    builder.line_to(at(*p));
                }
                if *closed {
                    builder.close();
                }
                let Ok(mut path) = builder.build() else {
                    return;
                };
                if !*closed && let (Some(second), Some(last)) = (rest.first(), rest.last()) {
                    let before_last = points[points.len() - 2];
                    add_cap(&mut path, *first, *second, *width, at);
                    add_cap(&mut path, *last, before_last, *width, at);
                }
                if !path.vertices.is_empty() {
                    window.paint_path(path, paint);
                }
            }
            Op::Segments {
                color: rgb,
                width,
                segments,
            } => {
                groups.group(segments.iter().map(|segment| segment.alpha));
                let opaque = color(*rgb, 1.);
                for (step, lines) in groups.steps() {
                    let Some(&first) = lines.first() else {
                        continue;
                    };
                    let mut path = Path::new(at(segments[first].from));
                    for line in lines.iter().map(|&i| &segments[i]) {
                        for [a, b, c] in segment_quad(line.from, line.to, *width)
                            .into_iter()
                            .flatten()
                        {
                            path.push_triangle((at(a), at(b), at(c)), SOLID);
                        }
                    }
                    for line in lines.iter().map(|&i| &segments[i]) {
                        if line.round_from {
                            add_cap(&mut path, line.from, line.to, *width, at);
                        }
                        if line.round_to {
                            add_cap(&mut path, line.to, line.from, *width, at);
                        }
                    }
                    if !path.vertices.is_empty() {
                        window.paint_path(path, with_alpha(opaque, f32::from(step) / 255.));
                    }
                }
            }
            // Painted in elements of their own (`PaintRun::Stamp`).
            Op::Stamp { .. } => {}
        });
    }
}

/// A round cap at `end` of a line of `width` coming from `from`.
fn add_cap(
    path: &mut Path<Pixels>,
    end: At,
    from: At,
    width: f32,
    at: impl Fn(At) -> Point<Pixels>,
) {
    let outward = At {
        x: end.x - from.x,
        y: end.y - from.y,
    };
    for [a, b, c] in round_cap(end, outward, width / 2.) {
        path.push_triangle((at(a), at(b), at(c)), SOLID);
    }
}

/// Shape `index` of the frame's polygon batches and polylines, inked by
/// `ink`: kept, with the turn that carries its reference onto `shapes`
/// about `centre` as `(sin, cos)`, when `shapes` is that shape turned; else
/// kept anew (a batch tessellated), with no turn.
fn keep<'a>(
    kept: &'a mut Vec<Option<Kept>>,
    index: usize,
    shapes: &[Vec<At>],
    ink: MaskInk,
    centre: At,
) -> (&'a mut Kept, Option<(f32, f32)>) {
    if kept.len() <= index {
        kept.resize_with(index + 1, || None);
    }
    let slot = &mut kept[index];
    let turn = slot
        .as_ref()
        .filter(|shape| shape.ink == ink)
        .and_then(|shape| rigid_turn(&shape.reference, shapes, centre, TURN_TOLERANCE));
    if turn.is_none() {
        match slot {
            Some(shape) => shape.renew(shapes, ink),
            None => *slot = Some(Kept::new(shapes, ink)),
        }
    }
    let shape = slot.get_or_insert_with(|| Kept::new(shapes, ink));
    if turn.is_some() {
        shape.held = shape.held.saturating_add(1);
    }
    (shape, turn)
}

/// `triangles` turned by `(sin, cos)` about `centre`.
fn turned(triangles: &[[At; 3]], (sin, cos): (f32, f32), centre: At) -> Vec<[At; 3]> {
    let turn = |q: At| {
        let (dx, dy) = (q.x - centre.x, q.y - centre.y);
        At {
            x: centre.x + dx * cos - dy * sin,
            y: centre.y + dx * sin + dy * cos,
        }
    };
    triangles
        .iter()
        .map(|triangle| triangle.map(turn))
        .collect()
}

/// Paint `shape`'s reference turned by `(sin, cos)` about `centre` from
/// its baked mask, baking it first for a frame at `origin` (window pixels)
/// whose rest past whole device pixels or scale changed. The mask is a
/// monochrome sprite in `paint`. False when there is no mask to draw: the
/// caller draws the shape's path instead.
fn paint_mask(
    shape: &mut Kept,
    (sin, cos): (f32, f32),
    centre: At,
    origin: (f32, f32),
    paint: Hsla,
    window: &mut Window,
    cx: &App,
) -> bool {
    let scale = window.scale_factor();
    let (x0, rest_x) = device_snap(origin.0, scale);
    let (y0, rest_y) = device_snap(origin.1, scale);
    let placed = (rest_x, rest_y, scale);
    if shape.mask.as_ref().is_none_or(|(_, at)| *at != placed) {
        shape.mask = turning_mask(&shape.reference, shape.ink, centre, (rest_x, rest_y), scale)
            .map(|baked| (Mask::new(baked), placed));
    }
    let Some((mask, _)) = &shape.mask else {
        return false;
    };
    let shape = &mask.shape;
    let bounds = Bounds::new(
        point(px((x0 + shape.left) / scale), px((y0 + shape.top) / scale)),
        size(px(shape.side / scale), px(shape.side / scale)),
    );
    // About the centre as the mask has it, in device pixels.
    let (pivot_x, pivot_y) = (
        x0 + rest_x + centre.x * scale,
        y0 + rest_y + centre.y * scale,
    );
    let turn = TransformationMatrix::unit()
        .translate(point(ScaledPixels(pivot_x), ScaledPixels(pivot_y)))
        .rotate(Radians(sin.atan2(cos)))
        .translate(point(ScaledPixels(-pivot_x), ScaledPixels(-pivot_y)));
    window
        .paint_svg(
            bounds,
            mask.key.clone(),
            Some(shape.svg.as_bytes()),
            turn,
            paint,
            cx,
        )
        .is_ok()
}

/// The triangles that fill `polygons` once where they overlap (nonzero, as
/// the JS fills one path), in frame pixels. A batch of one convex triangle
/// or quad ([`small_convex`]) is a fan from its first point: the same area
/// as the tessellator fills, with its own points, at a fraction of the
/// cost. Any other batch is [`tessellated`].
fn tessellate(polygons: &[Vec<At>]) -> Vec<[At; 3]> {
    if let [polygon] = polygons
        && small_convex(polygon)
    {
        return (1..polygon.len() - 1)
            .map(|i| [polygon[0], polygon[i], polygon[i + 1]])
            .collect();
    }
    tessellated(polygons)
}

/// Whether `polygon` is a triangle or quad that is convex and not
/// degenerate: every point finite and the turns at its corners (the cross
/// products of consecutive edges) all strictly of one sign. A fan of it
/// then covers it exactly once.
fn small_convex(polygon: &[At]) -> bool {
    let n = polygon.len();
    if !(3..=4).contains(&n) || !polygon.iter().all(|p| p.x.is_finite() && p.y.is_finite()) {
        return false;
    }
    let turn = |i: usize| {
        let (a, b, c) = (polygon[i], polygon[(i + 1) % n], polygon[(i + 2) % n]);
        (b.x - a.x) * (c.y - b.y) - (b.y - a.y) * (c.x - b.x)
    };
    (0..n).all(|i| turn(i) > 0.) || (0..n).all(|i| turn(i) < 0.)
}

/// The triangles GPUI's tessellator fills `polygons` with, once where they
/// overlap (nonzero). Should it fail, each convex polygon as a fan
/// (overlaps then fill twice).
fn tessellated(polygons: &[Vec<At>]) -> Vec<[At; 3]> {
    let to = |p: &At| point(px(p.x), px(p.y));
    let back = |p: Point<Pixels>| At {
        x: f32::from(p.x),
        y: f32::from(p.y),
    };
    let mut builder = PathBuilder::fill().with_style(PathStyle::Fill(
        FillOptions::default().with_fill_rule(FillRule::NonZero),
    ));
    for polygon in polygons {
        let [first, rest @ ..] = polygon.as_slice() else {
            continue;
        };
        if rest.len() < 2 {
            continue;
        }
        builder.move_to(to(first));
        for p in rest {
            builder.line_to(to(p));
        }
        builder.close();
    }
    match builder.build() {
        Ok(path) => path
            .vertices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|[a, b, c]| {
                [
                    back(a.xy_position),
                    back(b.xy_position),
                    back(c.xy_position),
                ]
            })
            .collect(),
        Err(_) => polygons
            .iter()
            .filter(|polygon| polygon.len() >= 3)
            .flat_map(|polygon| {
                (1..polygon.len() - 1).map(|i| [polygon[0], polygon[i], polygon[i + 1]])
            })
            .collect(),
    }
}

/// One GPUI path of solid `triangles`, placed by `at`.
fn triangle_path(triangles: &[[At; 3]], at: impl Fn(At) -> Point<Pixels>) -> Option<Path<Pixels>> {
    let first = triangles.first()?;
    let mut path = Path::new(at(first[0]));
    for [a, b, c] in triangles {
        path.push_triangle((at(*a), at(*b), at(*c)), SOLID);
    }
    Some(path)
}

/// `bitmap` (straight RGBA) as a picture GPUI draws: straight alpha in
/// GPUI's BGRA order, as the theme glows and the web scene's still are.
fn render_image(bitmap: &Bitmap) -> Option<RenderImage> {
    let mut bgra = bitmap.rgba.clone();
    for pixel in bgra.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    let buffer = image::RgbaImage::from_raw(bitmap.width, bitmap.height, bgra)?;
    Some(RenderImage::new(vec![image::Frame::new(buffer)]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_renewed_slot_is_the_slot_new_makes() {
        let square = |x: f32| {
            vec![
                At { x, y: 0. },
                At { x: x + 4., y: 0. },
                At { x: x + 4., y: 4. },
                At { x, y: 4. },
            ]
        };
        let stroke = MaskInk::Stroke {
            width: 2.,
            closed: true,
        };
        let state = |kept: &Kept| {
            (
                kept.ink,
                kept.reference.clone(),
                kept.triangles.clone(),
                kept.held,
                kept.mask.is_some(),
            )
        };
        for (old_ink, new_ink) in [
            (MaskInk::Fill, MaskInk::Fill),
            (MaskInk::Fill, stroke),
            (stroke, MaskInk::Fill),
        ] {
            // A slot held for a while, with a mask baked and more shapes
            // than the new reference.
            let mut kept = Kept::new(&[square(0.), square(10.), square(20.)], old_ink);
            kept.held = 7;
            kept.mask = Some((
                Mask::new(TurningMask {
                    left: 1.,
                    top: 2.,
                    side: 3.,
                    svg: "<svg/>".into(),
                }),
                (0.25, 0.5, 2.),
            ));
            let shapes = [square(5.)];
            kept.renew(&shapes, new_ink);
            assert_eq!(
                state(&kept),
                state(&Kept::new(&shapes, new_ink)),
                "{old_ink:?} -> {new_ink:?}"
            );
            assert!(kept.mask.is_none() && kept.held == 0);
            assert_eq!(kept.triangles.is_empty(), new_ink != MaskInk::Fill);
        }
    }

    #[test]
    fn a_colour_at_another_alpha_is_the_colour_made_at_that_alpha() {
        let bits = |paint: Hsla| [paint.h, paint.s, paint.l, paint.a].map(f32::to_bits);
        let colours = [
            Rgb { r: 0, g: 0, b: 0 },
            Rgb {
                r: 255,
                g: 255,
                b: 255,
            },
            Rgb {
                r: 120,
                g: 200,
                b: 255,
            },
            Rgb {
                r: 255,
                g: 64,
                b: 32,
            },
            Rgb {
                r: 17,
                g: 17,
                b: 90,
            },
        ];
        let alphas = [
            0.,
            -0.,
            1.,
            0.5,
            1. / 255.,
            0.999,
            -0.25,
            1.5,
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::NAN,
        ];
        for rgb in colours {
            let opaque = color(rgb, 1.);
            for alpha in alphas {
                assert_eq!(
                    bits(with_alpha(opaque, alpha)),
                    bits(color(rgb, alpha)),
                    "{rgb:?} at {alpha}"
                );
            }
        }
    }

    #[gpui::test]
    fn the_scene_clock_stands_still_while_a_failure_shakes(cx: &mut gpui_kit::TestAppContext) {
        use gpui_kit::AppContext as _;
        let view = cx.new(|_| SceneView::<super::super::raphael::Raphael>::new());
        view.update(cx, |view, cx| {
            let t0 = view.started();
            assert_eq!(view.scene_ms(500.), 500., "no alert: the view's clock");
            let failed = SceneAlert {
                kind: AlertKind::Failed,
                started: t0 + Duration::from_secs(1),
                duration: Duration::from_secs(5),
            };
            view.set_alert(Some(failed), failed.started, cx);
            assert_eq!(view.alert(), Some(failed));
            // Shaking: frozen at the alert's start.
            assert_eq!(view.scene_ms(1000.), 1000.);
            assert_eq!(view.scene_ms(1100.), 1000.);
            assert_eq!(view.scene_ms(1230.), 1000.);
            // Then on from where it stopped, 230 ms behind.
            assert_eq!(view.scene_ms(1240.), 1010.);
            // The same alert again: nothing changes.
            view.set_alert(Some(failed), t0 + Duration::from_secs(2), cx);
            assert_eq!(view.scene_ms(2000.), 1770.);
            // The alert goes: the scene stays 230 ms behind, no jump.
            view.set_alert(None, t0 + Duration::from_secs(3), cx);
            assert_eq!(view.alert(), None);
            assert_eq!(view.scene_ms(3000.), 2770.);
            assert_eq!(view.scene_ms(4000.), 3770.);
        });
    }

    #[gpui::test]
    fn a_window_that_holds_motion_holds_the_scene_at_its_last_frame(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        use gpui_kit::AppContext as _;
        let view = cx.new(|_| SceneView::<super::super::raphael::Raphael>::new());
        view.update(cx, |view, _| {
            assert_eq!(view.frame_ms(1000., true), 1000.);
            // The window goes behind: redraws show the last frame drawn,
            // however late they come.
            assert_eq!(view.frame_ms(1016., false), 1000.);
            assert_eq!(view.frame_ms(3500., false), 1000.);
            assert_eq!(view.scene_ms(9000.), 1000.);
            // In front again: on from that frame, no jump.
            assert_eq!(view.frame_ms(10_000., true), 1000.);
            assert_eq!(view.frame_ms(10_016., true), 1016.);
        });
    }

    #[test]
    fn a_baked_image_keeps_straight_alpha_in_gpuis_pixel_order() {
        let bitmap = Bitmap {
            width: 2,
            height: 1,
            rgba: vec![10, 20, 30, 255, 200, 100, 50, 0],
        };
        let image = render_image(&bitmap).expect("a whole bitmap");
        let size = image.size(0);
        assert_eq!((size.width.0, size.height.0), (2, 1));
        assert_eq!(
            image.as_bytes(0).unwrap(),
            &[30, 20, 10, 255, 50, 100, 200, 0]
        );
        let short = Bitmap {
            width: 2,
            height: 2,
            rgba: vec![0; 4],
        };
        assert!(render_image(&short).is_none());
    }

    #[test]
    fn overlapping_polygons_fill_once() {
        let square = |x: f32| {
            vec![
                At { x, y: 0. },
                At { x: x + 10., y: 0. },
                At { x: x + 10., y: 10. },
                At { x, y: 10. },
            ]
        };
        let area = |triangles: &[[At; 3]]| -> f32 {
            triangles
                .iter()
                .map(|[a, b, c]| {
                    0.5 * ((b.x - a.x) * (c.y - a.y) - (c.x - a.x) * (b.y - a.y)).abs()
                })
                .sum()
        };
        // Two 10 x 10 squares overlapping by half: 150, not 200.
        let triangles = tessellate(&[square(0.), square(5.)]);
        assert!(
            (area(&triangles) - 150.).abs() < 0.01,
            "{}",
            area(&triangles)
        );
    }

    fn p(x: f32, y: f32) -> At {
        At { x, y }
    }

    /// The area `triangles` cover, counting overlaps twice.
    fn area(triangles: &[[At; 3]]) -> f32 {
        triangles
            .iter()
            .map(|[a, b, c]| 0.5 * ((b.x - a.x) * (c.y - a.y) - (c.x - a.x) * (b.y - a.y)).abs())
            .sum()
    }

    #[test]
    fn a_single_convex_triangle_or_quad_fills_as_a_fan_of_its_own_points() {
        let triangle = vec![p(1., 2.), p(9., 3.), p(4., 8.)];
        let quad = vec![p(0., 0.), p(10., 1.), p(12., 9.), p(-1., 7.)];
        for (polygon, polygon_area) in [(triangle, 22.5), (quad, 85.5)] {
            for polygon in [polygon.clone(), polygon.into_iter().rev().collect()] {
                let batch = vec![polygon.clone()];
                let fan = tessellate(&batch);
                assert_eq!(fan.len(), polygon.len() - 2, "{polygon:?}");
                assert!(
                    fan.iter().flatten().all(|q| polygon.contains(q)),
                    "its own points: {fan:?}"
                );
                // Not overlapping and not short of the polygon: its area,
                // as the tessellator fills it.
                assert!((area(&fan) - polygon_area).abs() < 1e-3, "{}", area(&fan));
                let filled = tessellated(&batch);
                assert!(
                    (area(&filled) - polygon_area).abs() < 1e-3,
                    "{}",
                    area(&filled)
                );
            }
        }
    }

    #[test]
    fn other_batches_keep_the_tessellator() {
        let concave = vec![p(0., 0.), p(10., 0.), p(3., 3.), p(0., 10.)];
        let bow_tie = vec![p(0., 0.), p(10., 10.), p(10., 0.), p(0., 10.)];
        let collinear = vec![p(0., 0.), p(5., 0.), p(10., 0.), p(10., 10.)];
        let pentagon = vec![p(5., 0.), p(10., 4.), p(8., 10.), p(2., 10.), p(0., 4.)];
        let two = vec![
            vec![p(0., 0.), p(4., 0.), p(0., 4.)],
            vec![p(10., 10.), p(14., 10.), p(10., 14.)],
        ];
        for batch in [
            vec![concave],
            vec![bow_tie],
            vec![collinear],
            vec![pentagon],
            two,
        ] {
            assert_eq!(tessellate(&batch), tessellated(&batch), "{batch:?}");
        }
        assert!(!small_convex(&[p(0., 0.), p(f32::NAN, 0.), p(0., 4.)]));
        assert!(!small_convex(&[p(0., 0.), p(f32::INFINITY, 0.), p(0., 4.)]));
    }

    #[test]
    fn a_turned_batch_reuses_its_tessellation() {
        let centre = At { x: 50., y: 50. };
        let batch = vec![vec![
            At { x: 60., y: 50. },
            At { x: 70., y: 50. },
            At { x: 70., y: 60. },
        ]];
        let mut kept = Vec::new();
        let (shape, turn) = keep(&mut kept, 1, &batch, MaskInk::Fill, centre);
        assert!(turn.is_none());
        assert_eq!(shape.held, 0);
        let first = shape.triangles.clone();
        assert_eq!(first.len(), 1);
        assert_eq!(kept.len(), 2);
        // A quarter turn: the kept triangles, turned.
        let quarter = |p: &At| At {
            x: centre.x - (p.y - centre.y),
            y: centre.y + (p.x - centre.x),
        };
        let turned_batch: Vec<Vec<At>> = vec![batch[0].iter().map(quarter).collect()];
        let (shape, turn) = keep(&mut kept, 1, &turned_batch, MaskInk::Fill, centre);
        let turn = turn.expect("the same shape turned");
        assert_eq!(
            shape.reference, batch,
            "the reference stays the first shape"
        );
        assert_eq!(shape.held, 1);
        let again = turned(&shape.triangles, turn, centre);
        for (p, q) in again[0].iter().zip(&first[0]) {
            let expected = quarter(q);
            assert!((p.x - expected.x).abs() < 1e-3 && (p.y - expected.y).abs() < 1e-3);
        }
        // Another shape: tessellated anew, and held from scratch.
        let other = vec![vec![
            At { x: 0., y: 0. },
            At { x: 5., y: 0. },
            At { x: 0., y: 5. },
        ]];
        let (shape, turn) = keep(&mut kept, 1, &other, MaskInk::Fill, centre);
        assert!(turn.is_none());
        assert_eq!(shape.reference, other);
        assert_eq!(shape.held, 0);
        // The same points as a line: another shape, with no fill.
        let line = MaskInk::Stroke {
            width: 1.,
            closed: true,
        };
        let (shape, turn) = keep(&mut kept, 1, &other, line, centre);
        assert!(turn.is_none());
        assert!(shape.triangles.is_empty());
    }
}
