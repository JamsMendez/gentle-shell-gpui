//! The overlay: themes, timeline (shake, reveal, counter) and layout
//! (frame, wash, rails, mirrored title bands, modules) as a display list.
//!
//! Port of the keyed mini path of `shared/js/alert-overlay.js`
//! (`drawFailureLayer` -> `drawFailureOverlayCached` with
//! `lumaKeyedAlertLetters()`), one tile, the scene's title reach
//! (`sceneAlertTitleLimits`) always defined.
//!
//! Timeline ([`Overlay::state`]): hidden before `start_ms`; shaking for the
//! theme's `shakeMs` (failed only: nothing drawn, the scene clock frozen and
//! the whole scene shaken, [`Overlay::shake`]); revealing for
//! [`FAILURE_REVEAL_MS`]; then shown until `duration_ms` after the start.
//! There is no fade-out.
//!
//! Native fallbacks (the feature's design table):
//! - the reveal's pixelation (48 -> 1 device px) is dropped: only its
//!   growing clip rect and its `0.3 -> 1` alpha remain, the alpha
//!   multiplied into every op (the JS composites the overlay as one layer);
//! - the failed backdrop pixelation is omitted (L49);
//! - the rails' `difference` becomes plain alpha-over;
//! - the letters' `shadowBlur` becomes [`SHADOW_COPIES`] offset, fainter
//!   copies;
//! - text and the title's clip bands are geometry: every piece is convex
//!   and clipped against rectangles here, so each [`Op::Polygons`] batch
//!   holds convex, consistently wound, non-mirrored polygons;
//! - the shake's rotation is dropped (GPUI cannot rotate the scene).
//!
//! The overlay is drawn after the mini edge fade (`main.js`), so no op is
//! faded: the ops are built here directly in final pixels (zoom 1).
//!
//! Native: the overlay is laid out in the block's [`alert_band`], a tile
//! bounded to the scene (a little wider) and centred across the block,
//! not in the whole block, so a wide block (the task panel's) keeps a
//! margin on both sides of the band.
//!
//! Paint order ([`Layout::paint_under_see_through`], then the see-through
//! raster at [`SEE_THROUGH_ALPHA`] masked by [`Layout::letter_mask`], then
//! [`Layout::paint_over_see_through`]): wash, rails, letter shadow, letters
//! | see-through | outline, module boxes, module strokes, module text.

use super::AlertKind;
use super::glyphs::{self, GlyphRun};
use crate::scenes::idle::rings::{HIEROGLYPH_BAND_OUTER_RADIUS_FRACTION, mini_scene_basis};
use crate::scenes::kit::frame::{Frame, Op, Point, Rgb, ScenePoint};
use crate::scenes::processing::centre::{
    OCTAGON_CHROMA_STROKE_PX, OCTAGON_PULSE_WOBBLE, octagon_mini_stroke_k,
};
use crate::scenes::processing::{
    MINI_CENTRE_Y_FACTOR, MINI_SCENE_ZOOM as PROCESSING_VIEW_ZOOM, OCTAGON_RADIUS_FACTOR,
};
use crate::scenes::raphael::MINI_SCENE_ZOOM as RAPHAEL_MINI_SCENE_ZOOM;
use crate::scenes::raphael::glyph_rings::{
    GLYPH_RING_DELIMITER_WIDTH, GLYPH_RING_GOLD_OUTER_FACTOR,
};
use crate::scenes::raphael::hexadecagon::core_radius;

pub const FAILURE_SHAKE_MS: f64 = 230.0;
pub const FAILURE_REVEAL_MS: f64 = 700.0;
/// Module counter ticks 0..99, then wraps.
pub const FAILURE_COUNTER_STEP_MS: f64 = 100.0;
/// First part of the reveal: the horizontal line spreads across the width.
pub const FAILURE_REVEAL_LINE_SHARE: f64 = 0.25;

/// "FAILED".
pub const FAILURE_OVERLAY_BITS: &str = "0100010101010010010100100100111101010010";
/// "WARNING".
pub const WARNING_OVERLAY_BITS: &str = "01010111010000010101001001001110010010010100111001000111";

/// One entry of `FAILURE_OVERLAY_THEMES` (`alert-overlay.js:65-93`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme {
    pub title: &'static str,
    pub bits: &'static str,
    /// `wash` colour and alpha.
    pub wash: (Rgb, f64),
    /// The unkeyed letters (full wallpaper only; kept for reference).
    pub letters: Rgb,
    /// `keyedLetters`: the mini's letters (A4).
    pub keyed_letters: Rgb,
    /// `intersections`: the see-through colour (T24).
    pub intersections: Rgb,
    pub shake_ms: f64,
    /// Omitted natively (L49); kept for reference.
    pub pixelate_backdrop: bool,
}

/// `FAILURE_OVERLAY_THEMES`: `[failed, warning]`.
pub const FAILURE_OVERLAY_THEMES: [Theme; 2] = [
    Theme {
        title: "FAILED",
        bits: FAILURE_OVERLAY_BITS,
        wash: (Rgb::new(196, 12, 30), 0.52),
        letters: Rgb::new(112, 0, 16),
        keyed_letters: Rgb::new(255, 0, 36),
        intersections: Rgb::new(0, 160, 196),
        shake_ms: FAILURE_SHAKE_MS,
        pixelate_backdrop: true,
    },
    Theme {
        title: "WARNING",
        bits: WARNING_OVERLAY_BITS,
        wash: (Rgb::new(255, 200, 20), 0.58),
        letters: Rgb::new(150, 96, 0),
        keyed_letters: Rgb::new(255, 163, 0),
        intersections: Rgb::new(88, 40, 196),
        shake_ms: 0.0,
        pixelate_backdrop: false,
    },
];

/// The theme of `kind`.
pub fn theme(kind: AlertKind) -> &'static Theme {
    match kind {
        AlertKind::Failed => &FAILURE_OVERLAY_THEMES[0],
        AlertKind::Warning => &FAILURE_OVERLAY_THEMES[1],
    }
}

/// `frame = { x: W * 0.038, y: H * 0.064 }`.
pub const FRAME_X_FACTOR: f64 = 0.038;
pub const FRAME_Y_FACTOR: f64 = 0.064;
/// The title spans 97 % of the frame width.
pub const TITLE_WIDTH_FACTOR: f64 = 0.97;
/// Each title band is at least 23 % of H tall.
pub const TITLE_BAND_FACTOR: f64 = 0.23;
/// `fontSize * 0.72`: the ascent when the font reports none.
pub const TITLE_ASCENT_FALLBACK_EM: f64 = 0.72;
/// `rgba(255,255,255,0.9)`: rails and outline.
pub const RAIL_COLOR: (Rgb, f64) = (Rgb::new(255, 255, 255), 0.9);
/// The shadowed letters layer's `globalAlpha`.
pub const LETTERS_ALPHA: f64 = 0.86;
/// `shadowColor = "rgba(0,0,0,0.8)"`.
pub const SHADOW_COLOR: (Rgb, f64) = (Rgb::new(0, 0, 0), 0.8);
/// `shadowBlur = minD * 0.03`.
pub const SHADOW_BLUR_FACTOR: f64 = 0.03;
/// `shadowOffsetY = minD * 0.008`.
pub const SHADOW_OFFSET_Y_FACTOR: f64 = 0.008;
/// Native: the blur as offset copies `(dx, dy, weight)`, offsets in units
/// of the blur's sigma (`shadowBlur / 2`) around the shadow offset, weight
/// times the shadow's alpha. Tunable in the visual check.
pub const SHADOW_COPIES: [(f64, f64, f64); 3] =
    [(0.0, 0.0, 0.5), (-0.6, 0.4, 0.25), (0.6, 0.4, 0.25)];
/// The see-through layer's `globalAlpha` (T24).
pub const SEE_THROUGH_ALPHA: f64 = 0.95;
/// `rgb(8,10,22)`.
pub const MODULE_FILL: Rgb = Rgb::new(8, 10, 22);
/// `rgba(170,190,235,0.85)`.
pub const MODULE_STROKE: (Rgb, f64) = (Rgb::new(170, 190, 235), 0.85);
/// `rgb(210,220,255)`.
pub const MODULE_TEXT: Rgb = Rgb::new(210, 220, 255);
/// The reveal's alpha at its start (`0.3 + 0.7 * eased`).
pub const REVEAL_START_ALPHA: f64 = 0.3;
/// The reveal's thinnest opening, `H * 0.04`.
pub const REVEAL_MIN_HEIGHT_FACTOR: f64 = 0.04;
/// `scale(1.18)` of the shake.
pub const SHAKE_SCALE: f64 = 1.18;
/// `drawCentralOctagon`'s widest chroma stroke pulse (processing hook).
pub const OCTAGON_REACH_STROKE_PULSE: f64 = 1.72;

/// Where the overlay is in its timeline.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Hidden,
    Shaking,
    Revealing,
    Shown,
}

/// The shake of the whole Companion (`applyFailureShake`, rotation
/// dropped): `translate(dx, dy) scale(SHAKE_SCALE)` about the tile centre.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shake {
    /// Horizontal offset in units of `minD` (at most 0.1).
    pub dx: f64,
    /// Vertical offset in units of `minD` (at most 0.04).
    pub dy: f64,
    pub scale: f64,
}

impl Shake {
    /// The offset in pixels for a `width x height` tile.
    pub fn offset(&self, width: f64, height: f64) -> (f64, f64) {
        let min_d = width.min(height);
        (self.dx * min_d, self.dy * min_d)
    }

    /// `frame` shaken: every position `translate(offset) scale(scale)`
    /// about the frame's centre, radii, stroke widths and stamp sizes
    /// scaled (the CSS transform on the scene's canvas).
    pub fn apply<I>(&self, frame: &mut Frame<I>) {
        let (dx, dy) = self.offset(f64::from(frame.width), f64::from(frame.height));
        let (cx, cy) = (frame.width / 2.0, frame.height / 2.0);
        let (dx, dy, s) = (dx as f32, dy as f32, self.scale as f32);
        let at = |p: &mut Point| {
            p.x = cx + (p.x - cx) * s + dx;
            p.y = cy + (p.y - cy) * s + dy;
        };
        for op in &mut frame.ops {
            match op {
                Op::Circles { circles, .. } => {
                    for circle in circles {
                        at(&mut circle.centre);
                        circle.radius *= s;
                    }
                }
                Op::Polygons { polygons, .. } => {
                    polygons.iter_mut().flatten().for_each(at);
                }
                Op::Polyline { width, points, .. } => {
                    *width *= s;
                    points.iter_mut().for_each(at);
                }
                Op::Segments {
                    width, segments, ..
                } => {
                    *width *= s;
                    for segment in segments {
                        at(&mut segment.from);
                        at(&mut segment.to);
                    }
                }
                Op::Stamp {
                    centre, half_size, ..
                } => {
                    at(centre);
                    *half_size *= s;
                }
            }
        }
    }
}

/// The scene's clock under the alerts (`alertSceneMs`): the scene time is
/// the clock's time less what every alert so far withheld
/// ([`Overlay::scene_ms_withheld`]), so it stands still while a failure
/// shakes and resumes where it stopped. An alert replaced while it shakes
/// keeps what it withheld (the JS drops it, and the scene jumps).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SceneClock {
    /// Withheld by the alerts before the current one.
    withheld: f64,
    /// The current alert and what it had withheld when it was set.
    alert: Option<(Overlay, f64)>,
}

impl SceneClock {
    /// The scene time at `ms` of the clock.
    pub fn scene_ms(&self, ms: f64) -> f64 {
        ms - self.withheld_at(ms)
    }

    /// Everything withheld by `ms`.
    fn withheld_at(&self, ms: f64) -> f64 {
        self.withheld
            + self
                .alert
                .map_or(0.0, |(alert, from)| alert.scene_ms_withheld(ms) - from)
    }

    /// The alert showing from `ms` on (`None`: none). What the last one
    /// withheld stays withheld; the new one withholds from `ms`.
    pub fn set_alert(&mut self, alert: Option<Overlay>, ms: f64) {
        self.withheld = self.withheld_at(ms);
        self.alert = alert.map(|alert| (alert, alert.scene_ms_withheld(ms)));
    }

    /// The current alert.
    pub fn alert(&self) -> Option<Overlay> {
        self.alert.map(|(alert, _)| alert)
    }
}

/// An axis-aligned rectangle in final pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Rect {
    pub fn new(x: f64, y: f64, w: f64, h: f64) -> Self {
        Self { x, y, w, h }
    }

    fn right(&self) -> f64 {
        self.x + self.w
    }

    fn bottom(&self) -> f64 {
        self.y + self.h
    }

    fn polygon(&self) -> Vec<ScenePoint> {
        vec![
            (self.x, self.y),
            (self.right(), self.y),
            (self.right(), self.bottom()),
            (self.x, self.bottom()),
        ]
    }
}

/// How wide the alert band is next to the scene's own extent (its
/// shorter side, the square every scene is drawn in): a quarter wider,
/// so the band frames the scene with a margin on each side.
pub const ALERT_BAND_WIDTH_FACTOR: f64 = 1.25;

/// Where the alert band (wash, rails, title, frame and side modules)
/// draws in a `width x height` block: the block's full height, as wide as
/// [`ALERT_BAND_WIDTH_FACTOR`] times the block's shorter side but never
/// wider than the block, centred across it. A block already narrower
/// than that bound keeps the band edge to edge.
pub fn alert_band(width: f64, height: f64) -> Rect {
    let band_w = (width.min(height) * ALERT_BAND_WIDTH_FACTOR).min(width);
    Rect::new((width - band_w) * 0.5, 0.0, band_w, height)
}

/// `sceneAlertTitleLimits` of the showing scene: the y the top and bottom
/// letters stop short of.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TitleLimits {
    pub top: f64,
    pub bottom: f64,
}

/// The scene under the overlay, for its title reach (`*/see-through-hook.js`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AlertScene {
    /// Stops at the hieroglyph band.
    Idle,
    /// Same as Idle.
    Explorer,
    /// Stops at the octagon.
    Processing,
    /// Stops at the gold glyph ring (CielScenes copy).
    Raphael,
}

impl AlertScene {
    /// `sceneAlertTitleLimits(W, H)` (mini).
    pub fn title_limits(self, width: f64, height: f64) -> TitleLimits {
        let min_d = width.min(height);
        let (cy, reach) = match self {
            Self::Idle | Self::Explorer => (
                height / 2.0,
                HIEROGLYPH_BAND_OUTER_RADIUS_FRACTION * mini_scene_basis(width, height),
            ),
            Self::Processing => (
                height * MINI_CENTRE_Y_FACTOR,
                (min_d * OCTAGON_RADIUS_FACTOR * (1.0 + OCTAGON_PULSE_WOBBLE)
                    + OCTAGON_CHROMA_STROKE_PX
                        * octagon_mini_stroke_k()
                        * OCTAGON_REACH_STROKE_PULSE
                        / 2.0)
                    * PROCESSING_VIEW_ZOOM,
            ),
            Self::Raphael => (
                height / 2.0,
                (core_radius(min_d) * GLYPH_RING_GOLD_OUTER_FACTOR
                    + GLYPH_RING_DELIMITER_WIDTH / 2.0)
                    * RAPHAEL_MINI_SCENE_ZOOM,
            ),
        };
        let margin = f64::max(3.0, min_d * 0.012);
        TitleLimits {
            top: cy - reach - margin,
            bottom: cy + reach + margin,
        }
    }
}

/// One alert shown from `start_ms` for `duration_ms` (the app's clock, ms).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Overlay {
    kind: AlertKind,
    start_ms: f64,
    duration_ms: f64,
}

impl Overlay {
    pub fn new(kind: AlertKind, start_ms: f64, duration_ms: f64) -> Self {
        Self {
            kind,
            start_ms,
            duration_ms,
        }
    }

    pub fn kind(&self) -> AlertKind {
        self.kind
    }

    pub fn theme(&self) -> &'static Theme {
        theme(self.kind)
    }

    fn elapsed(&self, ms: f64) -> f64 {
        ms - self.start_ms
    }

    /// `advanceKindState`.
    pub fn state(&self, ms: f64) -> State {
        let elapsed = self.elapsed(ms);
        let shake_ms = self.theme().shake_ms;
        if elapsed < 0.0 {
            State::Hidden
        } else if elapsed < shake_ms {
            State::Shaking
        } else if elapsed < shake_ms + FAILURE_REVEAL_MS {
            State::Revealing
        } else {
            State::Shown
        }
    }

    /// `applyFailureShake(elapsed)` while shaking.
    pub fn shake(&self, ms: f64) -> Option<Shake> {
        if self.state(ms) != State::Shaking {
            return None;
        }
        let elapsed = self.elapsed(ms);
        let decay = 1.0 - elapsed / FAILURE_SHAKE_MS;
        let amplitude = 0.5 + 0.5 * decay;
        let t = elapsed / 1000.0;
        Some(Shake {
            dx: amplitude * 0.1 * ((t * 131.0).sin() * 0.65 + (t * 211.0 + 1.3).sin() * 0.35),
            dy: amplitude * 0.04 * ((t * 109.0 + 2.1).sin() * 0.6 + (t * 197.0 + 0.4).sin() * 0.4),
            scale: SHAKE_SCALE,
        })
    }

    /// True while the scene's clock must stand still (`alertSceneMs`).
    pub fn scene_clock_frozen(&self, ms: f64) -> bool {
        self.state(ms) == State::Shaking
    }

    /// How much of the scene clock this alert has withheld by `ms`
    /// (`alertSceneMs`: the scene time is `ms - withheld`, frozen at the
    /// start while shaking, then `shakeMs` behind).
    pub fn scene_ms_withheld(&self, ms: f64) -> f64 {
        self.elapsed(ms).clamp(0.0, self.theme().shake_ms)
    }

    /// The module counter: `floor(shownMs / 100) % 100`.
    pub fn counter(&self, ms: f64) -> u32 {
        let shown = (self.elapsed(ms) - self.theme().shake_ms).max(0.0);
        ((shown / FAILURE_COUNTER_STEP_MS).floor() as u64 % 100) as u32
    }

    /// True once `duration_ms` has passed since the start
    /// (`signalDoneIfElapsed`).
    pub fn finished(&self, ms: f64) -> bool {
        self.elapsed(ms) >= self.duration_ms
    }

    /// The reveal's clip rect and alpha for a `width x height` tile, or
    /// `None` when nothing is drawn (hidden, shaking, finished).
    pub fn reveal(&self, ms: f64, width: f64, height: f64) -> Option<(Rect, f64)> {
        if self.finished(ms) {
            return None;
        }
        match self.state(ms) {
            State::Hidden | State::Shaking => None,
            State::Shown => Some((Rect::new(0.0, 0.0, width, height), 1.0)),
            State::Revealing => {
                let shown = (self.elapsed(ms) - self.theme().shake_ms).max(0.0);
                let t = (shown / FAILURE_REVEAL_MS).min(1.0);
                let eased = 1.0 - (1.0 - t).powi(3);
                let line_t = (t / FAILURE_REVEAL_LINE_SHARE).min(1.0);
                let open_t =
                    ((t - FAILURE_REVEAL_LINE_SHARE) / (1.0 - FAILURE_REVEAL_LINE_SHARE)).max(0.0);
                let reveal_w = width * (1.0 - (1.0 - line_t).powi(2));
                let reveal_h = f64::max(
                    height * REVEAL_MIN_HEIGHT_FACTOR,
                    height * (1.0 - (1.0 - open_t).powi(3)),
                );
                let clip = Rect::new(
                    (width - reveal_w) * 0.5,
                    (height - reveal_h) * 0.5,
                    reveal_w,
                    reveal_h,
                );
                Some((
                    clip,
                    REVEAL_START_ALPHA + (1.0 - REVEAL_START_ALPHA) * eased,
                ))
            }
        }
    }

    /// The overlay's geometry at `ms` in a `width x height` block, or
    /// `None` when nothing is drawn: laid out in the block's
    /// [`alert_band`] (its tile, reveal included) and placed there, in the
    /// block's pixels.
    pub fn layout(&self, ms: f64, width: f64, height: f64, scene: AlertScene) -> Option<Layout> {
        let band = alert_band(width, height);
        let (clip, alpha) = self.reveal(ms, band.w, band.h)?;
        let theme = self.theme();
        let layout = Layout::new(
            theme,
            self.counter(ms),
            band.w,
            band.h,
            scene.title_limits(width, height),
            clip,
            alpha,
            &glyphs::title(self.kind),
            glyphs::module_text,
            glyphs::MODULE_MIDDLE_Y,
        );
        Some(layout.shifted(band.x))
    }

    /// The whole overlay at `ms` without the see-through layer; empty when
    /// nothing is drawn.
    pub fn frame<I>(&self, ms: f64, width: f32, height: f32, scene: AlertScene) -> Frame<I> {
        let mut ops = Vec::new();
        if let Some(layout) = self.layout(ms, f64::from(width), f64::from(height), scene) {
            layout.paint_under_see_through(&mut ops);
            layout.paint_over_see_through(&mut ops);
        }
        Frame { width, height, ops }
    }
}

/// The overlay's geometry for one frame, in final pixels.
#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    /// The size of the band it is laid out in ([`alert_band`]).
    pub width: f64,
    pub height: f64,
    pub min_d: f64,
    /// `frame` (the outline).
    pub frame: Rect,
    /// `failureRails`.
    pub rails: [Rect; 4],
    /// The top and bottom title clip bands.
    pub title_bands: [Rect; 2],
    /// The reveal's clip (the whole tile once shown).
    pub clip: Rect,
    /// The reveal's alpha, multiplied into every op.
    pub alpha: f64,
    /// The title's font size in px.
    pub font_size: f64,
    /// The modules' box size and digit size in px.
    pub module_box: (f64, f64),
    pub digit_size: f64,
    theme: &'static Theme,
    wash: Vec<Rect>,
    /// Title pieces clipped to the bands (not to the reveal).
    letters: Vec<Vec<ScenePoint>>,
    boxes: Vec<Rect>,
    module_line_width: f64,
    module_text: Vec<Vec<ScenePoint>>,
}

impl Layout {
    #[allow(clippy::too_many_arguments)]
    fn new(
        theme: &'static Theme,
        counter: u32,
        width: f64,
        height: f64,
        limits: TitleLimits,
        clip: Rect,
        alpha: f64,
        title: &GlyphRun,
        module_text: impl Fn(&str) -> GlyphRun,
        module_middle: f64,
    ) -> Self {
        let (w, h) = (width, height);
        let min_d = w.min(h);
        let fx = w * FRAME_X_FACTOR;
        let fy = h * FRAME_Y_FACTOR;
        let frame = Rect::new(fx, fy, w - fx * 2.0, h - fy * 2.0);
        let rails = failure_rails(frame, w, h);
        let tile = Rect::new(0.0, 0.0, w, h);
        let wash = even_odd_wash(tile, &rails);

        // failureTitleLayout + drawFailureTitleReach.
        let font_size = frame.w * TITLE_WIDTH_FACTOR / title.advance.max(0.01);
        let ink_top = title
            .pieces
            .iter()
            .flatten()
            .map(|p| -p.1)
            .fold(0.0, f64::max);
        let ascent = if ink_top > 0.0 {
            ink_top * font_size
        } else {
            font_size * TITLE_ASCENT_FALLBACK_EM
        };
        let top = (limits.top - frame.y).min(ascent).max(0.0);
        let bottom = (frame.bottom() - limits.bottom).min(ascent).max(0.0);
        let top_offset = ascent - top;
        let bottom_offset = ascent - bottom;
        let band = h * TITLE_BAND_FACTOR;
        let top_band = band.max(top);
        let bottom_band = band.max(bottom);
        let title_bands = [
            Rect::new(frame.x, frame.y, frame.w, top_band),
            Rect::new(frame.x, frame.bottom() - bottom_band, frame.w, bottom_band),
        ];
        let left = w * 0.5 - title.advance * font_size * 0.5;
        let top_baseline = frame.y - top_offset;
        let bottom_baseline = frame.bottom() + bottom_offset;
        let mut letters = Vec::new();
        for piece in &title.pieces {
            let mirrored: Vec<ScenePoint> = piece
                .iter()
                .map(|p| (left + p.0 * font_size, top_baseline - p.1 * font_size))
                .collect();
            letters.extend(clip_convex(&mirrored, title_bands[0]));
            let upright: Vec<ScenePoint> = piece
                .iter()
                .map(|p| (left + p.0 * font_size, bottom_baseline + p.1 * font_size))
                .collect();
            letters.extend(clip_convex(&upright, title_bands[1]));
        }

        // drawFailureModules.
        let box_w = f64::max(16.0, w * 0.018);
        let gap = h * 0.012;
        let pad = box_w * 0.35;
        let longest = format!("00:99 {}", &theme.bits[..8]);
        let label_per_px = module_text(&longest).advance;
        let fit = box_w * 0.62;
        let digit_size = if label_per_px > 0.0 {
            fit.min((frame.h * 0.92 - gap * 3.0) / 4.0 / label_per_px - pad * 2.0 / label_per_px)
        } else {
            fit
        };
        let box_h = label_per_px * digit_size + pad * 2.0;
        let stack_top = h * 0.5 - (box_h * 4.0 + gap * 3.0) * 0.5;
        let columns = [frame.x * 0.62, frame.right() + (w - frame.right()) * 0.38];
        let bits: Vec<char> = theme.bits.chars().collect();
        let mut boxes = Vec::new();
        let mut text = Vec::new();
        for (column, &centre_x) in columns.iter().enumerate() {
            let (sin, cos) = if column == 0 { (-1.0, 0.0) } else { (1.0, 0.0) };
            for slot in 0..4 {
                let y = stack_top + slot as f64 * (box_h + gap);
                boxes.push(Rect::new(centre_x - box_w * 0.5, y, box_w, box_h));
                let offset = (column * 4 + slot) * 8;
                let label: String = std::iter::once(format!("00:{counter} "))
                    .chain((0..8).map(|i| bits[(offset + i) % bits.len()].to_string()))
                    .collect();
                let run = module_text(&label);
                let centre = (centre_x, y + box_h * 0.5);
                for piece in &run.pieces {
                    text.push(
                        piece
                            .iter()
                            .map(|p| {
                                let x = (p.0 - run.advance * 0.5) * digit_size;
                                // `textBaseline = "middle"`: the em box's
                                // middle at the box centre.
                                let y = (p.1 - module_middle) * digit_size;
                                (centre.0 + x * cos - y * sin, centre.1 + x * sin + y * cos)
                            })
                            .collect(),
                    );
                }
            }
        }

        Self {
            width: w,
            height: h,
            min_d,
            frame,
            rails,
            title_bands,
            clip: clip_rect(clip, tile),
            alpha,
            font_size,
            module_box: (box_w, box_h),
            digit_size,
            theme,
            wash,
            letters,
            boxes,
            module_line_width: f64::max(1.0, min_d * 0.0018),
            module_text: text,
        }
    }

    /// The layout moved `dx` across (its band's place in the block).
    fn shifted(mut self, dx: f64) -> Self {
        if dx == 0.0 {
            return self;
        }
        let rect = |r: &mut Rect| r.x += dx;
        let polygon = |piece: &mut Vec<ScenePoint>| piece.iter_mut().for_each(|p| p.0 += dx);
        rect(&mut self.frame);
        rect(&mut self.clip);
        self.rails.iter_mut().for_each(rect);
        self.title_bands.iter_mut().for_each(rect);
        self.wash.iter_mut().for_each(rect);
        self.boxes.iter_mut().for_each(rect);
        self.letters.iter_mut().for_each(polygon);
        self.module_text.iter_mut().for_each(polygon);
        self
    }

    /// The title letters as drawn (bands and reveal applied): the mask the
    /// see-through raster is cut to (T24).
    pub fn letter_mask(&self) -> Vec<Vec<ScenePoint>> {
        clip_all(&self.letters, self.clip)
    }

    /// Wash, rails, the letters' shadow and the letters.
    pub fn paint_under_see_through<I>(&self, ops: &mut Vec<Op<I>>) {
        let (wash_color, wash_alpha) = self.theme.wash;
        let wash: Vec<_> = self.wash.iter().map(Rect::polygon).collect();
        self.push(ops, wash_color, wash_alpha, &wash);
        let rails: Vec<_> = self.rails.iter().map(Rect::polygon).collect();
        self.push(ops, RAIL_COLOR.0, RAIL_COLOR.1, &rails);

        let sigma = self.min_d * SHADOW_BLUR_FACTOR / 2.0;
        let offset_y = self.min_d * SHADOW_OFFSET_Y_FACTOR;
        for (dx, dy, weight) in SHADOW_COPIES {
            let (dx, dy) = (dx * sigma, offset_y + dy * sigma);
            let shifted: Vec<Vec<ScenePoint>> = self
                .letters
                .iter()
                .map(|piece| piece.iter().map(|p| (p.0 + dx, p.1 + dy)).collect())
                .collect();
            self.push(
                ops,
                SHADOW_COLOR.0,
                SHADOW_COLOR.1 * LETTERS_ALPHA * weight,
                &shifted,
            );
        }
        self.push(ops, self.theme.keyed_letters, LETTERS_ALPHA, &self.letters);
    }

    /// The frame outline and the modules.
    pub fn paint_over_see_through<I>(&self, ops: &mut Vec<Op<I>>) {
        let outline_width = f64::max(2.0, self.min_d * 0.004);
        let outline: Vec<_> = stroke_rect(self.frame, outline_width)
            .iter()
            .map(Rect::polygon)
            .collect();
        self.push(ops, RAIL_COLOR.0, RAIL_COLOR.1, &outline);
        let fills: Vec<_> = self.boxes.iter().map(Rect::polygon).collect();
        self.push(ops, MODULE_FILL, 1.0, &fills);
        let strokes: Vec<_> = self
            .boxes
            .iter()
            .flat_map(|b| stroke_rect(*b, self.module_line_width))
            .map(|r| r.polygon())
            .collect();
        self.push(ops, MODULE_STROKE.0, MODULE_STROKE.1, &strokes);
        self.push(ops, MODULE_TEXT, 1.0, &self.module_text);
    }

    /// One batch: clipped to the reveal, alpha times the reveal's, dropped
    /// when nothing remains.
    fn push<I>(&self, ops: &mut Vec<Op<I>>, color: Rgb, alpha: f64, polygons: &[Vec<ScenePoint>]) {
        let alpha = alpha * self.alpha;
        let polygons: Vec<Vec<Point>> = clip_all(polygons, self.clip)
            .into_iter()
            .map(|polygon| polygon.into_iter().map(point).collect())
            .collect();
        if polygons.is_empty() || alpha <= 0.0 {
            return;
        }
        ops.push(Op::Polygons {
            color,
            alpha: alpha as f32,
            polygons,
        });
    }
}

/// `failureRails`: two rails above the frame and two below.
fn failure_rails(frame: Rect, w: f64, h: f64) -> [Rect; 4] {
    let rail_h = f64::max(6.0, h * 0.012);
    let rail_ys = [frame.y * 0.72, frame.bottom() + (h - frame.bottom()) * 0.28];
    let spans = [(0.09, 0.35), (0.65, 0.91)];
    let rail = |i: usize, j: usize| {
        let (from, to) = spans[j];
        Rect::new(w * from, rail_ys[i] - rail_h * 0.5, w * (to - from), rail_h)
    };
    [rail(0, 0), rail(0, 1), rail(1, 0), rail(1, 1)]
}

/// The tile minus the rails with the even-odd rule, as rectangles: strips
/// between the rails' y edges, split at their x edges, kept where the
/// tile plus the rails covering a cell is odd.
fn even_odd_wash(tile: Rect, rails: &[Rect]) -> Vec<Rect> {
    let mut ys = vec![tile.y, tile.bottom()];
    let mut xs = vec![tile.x, tile.right()];
    for rail in rails {
        ys.extend([rail.y, rail.bottom()]);
        xs.extend([rail.x, rail.right()]);
    }
    let clamp_sort = |v: &mut Vec<f64>, lo: f64, hi: f64| {
        for x in v.iter_mut() {
            *x = x.clamp(lo, hi);
        }
        v.sort_by(f64::total_cmp);
        v.dedup();
    };
    clamp_sort(&mut ys, tile.y, tile.bottom());
    clamp_sort(&mut xs, tile.x, tile.right());
    let covers = |r: &Rect, x: f64, y: f64| x > r.x && x < r.right() && y > r.y && y < r.bottom();
    let mut pieces = Vec::new();
    for row in ys.windows(2) {
        let my = (row[0] + row[1]) / 2.0;
        let mut run: Option<(f64, f64)> = None;
        for col in xs.windows(2) {
            let mx = (col[0] + col[1]) / 2.0;
            let count = 1 + rails.iter().filter(|r| covers(r, mx, my)).count();
            if count % 2 == 1 {
                run = Some(run.map_or((col[0], col[1]), |(a, _)| (a, col[1])));
            } else if let Some((a, b)) = run.take() {
                pieces.push(Rect::new(a, row[0], b - a, row[1] - row[0]));
            }
        }
        if let Some((a, b)) = run {
            pieces.push(Rect::new(a, row[0], b - a, row[1] - row[0]));
        }
    }
    pieces
}

/// `strokeRect` with miter corners as four non-overlapping rectangles.
fn stroke_rect(r: Rect, width: f64) -> [Rect; 4] {
    let half = width / 2.0;
    let side_h = (r.h - width).max(0.0);
    [
        Rect::new(r.x - half, r.y - half, r.w + width, width),
        Rect::new(r.x - half, r.bottom() - half, r.w + width, width),
        Rect::new(r.x - half, r.y + half, width, side_h),
        Rect::new(r.right() - half, r.y + half, width, side_h),
    ]
}

fn clip_rect(a: Rect, b: Rect) -> Rect {
    let x0 = a.x.max(b.x);
    let y0 = a.y.max(b.y);
    let x1 = a.right().min(b.right());
    let y1 = a.bottom().min(b.bottom());
    Rect::new(x0, y0, (x1 - x0).max(0.0), (y1 - y0).max(0.0))
}

fn clip_all(polygons: &[Vec<ScenePoint>], rect: Rect) -> Vec<Vec<ScenePoint>> {
    polygons
        .iter()
        .filter_map(|polygon| clip_convex(polygon, rect))
        .collect()
}

/// Twice the signed area (positive: clockwise on screen, y down).
fn signed_area2(polygon: &[ScenePoint]) -> f64 {
    let n = polygon.len();
    (0..n)
        .map(|i| {
            let a = polygon[i];
            let b = polygon[(i + 1) % n];
            a.0 * b.1 - b.0 * a.1
        })
        .sum()
}

/// A convex polygon clipped to `rect` (Sutherland-Hodgman), wound
/// clockwise on screen; `None` when nothing of area remains.
fn clip_convex(polygon: &[ScenePoint], rect: Rect) -> Option<Vec<ScenePoint>> {
    if rect.w <= 0.0 || rect.h <= 0.0 {
        return None;
    }
    let mut points = polygon.to_vec();
    // (axis, bound, keep below)
    let edges = [
        (0, rect.x, false),
        (0, rect.right(), true),
        (1, rect.y, false),
        (1, rect.bottom(), true),
    ];
    for (axis, bound, below) in edges {
        if points.is_empty() {
            return None;
        }
        let coord = |p: ScenePoint| if axis == 0 { p.0 } else { p.1 };
        let inside = |p: ScenePoint| {
            if below {
                coord(p) <= bound
            } else {
                coord(p) >= bound
            }
        };
        let mut out = Vec::with_capacity(points.len() + 2);
        for i in 0..points.len() {
            let a = points[i];
            let b = points[(i + 1) % points.len()];
            let (ia, ib) = (inside(a), inside(b));
            if ia {
                out.push(a);
            }
            if ia != ib {
                let t = (bound - coord(a)) / (coord(b) - coord(a));
                let cut = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
                out.push(if axis == 0 {
                    (bound, cut.1)
                } else {
                    (cut.0, bound)
                });
            }
        }
        points = out;
    }
    let area = signed_area2(&points);
    if points.len() < 3 || area.abs() < 1e-9 {
        return None;
    }
    if area < 0.0 {
        points.reverse();
    }
    Some(points)
}

fn point((x, y): ScenePoint) -> Point {
    Point {
        x: x as f32,
        y: y as f32,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    type Ops = Vec<Op<()>>;

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-9, "{a} != {b}");
    }

    fn rect_close(r: Rect, x: f64, y: f64, w: f64, h: f64) {
        close(r.x, x);
        close(r.y, y);
        close(r.w, w);
        close(r.h, h);
    }

    /// A test title: `advance` 4.2 em, one 0.74 em tall convex block per
    /// letter (the node pins mock `measureText` with these metrics).
    fn test_title() -> GlyphRun {
        GlyphRun {
            advance: 4.2,
            pieces: (0..6)
                .map(|i| {
                    let x = 0.05 + i as f64 * 0.7;
                    vec![(x, 0.0), (x + 0.6, 0.0), (x + 0.6, -0.74), (x, -0.74)]
                })
                .collect(),
        }
    }

    /// The test monospace face's em box: 0.8 em above the baseline, 0.2
    /// below, so `textBaseline = "middle"` sits 0.3 em above the baseline
    /// (not at its ink's middle, 0.35 em).
    const TEST_MONO_MIDDLE: f64 = -0.3;

    /// A test monospace face: 0.6 em per character, one 0.7 em block each.
    fn test_mono(text: &str) -> GlyphRun {
        GlyphRun {
            advance: 0.6 * text.chars().count() as f64,
            pieces: text
                .chars()
                .enumerate()
                .filter(|(_, c)| *c != ' ')
                .map(|(i, _)| {
                    let x = i as f64 * 0.6 + 0.05;
                    vec![(x, 0.0), (x + 0.5, 0.0), (x + 0.5, -0.7), (x, -0.7)]
                })
                .collect(),
        }
    }

    fn layout(kind: AlertKind, w: f64, h: f64, scene: AlertScene, counter: u32) -> Layout {
        Layout::new(
            theme(kind),
            counter,
            w,
            h,
            scene.title_limits(w, h),
            Rect::new(0.0, 0.0, w, h),
            1.0,
            &test_title(),
            test_mono,
            TEST_MONO_MIDDLE,
        )
    }

    #[test]
    fn themes_keep_the_js_values() {
        let failed = theme(AlertKind::Failed);
        assert_eq!(failed.title, "FAILED");
        assert_eq!(failed.wash, (Rgb::new(196, 12, 30), 0.52));
        assert_eq!(failed.keyed_letters, Rgb::new(255, 0, 36));
        assert_eq!(failed.intersections, Rgb::new(0, 160, 196));
        assert_eq!(failed.shake_ms, 230.0);
        let warning = theme(AlertKind::Warning);
        assert_eq!(warning.wash, (Rgb::new(255, 200, 20), 0.58));
        assert_eq!(warning.keyed_letters, Rgb::new(255, 163, 0));
        assert_eq!(warning.intersections, Rgb::new(88, 40, 196));
        assert_eq!(warning.shake_ms, 0.0);
        assert_eq!(warning.bits.len(), 56);
    }

    #[test]
    fn failed_timeline_shakes_then_reveals_then_shows() {
        let overlay = Overlay::new(AlertKind::Failed, 1000.0, 5000.0);
        assert_eq!(overlay.state(999.0), State::Hidden);
        assert_eq!(overlay.state(1000.0), State::Shaking);
        assert_eq!(overlay.state(1229.9), State::Shaking);
        assert_eq!(overlay.state(1230.0), State::Revealing);
        assert_eq!(overlay.state(1929.9), State::Revealing);
        assert_eq!(overlay.state(1930.0), State::Shown);
        assert!(overlay.scene_clock_frozen(1100.0));
        assert!(!overlay.scene_clock_frozen(1230.0));
        close(overlay.scene_ms_withheld(900.0), 0.0);
        close(overlay.scene_ms_withheld(1100.0), 100.0);
        close(overlay.scene_ms_withheld(9000.0), 230.0);
        assert!(overlay.reveal(1100.0, 288.0, 288.0).is_none());
        assert!(!overlay.finished(5999.0));
        assert!(overlay.finished(6000.0));
        assert!(overlay.reveal(6000.0, 288.0, 288.0).is_none());
        // `Math.floor(shownMs / 100) % 100`.
        assert_eq!(overlay.counter(1230.0 + 750.0), 7);
        assert_eq!(overlay.counter(1230.0 + 12345.0), 23);
        assert_eq!(overlay.counter(1100.0), 0);
    }

    #[test]
    fn warning_skips_the_shake() {
        let overlay = Overlay::new(AlertKind::Warning, 0.0, 3_600_000.0);
        assert_eq!(overlay.state(0.0), State::Revealing);
        assert!(overlay.shake(0.0).is_none());
        assert!(!overlay.scene_clock_frozen(0.0));
        close(overlay.scene_ms_withheld(500.0), 0.0);
        assert_eq!(overlay.state(700.0), State::Shown);
    }

    #[test]
    fn shake_matches_apply_failure_shake() {
        // `applyFailureShake` in a 120 x 90 tile (CSS `toFixed(2)`).
        let overlay = Overlay::new(AlertKind::Failed, 0.0, 5000.0);
        for (elapsed, dx, dy) in [
            (0.0, 3.04, 2.43),
            (57.0, 6.65, 0.68),
            (115.0, 3.62, 0.48),
            (229.0, -3.86, 1.74),
        ] {
            let shake = overlay.shake(elapsed).unwrap();
            let (x, y) = shake.offset(120.0, 90.0);
            assert!(
                (x - dx).abs() <= 0.005 && (y - dy).abs() <= 0.005,
                "{elapsed}: {x} {y}"
            );
            assert_eq!(shake.scale, 1.18);
        }
        assert!(overlay.shake(230.0).is_none());
    }

    #[test]
    fn reveal_clip_and_alpha_match_draw_failure_layer() {
        let overlay = Overlay::new(AlertKind::Failed, 0.0, 5000.0);
        // shownMs -> (x, y, w, h, alpha), 288 x 288.
        for (shown, x, y, w, h, alpha) in [
            (
                100.0,
                26.448979591836732,
                138.24,
                235.10204081632654,
                11.52,
                0.5591836734693876,
            ),
            (175.0, 0.0, 138.24, 288.0, 11.52, 0.7046874999999999),
            (
                350.0,
                0.0,
                42.666666666666686,
                288.0,
                202.66666666666663,
                0.9124999999999999,
            ),
        ] {
            let (clip, a) = overlay.reveal(230.0 + shown, 288.0, 288.0).unwrap();
            rect_close(clip, x, y, w, h);
            close(a, alpha);
        }
        let (clip, a) = overlay.reveal(230.0, 288.0, 288.0).unwrap();
        close(clip.w, 0.0);
        close(a, 0.3);
        let (clip, a) = overlay.reveal(930.0, 288.0, 288.0).unwrap();
        rect_close(clip, 0.0, 0.0, 288.0, 288.0);
        close(a, 1.0);
    }

    #[test]
    fn title_limits_match_the_scene_hooks() {
        let idle = AlertScene::Idle.title_limits(288.0, 288.0);
        close(idle.top, 76.98036363636363);
        close(idle.bottom, 211.01963636363635);
        assert_eq!(AlertScene::Explorer.title_limits(288.0, 288.0), idle);
        let processing = AlertScene::Processing.title_limits(288.0, 288.0);
        close(processing.top, 94.4104);
        close(processing.bottom, 202.22959999999998);
        let raphael = AlertScene::Raphael.title_limits(288.0, 288.0);
        close(raphael.top, 63.210321276595735);
        close(raphael.bottom, 224.78967872340425);
    }

    #[test]
    fn frame_rails_and_title_layout_match_the_js() {
        let l = layout(AlertKind::Failed, 288.0, 288.0, AlertScene::Raphael, 7);
        rect_close(
            l.frame,
            10.943999999999999,
            18.432000000000002,
            266.112,
            251.136,
        );
        rect_close(
            l.rails[0],
            25.919999999999998,
            10.271040000000001,
            74.88,
            6.0,
        );
        rect_close(
            l.rails[1],
            187.20000000000002,
            10.271040000000001,
            74.88,
            6.0,
        );
        rect_close(l.rails[3], 187.20000000000002, 271.72896, 74.88, 6.0);
        close(l.font_size, 61.4592);
        rect_close(
            l.title_bands[0],
            10.943999999999999,
            18.432000000000002,
            266.112,
            66.24000000000001,
        );
        rect_close(
            l.title_bands[1],
            10.943999999999999,
            203.32799999999997,
            266.112,
            66.24000000000001,
        );
        // Raphael's ring stops the letters 0.7015 px short of their ascent:
        // the top copy's baseline is translated to 17.7305, the bottom's to
        // 270.2695, so the letters' far edges land at frame.y + 44.78.
        let mask = l.letter_mask();
        let top_edge = mask
            .iter()
            .flatten()
            .filter(|p| p.1 < 144.0)
            .map(|p| p.1)
            .fold(0.0, f64::max);
        close(top_edge, 17.730513276595737 + 0.74 * 61.4592);
        let bottom_edge = mask
            .iter()
            .flatten()
            .filter(|p| p.1 > 144.0)
            .map(|p| p.1)
            .fold(f64::INFINITY, f64::min);
        close(bottom_edge, 270.26948672340427 - 0.74 * 61.4592);

        // A short tile: the reach is clamped and the bands stay 23 % of H.
        let small = layout(AlertKind::Failed, 120.0, 90.0, AlertScene::Raphael, 7);
        close(small.font_size, 25.607999999999997);
        rect_close(small.title_bands[0], 4.56, 5.76, 110.88, 20.7);
        rect_close(small.title_bands[1], 4.56, 63.540000000000006, 110.88, 20.7);
        let wide = layout(AlertKind::Failed, 320.0, 200.0, AlertScene::Idle, 7);
        close(wide.font_size, 68.288);
        rect_close(wide.title_bands[1], 12.16, 141.20000000000002, 295.68, 46.0);
    }

    #[test]
    fn modules_match_draw_failure_modules() {
        let l = layout(AlertKind::Failed, 288.0, 288.0, AlertScene::Idle, 7);
        close(l.digit_size, 5.234438095238096);
        close(l.module_box.0, 16.0);
        close(l.module_box.1, 55.16928);
        rect_close(l.boxes[0], -1.2147200000000007, 28.47744, 16.0, 55.16928);
        rect_close(l.boxes[1], -1.2147200000000007, 87.10272, 16.0, 55.16928);
        // The last box's centre (`translate(281.21472, 231.93792)`).
        let last = l.boxes[7];
        close(last.x + last.w / 2.0, 281.21472);
        close(last.y + last.h / 2.0, 231.93792000000002);
        let wide = layout(AlertKind::Failed, 320.0, 200.0, AlertScene::Idle, 7);
        close(wide.digit_size, 3.227619047619048);
        rect_close(
            wide.boxes[0],
            -0.4607999999999999,
            19.775999999999996,
            16.0,
            38.312000000000005,
        );
    }

    #[test]
    fn module_text_is_rotated_up_on_the_left_and_down_on_the_right() {
        let l = layout(AlertKind::Failed, 288.0, 288.0, AlertScene::Idle, 7);
        // "00:7 01000101": 12 inked characters per box, 8 boxes.
        assert_eq!(l.module_text.len(), 96);
        // Left column, rotate(-90deg): the label's start is at the bottom.
        let first = &l.module_text[0];
        let centre = (6.785279999999999, 56.06208);
        let run_half = 0.6 * 13.0 / 2.0 * l.digit_size;
        assert!(
            first
                .iter()
                .all(|p| p.1 > centre.1 + run_half - 0.6 * l.digit_size - 1e-9)
        );
        // Right column, rotate(+90deg): the label's start is at the top.
        let right = &l.module_text[48];
        let top_of_box = l.boxes[4].y + l.boxes[4].h / 2.0 - run_half;
        assert!(
            right
                .iter()
                .all(|p| p.1 < top_of_box + 0.6 * l.digit_size + 1e-9)
        );
    }

    #[test]
    fn module_text_centres_its_em_box_as_text_baseline_middle() {
        // `drawFailureModules`' first box (left column, rotate(-90deg)),
        // the mock face's ink 0..0.7 em above a baseline put 0.3 em under
        // the anchor (node): 4.6915..8.3556 across, not the ink-centred
        // 4.9532..8.6173.
        let l = layout(AlertKind::Failed, 288.0, 288.0, AlertScene::Idle, 7);
        let first: Vec<&ScenePoint> = l.module_text[..12].iter().flatten().collect();
        let left = first.iter().map(|p| p.0).fold(f64::INFINITY, f64::min);
        let right = first.iter().map(|p| p.0).fold(f64::NEG_INFINITY, f64::max);
        close(left, 4.691504761904762);
        close(right, 8.355611428571429);
        // The real face: the em box's middle (`MODULE_MIDDLE_Y`) on the
        // box's centre line, so the ink sits where Edge drew it.
        let overlay = Overlay::new(AlertKind::Failed, 0.0, 5000.0);
        let real = overlay
            .layout(2000.0, 288.0, 288.0, AlertScene::Idle)
            .unwrap();
        let centre_x = real.boxes[0].x + real.boxes[0].w / 2.0;
        let run = glyphs::module_text("00:7 01000101");
        let ink_low = run.pieces.iter().flatten().map(|p| p.1).fold(0.0, f64::max);
        let left = real.module_text[..run.pieces.len()]
            .iter()
            .flatten()
            .map(|p| p.0)
            .fold(f64::NEG_INFINITY, f64::max);
        close(
            left,
            centre_x + (ink_low - glyphs::MODULE_MIDDLE_Y) * real.digit_size,
        );
    }

    #[test]
    fn the_shake_moves_and_scales_every_op_about_the_centre() {
        use crate::scenes::kit::frame::{Circle, Segment};
        let at = |x, y| Point { x, y };
        let mut frame: Frame<u8> = Frame {
            width: 200.0,
            height: 100.0,
            ops: vec![
                Op::Circles {
                    color: MODULE_FILL,
                    circles: vec![Circle {
                        centre: at(100.0, 50.0),
                        radius: 10.0,
                        alpha: 1.0,
                    }],
                },
                Op::Polygons {
                    color: MODULE_FILL,
                    alpha: 1.0,
                    polygons: vec![vec![at(0.0, 0.0), at(200.0, 100.0), at(0.0, 100.0)]],
                },
                Op::Polyline {
                    color: MODULE_FILL,
                    alpha: 1.0,
                    width: 2.0,
                    closed: false,
                    points: vec![at(150.0, 50.0)],
                },
                Op::Segments {
                    color: MODULE_FILL,
                    width: 1.0,
                    segments: vec![Segment {
                        from: at(100.0, 0.0),
                        to: at(100.0, 100.0),
                        alpha: 1.0,
                        round_from: false,
                        round_to: false,
                    }],
                },
                Op::Stamp {
                    image: 3,
                    centre: at(50.0, 50.0),
                    half_size: 20.0,
                    alpha: 0.5,
                },
            ],
        };
        // dx 0.1 minD = 10 px, dy -0.04 minD = -4 px.
        Shake {
            dx: 0.1,
            dy: -0.04,
            scale: 1.5,
        }
        .apply(&mut frame);
        let near = |p: Point, x: f32, y: f32| {
            assert!((p.x - x).abs() < 1e-4 && (p.y - y).abs() < 1e-4, "{p:?}");
        };
        let [
            Op::Circles { circles, .. },
            Op::Polygons { polygons, .. },
            Op::Polyline { width, points, .. },
            Op::Segments {
                width: line,
                segments,
                ..
            },
            Op::Stamp {
                centre, half_size, ..
            },
        ] = frame.ops.as_slice()
        else {
            panic!("{:?}", frame.ops)
        };
        near(circles[0].centre, 110.0, 46.0);
        assert_eq!(circles[0].radius, 15.0);
        near(polygons[0][0], -40.0, -29.0);
        near(polygons[0][1], 260.0, 121.0);
        near(points[0], 185.0, 46.0);
        assert_eq!((*width, *line), (3.0, 1.5));
        near(segments[0].from, 110.0, -29.0);
        near(segments[0].to, 110.0, 121.0);
        near(*centre, 35.0, 46.0);
        assert_eq!(*half_size, 30.0);
    }

    #[test]
    fn the_scene_clock_stands_still_while_a_failure_shakes() {
        let mut clock = SceneClock::default();
        close(clock.scene_ms(500.0), 500.0);
        let failed = Overlay::new(AlertKind::Failed, 1000.0, 5000.0);
        clock.set_alert(Some(failed), 1000.0);
        assert_eq!(clock.alert(), Some(failed));
        close(clock.scene_ms(1000.0), 1000.0);
        close(clock.scene_ms(1200.0), 1000.0);
        // Resumes where it stopped: no jump.
        close(clock.scene_ms(1230.0), 1000.0);
        close(clock.scene_ms(1240.0), 1010.0);
        // Hidden: what it withheld stays withheld.
        clock.set_alert(None, 3000.0);
        close(clock.scene_ms(3000.0), 2770.0);
        // A warning withholds nothing.
        clock.set_alert(
            Some(Overlay::new(AlertKind::Warning, 4000.0, 3_600_000.0)),
            4000.0,
        );
        close(clock.scene_ms(4500.0), 4270.0);
        // A failure replaced mid-shake keeps its 100 ms, then the new one
        // stands still from its start.
        clock.set_alert(
            Some(Overlay::new(AlertKind::Failed, 5000.0, 5000.0)),
            5000.0,
        );
        clock.set_alert(
            Some(Overlay::new(AlertKind::Failed, 5100.0, 5000.0)),
            5100.0,
        );
        close(clock.scene_ms(5100.0), 4770.0);
        close(clock.scene_ms(5330.0), 4770.0);
        close(clock.scene_ms(5400.0), 4840.0);
    }

    #[test]
    fn a_clock_that_joins_a_shake_midway_stands_still_from_then() {
        // A scene view made 100 ms into the shake (another scene).
        let failed = Overlay::new(AlertKind::Failed, -100.0, 5000.0);
        let mut clock = SceneClock::default();
        clock.set_alert(Some(failed), 0.0);
        close(clock.scene_ms(0.0), 0.0);
        close(clock.scene_ms(130.0), 0.0);
        close(clock.scene_ms(200.0), 70.0);
    }

    #[test]
    fn wash_is_the_tile_minus_the_rails() {
        let l = layout(AlertKind::Warning, 288.0, 288.0, AlertScene::Idle, 0);
        assert_eq!(l.wash.len(), 9);
        let area: f64 = l.wash.iter().map(|r| r.w * r.h).sum();
        close(area, 288.0 * 288.0 - 4.0 * 74.88 * 6.0);
        for piece in &l.wash {
            for rail in &l.rails {
                let overlap = clip_rect(*piece, *rail);
                assert!(overlap.w * overlap.h < 1e-9);
            }
        }
    }

    #[test]
    fn clipping_keeps_convex_pieces_clockwise() {
        let r = Rect::new(0.0, 0.0, 10.0, 10.0);
        let ccw = vec![(5.0, -5.0), (5.0, 5.0), (15.0, 5.0)];
        let clipped = clip_convex(&ccw, r).unwrap();
        assert!(signed_area2(&clipped) > 0.0);
        close(signed_area2(&clipped) / 2.0, 25.0);
        assert!(clip_convex(&ccw, Rect::new(20.0, 20.0, 5.0, 5.0)).is_none());
    }

    #[test]
    fn shown_display_list_at_288() {
        let l = layout(AlertKind::Failed, 288.0, 288.0, AlertScene::Raphael, 7);
        let mut ops: Ops = Vec::new();
        l.paint_under_see_through(&mut ops);
        let under = ops.len();
        l.paint_over_see_through(&mut ops);
        let counts: Vec<(Rgb, usize)> = ops
            .iter()
            .map(|op| match op {
                Op::Polygons {
                    color, polygons, ..
                } => (*color, polygons.len()),
                other => panic!("{other:?}"),
            })
            .collect();
        assert_eq!(under, 6);
        assert_eq!(
            counts,
            [
                (Rgb::new(196, 12, 30), 9),
                (Rgb::new(255, 255, 255), 4),
                (Rgb::new(0, 0, 0), 12),
                (Rgb::new(0, 0, 0), 12),
                (Rgb::new(0, 0, 0), 12),
                (Rgb::new(255, 0, 36), 12),
                (Rgb::new(255, 255, 255), 4),
                (MODULE_FILL, 8),
                (MODULE_STROKE.0, 24),
                (MODULE_TEXT, 96),
            ]
        );
        let Op::Polygons { alpha, .. } = &ops[5] else {
            unreachable!()
        };
        assert_eq!(*alpha, 0.86);
    }

    #[test]
    fn reveal_clips_every_op_and_fades_it() {
        let shown = layout(AlertKind::Warning, 288.0, 288.0, AlertScene::Idle, 0);
        let revealing = Layout::new(
            theme(AlertKind::Warning),
            0,
            288.0,
            288.0,
            AlertScene::Idle.title_limits(288.0, 288.0),
            Rect::new(0.0, 138.24, 288.0, 11.52),
            0.7046874999999999,
            &test_title(),
            test_mono,
            TEST_MONO_MIDDLE,
        );
        let mut ops: Ops = Vec::new();
        revealing.paint_under_see_through(&mut ops);
        revealing.paint_over_see_through(&mut ops);
        // Only the wash, the outline's sides and the two middle boxes cross
        // the thin line; no label reaches it.
        let mut colors = Vec::new();
        for op in &ops {
            let Op::Polygons {
                color,
                alpha,
                polygons,
            } = op
            else {
                unreachable!()
            };
            colors.push(*color);
            for p in polygons.iter().flatten() {
                assert!(p.y >= 138.24 - 1e-4 && p.y <= 149.76 + 1e-4);
            }
            if *color == shown.theme.wash.0 {
                assert!((f64::from(*alpha) - 0.58 * 0.7046874999999999).abs() < 1e-6);
            }
        }
        assert_eq!(
            colors,
            [
                Rgb::new(255, 200, 20),
                RAIL_COLOR.0,
                MODULE_FILL,
                MODULE_STROKE.0
            ]
        );
        assert!(revealing.letter_mask().is_empty());
    }

    /// The horizontal extent of every point `frame` draws.
    fn x_extent(frame: &Frame<()>) -> (f64, f64) {
        let mut xs = Vec::new();
        for op in &frame.ops {
            if let Op::Polygons { polygons, .. } = op {
                xs.extend(polygons.iter().flatten().map(|p| f64::from(p.x)));
            }
        }
        let min = xs.iter().copied().fold(f64::INFINITY, f64::min);
        let max = xs.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        (min, max)
    }

    #[test]
    fn the_alert_band_is_bounded_to_the_scene_and_centred() {
        // A wide block (the task panel beside the composer): a quarter
        // wider than the 200 px scene, centred.
        rect_close(alert_band(600.0, 200.0), 175.0, 0.0, 250.0, 200.0);
        // Never wider than the block; a block narrower than the bound
        // keeps the band edge to edge (the sidebars' square blocks).
        rect_close(alert_band(240.0, 200.0), 0.0, 0.0, 240.0, 200.0);
        rect_close(alert_band(200.0, 200.0), 0.0, 0.0, 200.0, 200.0);
        rect_close(alert_band(200.0, 400.0), 0.0, 0.0, 200.0, 400.0);
        rect_close(alert_band(0.0, 0.0), 0.0, 0.0, 0.0, 0.0);
    }

    #[test]
    fn the_overlay_draws_only_inside_its_band_for_both_alerts() {
        for kind in [AlertKind::Failed, AlertKind::Warning] {
            let overlay = Overlay::new(kind, 0.0, 60_000.0);
            // Shown (past the shake and the reveal).
            let frame = overlay.frame::<()>(2000.0, 600.0, 200.0, AlertScene::Processing);
            assert_eq!(
                (frame.width, frame.height),
                (600.0, 200.0),
                "the block's size"
            );
            let (min, max) = x_extent(&frame);
            assert!((min - 175.0).abs() < 1e-3, "{kind:?} starts at {min}");
            assert!((max - 425.0).abs() < 1e-3, "{kind:?} ends at {max}");
            let layout = overlay
                .layout(2000.0, 600.0, 200.0, AlertScene::Processing)
                .unwrap();
            rect_close(layout.clip, 175.0, 0.0, 250.0, 200.0);
            close(layout.frame.x, 175.0 + 250.0 * FRAME_X_FACTOR);
            close(layout.frame.w, 250.0 * (1.0 - 2.0 * FRAME_X_FACTOR));
            // The same alert in a block narrower than the bound: edge to
            // edge, as before.
            let narrow = overlay.frame::<()>(2000.0, 240.0, 200.0, AlertScene::Idle);
            let (min, max) = x_extent(&narrow);
            assert!(min.abs() < 1e-3 && (max - 240.0).abs() < 1e-3);
        }
    }

    #[test]
    fn frame_is_empty_while_hidden_or_shaking() {
        let overlay = Overlay::new(AlertKind::Failed, 0.0, 5000.0);
        assert!(
            overlay
                .frame::<()>(100.0, 288.0, 288.0, AlertScene::Idle)
                .ops
                .is_empty()
        );
        assert!(
            overlay
                .frame::<()>(-1.0, 288.0, 288.0, AlertScene::Idle)
                .ops
                .is_empty()
        );
        let frame = overlay.frame::<()>(2000.0, 288.0, 288.0, AlertScene::Idle);
        assert_eq!((frame.width, frame.height), (288.0, 288.0));
        assert!(
            !frame.ops.is_empty(),
            "wash, rails, outline and boxes need no glyphs"
        );
    }
}
