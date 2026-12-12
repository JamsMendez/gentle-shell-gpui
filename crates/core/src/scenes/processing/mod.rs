//! The Processing scene, mini variant (S10): a native port of
//! `CielScenes/processing/js/` (the newer copy, thin mini bands). Entry:
//! `main.js:110 render`, constants in `config.js`.
//!
//! Mini frame, `W x H` logical pixels, in paint order:
//!
//! 1. green nebula ([`nebula`], `nebula.js`): its own canvas, centred on
//!    the frame (`W/2, H/2`), under everything;
//! 2. base disc ([`centre`], `drawMiniSceneBase` with `destination-over`,
//!    so it goes under the scene and over the nebula): solid to
//!    `0.32 * minD`, soft to `0.40 * minD`, about the scene centre;
//! 3. segmented sphere ([`sphere`], `drawSegmentedSphere`, `layers.js:1143`);
//! 4. folding bands, back pass ([`bands`], `drawAtomicOrbits`, `layers.js:1531`);
//! 5. orbit blocks ([`centre`], `drawOrbitBlocks`, `layers.js:1238`);
//! 6. octagon ([`centre`], `drawCentralOctagon`, `layers.js:1371`);
//! 7. tetrahedron ([`centre`], `drawTriangularPrism`, `layers.js:1458`);
//! 8. folding bands, front pass ([`bands`], `drawAtomicOrbitsFront`,
//!    `layers.js:1539`, `drawFoldingBandFront` `:437`);
//! 9. perspective rays ([`centre`], `drawPerspectiveRays`, `layers.js:821`);
//! 10. central core ([`centre`], `drawMiniCentralCore`, `layers.js:1568`);
//! 11. edge fade (`applyMiniEdgeFade`, folded into every op by
//!     [`FrameBuilder`], centred on the frame).
//!
//! The scene is drawn about an off-centre point ([`Layout`]: `cx = W *
//! 0.505`, `cy = H * 0.515`) with no zoom ([`MINI_SCENE_ZOOM`] is 1), so
//! scene units are final pixels; the frame centre stays the edge fade's
//! (and the nebula's) centre. Fixed pixel sizes go through `structurePx`
//! ([`Layout::structure_px`]). The clock ([`Clock`]) is Raphael's ping-pong
//! progress plus the octagon pulse.
//!
//! Each piece lives in one file: [`nebula`], [`bands`], [`sphere`],
//! [`centre`]. [`Scene`] holds the seeded data built once (the sphere's
//! pieces, the orbit blocks' phases, the rays) and assembles a frame
//! ([`Scene::frame`]) in the order above. The images every piece stamps
//! are fixed here ([`ImageId`]), and [`bake`] dispatches to each file's
//! bake function.
//!
//! Shared with Raphael (same JS): the glowing lines
//! ([`kit::glow`](crate::scenes::kit::glow), in [`Layout::glow_style`]),
//! the perspective rays and their seeds
//! ([`raphael::rays`](crate::scenes::raphael::rays)), the core spokes and
//! radius ([`raphael::central_core`](crate::scenes::raphael::central_core)),
//! the nebula density ([`kit::nebula`](crate::scenes::kit::nebula)), the
//! base disc colour
//! ([`raphael::scene_base`](crate::scenes::raphael::scene_base)) and
//! `MINI_POLYGON_STROKE_PX`
//! ([`raphael::hexadecagon`](crate::scenes::raphael::hexadecagon)).

pub mod bands;
pub mod centre;
pub mod nebula;
pub mod sphere;

use centre::Centre;
use sphere::SegmentedSphere;

use crate::scenes::kit::frame::{Rgb, ScenePoint};
use crate::scenes::kit::glow::GlowStyle;
use crate::scenes::kit::raster::Bitmap;
use crate::scenes::raphael::clock::{animation_progress, phase};

pub use crate::scenes::kit::nebula::{
    NEBULA_DPR_CAP, NEBULA_INTENSITY, NEBULA_LOOP_DURATION, NEBULA_SCALE, NEBULA_SPEED,
    NEBULA_THICKNESS, NEBULA_WARP_PERIOD, NEBULA_WARP_STRENGTH,
};
pub use crate::scenes::raphael::central_core::{
    CENTRAL_CORE_MINOR_RAY_COUNT, CENTRAL_CORE_MINOR_RAY_FACTOR,
    CENTRAL_CORE_PROMINENT_MAX_REACH_FACTOR, CENTRAL_CORE_PROMINENT_MIN_REACH_FACTOR,
    CENTRAL_CORE_PROMINENT_RAY_COUNT, CENTRAL_CORE_PROMINENT_RAY_PULSE_SPEED,
    CENTRAL_CORE_PROMINENT_SAFE_REACH, CENTRAL_CORE_RAY_INNER_RADIUS_FACTOR, CENTRAL_RAY_GLOW_BLUR,
    CENTRAL_RAY_LINE_WIDTH, CENTRAL_RAY_OPACITY,
};
pub use crate::scenes::raphael::rays::{
    FOREGROUND_INCLINED_RAY_COUNT, FOREGROUND_INCLINED_RAY_SPEED,
};

/// One draw call of a Processing frame.
pub type Op = crate::scenes::kit::frame::Op<ImageId>;
/// One Processing frame's display list, in paint order.
pub type Frame = crate::scenes::kit::frame::Frame<ImageId>;
/// Collects a Processing frame's ops; build it with [`MINI_SCENE_ZOOM`].
pub type FrameBuilder = crate::scenes::kit::frame::FrameBuilder<ImageId>;

// `config.js` (line numbers of the newer CielScenes copy). Constants equal
// to Raphael's are re-exported above from the modules that use them; the
// nebula's are `config.js:250-264`, the rays' `:216-219`, the core's
// `:150-165`.

/// `config.js:147`.
pub const TAU: f64 = std::f64::consts::TAU;
/// `config.js:36`: the octagon radius over `min(W, H)`.
pub const OCTAGON_RADIUS_FACTOR: f64 = 0.168;
/// `config.js:48`: seconds the animation runs forward before it plays back.
pub const ONE_WAY_DURATION: f64 = 60.0 * 5.0;
/// `config.js:52`: seconds of one base cycle.
pub const ANIMATION_CYCLE_DURATION: f64 = 30.0;
/// `config.js:55`: seconds between two octagon pulses.
pub const OCTAGON_PULSE_INTERVAL: f64 = 3.0;
/// `config.js:57`: seconds one octagon pulse lasts.
pub const OCTAGON_PULSE_DURATION: f64 = 1.0;
/// `config.js:63`: turns per one-way run of each band, `[outer, inner]`.
pub const FOLDING_BAND_SPEEDS: [f64; 2] = [3.0, -3.0];
/// `config.js:66`.
pub const RUBBER_BAND_DEFORM_STRENGTH: f64 = 1.0;
/// `config.js:71`: seconds of one band circuit (derived from the phase in
/// `rubberBandDeformation`, `layers.js:164`, not a clock of its own).
pub const BAND_CIRCUIT_SECONDS: f64 = 4.0;
/// `config.js:76`.
pub const BAND_TURNAROUND_FRACTION: f64 = 0.15;
/// `config.js:79`.
pub const ORBIT_BLOCK_COUNT: usize = 24;
/// `config.js:83`.
pub const ORBIT_BLOCK_SIZE_SCALE: f64 = 0.75;
/// `config.js:87`.
pub const ORBIT_BLOCK_OCTAGON_GAP: f64 = 0.02;
/// `config.js:91`.
pub const ORBIT_BLOCK_TILT_DEGREES: f64 = 25.0;
/// `config.js:94`.
pub const ORBIT_BLOCK_SPEED: f64 = 2.5;
/// `config.js:98`.
pub const TRIANGULAR_PRISM_ROTATION_SPEED: f64 = 9.6;
/// `config.js:117`.
pub const SOLID_SQUARE_SPHERE_PIECE_COUNT: usize = 20;
/// `config.js:119`.
pub const OUTLINE_RECTANGLE_SPHERE_PIECE_COUNT: usize = 10;
/// `config.js:121`.
pub const GRIDDED_RECTANGLE_SPHERE_PIECE_COUNT: usize = 10;
/// `config.js:122`.
pub const SPHERE_STYLE_COUNTS: [usize; 3] = [
    SOLID_SQUARE_SPHERE_PIECE_COUNT,
    OUTLINE_RECTANGLE_SPHERE_PIECE_COUNT,
    GRIDDED_RECTANGLE_SPHERE_PIECE_COUNT,
];
/// `config.js:126`.
pub const TOTAL_SPHERE_PIECE_COUNT: usize = SOLID_SQUARE_SPHERE_PIECE_COUNT
    + OUTLINE_RECTANGLE_SPHERE_PIECE_COUNT
    + GRIDDED_RECTANGLE_SPHERE_PIECE_COUNT;
/// `config.js:131`.
pub const SPHERE_ASSEMBLY_EXPLOSION_SPEED: f64 = 10.0;
/// `config.js:133`.
pub const SPHERE_TURNAROUND_FRACTION: f64 = 0.06;
/// `config.js:137`.
pub const SEGMENTED_SPHERE_ROTATION_SPEED: f64 = 0.7;
/// `config.js:138`.
pub const SPHERE_EXPLOSION_DISTANCE: f64 = 0.23;
/// `config.js:139`.
pub const SPHERE_ASSEMBLED_RADIUS: f64 = 0.32;
/// `config.js:141`.
pub const CAMERA_DISTANCE: f64 = 4.8;
/// `config.js:142`.
pub const CAMERA_DENOMINATOR_MIN: f64 = 1.2;
/// `config.js:143`.
pub const TETRAHEDRON_FAR_SCALE: f64 = 0.13;
/// `config.js:144`.
pub const TETRAHEDRON_NEAR_SCALE: f64 = 0.84;
/// `config.js:145`.
pub const TETRAHEDRON_CAMERA_FAR: f64 = -0.62;
/// `config.js:146`.
pub const TETRAHEDRON_CAMERA_NEAR: f64 = 0.56;
/// `config.js:160`: `'236,253,255'` (Raphael's is gold).
pub const CENTRAL_RAY_STROKE_COLOR: Rgb = Rgb::new(236, 253, 255);
/// `config.js:163`: `rgba(145,230,255,0.9)`.
pub const CENTRAL_RAY_GLOW_COLOR: (Rgb, f64) = (Rgb::new(145, 230, 255), 0.9);
/// `config.js:167`.
pub const SEGMENTED_SPHERE_GLOW_ALPHA: f64 = 0.42;
/// `config.js:168`.
pub const SEGMENTED_SPHERE_GLOW_BLUR: f64 = 6.0;
/// `config.js:169`.
pub const SOLID_SQUARE_SPHERE_ALPHA: f64 = 0.82;
/// `config.js:170`.
pub const SOLID_SQUARE_SPHERE_STROKE_ALPHA: f64 = 0.94;
/// `config.js:171`.
pub const OUTLINE_RECTANGLE_SPHERE_STROKE_ALPHA: f64 = 0.82;
/// `config.js:172`.
pub const GRIDDED_RECTANGLE_SPHERE_FILL_ALPHA: f64 = 0.46;
/// `config.js:173`.
pub const GRIDDED_RECTANGLE_SPHERE_STROKE_ALPHA: f64 = 0.80;
/// `config.js:177`.
pub const GRIDDED_RECTANGLE_VERTICAL_LINE_COUNT: usize = 12;
/// `config.js:178`.
pub const GRIDDED_RECTANGLE_HORIZONTAL_LINE_COUNT: usize = 16;
/// `config.js:179`.
pub const SEGMENTED_SPHERE_BASE_WIDTH: f64 = 0.066;
/// `config.js:180`.
pub const SOLID_SQUARE_SIZE_MULTIPLIER: f64 = 0.5;
/// `config.js:181`.
pub const SPHERE_RECTANGLE_ASPECT_RATIO: f64 = 2.2;
/// `config.js:222`.
pub const FOREGROUND_INCLINED_RAY_BATCH_SIZE: usize = 128;
/// `config.js:229`: the short side the full scene's fixed pixel sizes
/// were tuned at; the mini scales them by `min(W, H)` over it.
pub const MINI_STRUCTURE_REFERENCE_SHORT_SIDE: f64 = 1440.0;
/// `config.js:243`: the mini's band widths over the full scene's.
pub const MINI_FOLDING_BAND_WIDTH_FACTOR: f64 = 0.35;
/// `config.js:273`: stars drawn from the shared `rnd` before the orbit
/// blocks (`scene-data.js:27`), whatever `BACKGROUND_PARTICLE_COUNT` is.
pub const BASE_STAR_COUNT: usize = 1280;
/// `config.js:304`.
pub const ORBIT_BLOCK_GLOW_BLUR: f64 = 7.0;
/// `config.js:305`.
pub const ORBIT_BLOCK_GLOW_ALPHA: f64 = 0.50;

/// The mini's view zoom: `sceneViewZoom` returns 1 in the mini
/// (`main.js`), so scene units are final pixels.
pub const MINI_SCENE_ZOOM: f64 = 1.0;
/// `main.js` `render`: the scene centre is `W * 0.505`.
pub const MINI_CENTRE_X_FACTOR: f64 = 0.505;
/// `main.js` `render`: the scene centre is `H * 0.515`.
pub const MINI_CENTRE_Y_FACTOR: f64 = 0.515;

/// The mini layout of one `width x height` frame: the off-centre scene
/// centre and the short side everything is sized from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    pub width: f64,
    pub height: f64,
    /// `cx = W * 0.505`.
    pub cx: f64,
    /// `cy = H * 0.515`.
    pub cy: f64,
    /// `minD = min(W, H)`.
    pub min_d: f64,
}

impl Layout {
    /// The layout of a `width x height` frame (negative sizes count as 0,
    /// as in [`FrameBuilder::new`](crate::scenes::kit::frame::FrameBuilder::new)).
    pub fn new(width: f32, height: f32) -> Self {
        let (width, height) = (f64::from(width.max(0.0)), f64::from(height.max(0.0)));
        Self {
            width,
            height,
            cx: width * MINI_CENTRE_X_FACTOR,
            cy: height * MINI_CENTRE_Y_FACTOR,
            min_d: width.min(height),
        }
    }

    /// `(cx, cy)`: the scene centre, in scene units (= final pixels).
    pub fn centre(&self) -> ScenePoint {
        (self.cx, self.cy)
    }

    /// `miniStructureScale`: `min(W, H) / 1440`.
    pub fn structure_scale(&self) -> f64 {
        self.min_d / MINI_STRUCTURE_REFERENCE_SHORT_SIDE
    }

    /// `structurePx(px, floor)` (mini): a full-scene pixel size scaled to
    /// the mini, never under `floor`.
    pub fn structure_px(&self, px: f64, floor: f64) -> f64 {
        f64::max(floor, px * self.structure_scale())
    }

    /// Processing's glowing lines (`drawGlowSegments`, `layers.js:16`): its
    /// own colours, widths and blurs through `structurePx` (floors 0.5
    /// and 1).
    pub fn glow_style(&self) -> GlowStyle {
        GlowStyle {
            stroke: CENTRAL_RAY_STROKE_COLOR,
            glow: CENTRAL_RAY_GLOW_COLOR,
            structure_scale: Some(self.structure_scale()),
        }
    }
}

/// `octagonPulse` (`main.js`): a sine hump in `0..=1` lasting
/// [`OCTAGON_PULSE_DURATION`] every [`OCTAGON_PULSE_INTERVAL`], on raw
/// milliseconds.
pub fn octagon_pulse(ms: f64) -> f64 {
    let duration = OCTAGON_PULSE_DURATION * 1000.0;
    let elapsed = ms % (OCTAGON_PULSE_INTERVAL * 1000.0);
    if elapsed <= 0.0 || elapsed >= duration {
        return 0.0;
    }
    (std::f64::consts::PI * elapsed / duration).sin()
}

/// The clock values one frame needs (`main.js` `render`): `p =
/// animationProgress(ms)`, the same ping-pong as Raphael's
/// ([`raphael::clock`](crate::scenes::raphael::clock), equal constants),
/// `phase = p * TAU`, and the octagon pulse.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Clock {
    pub progress: f64,
    pub phase: f64,
    pub pulse: f64,
}

impl Clock {
    pub fn at(ms: f64) -> Self {
        let progress = animation_progress(ms);
        Self {
            progress,
            phase: phase(progress),
            pulse: octagon_pulse(ms),
        }
    }
}

/// A baked image a Processing [`Op::Stamp`](crate::scenes::kit::frame::Op::Stamp)
/// draws, fixed for T16-T19. Every id is size independent unless it says
/// otherwise: the stamp's `half_size` scales it. Bitmaps are straight
/// RGBA ([`Bitmap`]). The rotated glows the JS stamps as blurred sprites
/// (sphere pieces, orbit blocks, tetrahedron edges) and the octagon's
/// `shadowBlur` have no image: GPUI cannot rotate one, so they are drawn as
/// expanded fainter polygons or as glow fallback strokes
/// ([`kit::glow`](crate::scenes::kit::glow)).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ImageId {
    /// T16 ([`nebula`]): frame `step` of the green mini nebula, `side_px`
    /// pixels square, covering the frame's centred `min(W, H)` square.
    /// Pixels: the shader's mini branch (`nebula.js:113-122`) at
    /// [`Flow::at`](crate::scenes::kit::nebula::Flow::at)`(`[`step_ms`](crate::scenes::kit::nebula::step_ms)`(step))`
    /// for `gl_FragCoord` [`frag_coord`](crate::scenes::kit::nebula::frag_coord)
    /// of a `side_px` square: straight colour `mix(limeEmerald (0.42,
    /// 0.86, 0.22), emerald (0.02, 0.60, 0.25), smoothstep(0.35, 0.65,
    /// screenRadius))` in 8 bits, alpha `clamp(density * u_intensity *
    /// fade, 0, 1)` with `fade = 1 - smoothstep(0.5, 0.9, squareRadius)`.
    /// `step` from [`refresh_step`](crate::scenes::kit::nebula::refresh_step),
    /// `side_px` from [`mini_nebula_side_px`](crate::scenes::kit::nebula::mini_nebula_side_px).
    Nebula { step: u16, side_px: u16 },
    /// T19 ([`centre`]): the central core glow (`miniCentralCoreGlowGradient`,
    /// `layers.js:1554-1566`), a radial gradient of unit radius (stamped at
    /// `r * 5.1`, `layers.js:1602`), [`RADIAL_BAKE_SIDE`](crate::scenes::kit::raster::RADIAL_BAKE_SIDE)
    /// pixels square, colour and alpha per stop: `0.00 (255,255,247,1.00)`,
    /// `0.16 (255,255,242,0.98)`, `0.30 (240,255,245,0.72)`, `0.55
    /// (120,255,230,0.28)`, `1.00 (40,220,220,0)`. It ends inside the edge
    /// fade, so no fade is folded in.
    CoreGlow,
    /// T19 ([`centre`]): the hot disc's `shadowBlur` without the disc
    /// (`layers.js:1612-1628`: disc `r * 0.88` filled
    /// `rgba(255,255,245,0.96)`, shadow `rgba(255,255,245,0.80)`, blur
    /// `structurePx(20, 1)`), as Raphael's glows are baked: a disc of
    /// [`WALLPAPER_DISC_GLOW_RADIUS`](crate::scenes::raphael::frame::WALLPAPER_DISC_GLOW_RADIUS)
    /// bake pixels, opaque, blurred with sigma `blur / 2` where `blur =
    /// radius * WALLPAPER_DISC_GLOW_STEP^blur_step`, tinted `(255,255,245)`,
    /// `radius + 2 * blur + 2` pixels from the centre to each edge. The
    /// stamp carries the shadow alpha (`0.80 * 0.96`) and scales by `disc
    /// radius on screen / WALLPAPER_DISC_GLOW_RADIUS`; the disc itself is
    /// a circle op over it.
    CoreDiscGlow { blur_step: i16 },
    /// T19 ([`centre`]): the base disc (`drawMiniSceneBase(ctx, cx, cy,
    /// 0.32 * minD, 0.40 * minD)`, `main.js`, `render-loop.js:80-112`) of
    /// unit radius (its `0.40 * minD` falloff radius), centred on the
    /// scene centre, in `MINI_SCENE_BASE_RGB` with alpha `0.9` to
    /// `0.32 / 0.40` and linear to 0 at 1. Stamped first, in final pixels
    /// and unfaded: centred `(0.005 W, 0.015 H)` off the fade centre, its
    /// soft edge reaches the fade's start only where its alpha is under
    /// 0.06.
    SceneBase,
}

/// The Processing mini scene: its seeded data, built once, and the frame
/// at any time and size ([`Scene::frame`]).
#[derive(Clone, Debug, Default)]
pub struct Scene {
    sphere: SegmentedSphere,
    centre: Centre,
}

impl Scene {
    pub fn new() -> Self {
        Self::default()
    }

    /// The display list at `ms` milliseconds of scene time for a `width x
    /// height` logical-pixel frame (`main.js:110 render`, mini). The
    /// `scale_factor` sizes nothing: the nebula's buffer follows the CSS
    /// size (`NEBULA_DPR_CAP`), as Raphael's does.
    pub fn frame(&self, ms: f64, width: f32, height: f32, _scale_factor: f32) -> Frame {
        let ms = if ms.is_finite() { ms } else { 0.0 };
        let layout = Layout::new(width, height);
        let clock = Clock::at(ms);
        let mut builder = FrameBuilder::new(width, height, MINI_SCENE_ZOOM);
        // The nebula is its own canvas under the scene; the base disc is
        // drawn last with `destination-over`, so it lands under the scene
        // and over the nebula. Both in final pixels, unfaded.
        nebula::draw(&mut builder, ms);
        self.centre.draw_base(&mut builder, &layout);
        self.sphere.draw(&mut builder, &layout, clock.progress);
        // Both band passes draw the same geometry: computed once.
        let folding_bands = bands::Bands::at(layout.min_d, clock.progress);
        bands::draw_back_of(&mut builder, &layout, &folding_bands);
        self.centre
            .draw_orbit_blocks(&mut builder, &layout, clock.phase);
        self.centre
            .draw_octagon(&mut builder, &layout, clock.progress, clock.pulse);
        self.centre
            .draw_tetrahedron(&mut builder, &layout, clock.progress);
        bands::draw_front_of(&mut builder, &layout, &folding_bands);
        self.centre.draw_rays(&mut builder, &layout, clock.phase);
        self.centre.draw_core(&mut builder, &layout, clock.phase);
        builder.finish()
    }
}

/// The bitmap of `image`, as its variant documents. Pure and thread-safe:
/// the app may call it off the UI thread.
pub fn bake(image: &ImageId) -> Bitmap {
    match *image {
        ImageId::Nebula { step, side_px } => nebula::bake(step, side_px),
        ImageId::CoreGlow | ImageId::CoreDiscGlow { .. } | ImageId::SceneBase => {
            centre::bake(image)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scenes::raphael;

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-12, "{a} != {b}");
    }

    #[test]
    fn the_layout_is_off_centre_and_sized_by_the_short_side() {
        let layout = Layout::new(320.0, 200.0);
        close(layout.cx, 161.6);
        close(layout.cy, 103.0);
        assert_eq!(layout.centre(), (layout.cx, layout.cy));
        assert_eq!(layout.min_d, 200.0);
        let empty = Layout::new(-5.0, 0.0);
        assert_eq!((empty.width, empty.cx, empty.min_d), (0.0, 0.0, 0.0));
    }

    #[test]
    fn structure_px_scales_full_scene_pixels_to_the_mini_with_a_floor() {
        // `structurePx(px, floor) = max(floor, px * minD / 1440)`.
        let layout = Layout::new(288.0, 400.0);
        close(layout.structure_scale(), 0.2);
        close(layout.structure_px(20.0, 1.0), 4.0);
        close(layout.structure_px(1.45, 0.5), 0.5);
        close(layout.structure_px(0.75, 0.4), 0.4);
        close(layout.structure_px(14.0, 3.0), 3.0);
        close(Layout::new(1440.0, 2000.0).structure_px(1.7, 0.3), 1.7);
        let glow = layout.glow_style();
        assert_eq!(glow.stroke, Rgb::new(236, 253, 255));
        assert_eq!(glow.glow, (Rgb::new(145, 230, 255), 0.9));
        close(glow.line_width(CENTRAL_RAY_LINE_WIDTH), 0.5);
        close(glow.blur(CENTRAL_RAY_GLOW_BLUR), 1.2000000000000002);
    }

    #[test]
    fn the_octagon_pulses_every_three_seconds_for_one() {
        for (ms, pulse) in [
            (0.0, 0.0),
            (250.0, std::f64::consts::FRAC_1_SQRT_2),
            (500.0, 1.0),
            (1000.0, 0.0),
            (2000.0, 0.0),
            (3500.0, 1.0),
            (12345.678, 0.8847603149777433),
        ] {
            assert!((octagon_pulse(ms) - pulse).abs() < 1e-9, "{ms}");
        }
    }

    #[test]
    fn the_clock_is_raphaels_progress_with_the_octagon_pulse() {
        // `main.js` and Raphael's `main.js` share the ping-pong and its
        // constants.
        assert_eq!(ONE_WAY_DURATION, raphael::clock::ONE_WAY_DURATION);
        assert_eq!(
            ANIMATION_CYCLE_DURATION,
            raphael::clock::ANIMATION_CYCLE_DURATION
        );
        let clock = Clock::at(12345.678);
        close(clock.progress, 0.41152259999999996);
        close(clock.phase, 2.5856727538923416);
        close(clock.pulse, octagon_pulse(12345.678));
    }

    /// Each piece drawn alone, in `main.js`'s order.
    fn pieces(ms: f64, width: f32, height: f32) -> Vec<Vec<Op>> {
        let (sphere, centre) = (SegmentedSphere::new(), Centre::new());
        let layout = Layout::new(width, height);
        let clock = Clock::at(ms);
        let piece = |draw: &dyn Fn(&mut FrameBuilder)| {
            let mut builder = FrameBuilder::new(width, height, MINI_SCENE_ZOOM);
            draw(&mut builder);
            builder.finish().ops
        };
        let (p, phase) = (clock.progress, clock.phase);
        vec![
            piece(&|b| nebula::draw(b, ms)),
            piece(&|b| centre.draw_base(b, &layout)),
            piece(&|b| sphere.draw(b, &layout, p)),
            piece(&|b| bands::draw_back(b, &layout, p)),
            piece(&|b| centre.draw_orbit_blocks(b, &layout, phase)),
            piece(&|b| centre.draw_octagon(b, &layout, p, clock.pulse)),
            piece(&|b| centre.draw_tetrahedron(b, &layout, p)),
            piece(&|b| bands::draw_front(b, &layout, p)),
            piece(&|b| centre.draw_rays(b, &layout, phase)),
            piece(&|b| centre.draw_core(b, &layout, phase)),
        ]
    }

    #[test]
    fn a_frame_paints_the_pieces_in_main_js_order() {
        let scene = Scene::new();
        for (ms, width, height) in [(12_345.678, 288.0, 288.0), (500.0, 320.0, 200.0)] {
            let frame = scene.frame(ms, width, height, 1.0);
            assert_eq!((frame.width, frame.height), (width, height));
            let pieces = pieces(ms, width, height);
            assert!(pieces.iter().all(|ops| !ops.is_empty()), "{ms}");
            assert_eq!(frame.ops, pieces.concat(), "{ms} {width}x{height}");
        }
    }

    /// A stamp's index, image, centre, half size and alpha.
    type StampAt = (usize, ImageId, (f32, f32), f32, f32);

    #[test]
    fn a_frame_starts_with_the_nebula_and_the_base_and_ends_with_the_core() {
        let frame = Scene::new().frame(12_345.678, 288.0, 288.0, 2.0);
        let stamps: Vec<StampAt> = frame
            .ops
            .iter()
            .enumerate()
            .filter_map(|(at, op)| match op {
                Op::Stamp {
                    image,
                    centre,
                    half_size,
                    alpha,
                } => Some((at, *image, (centre.x, centre.y), *half_size, *alpha)),
                _ => None,
            })
            .collect();
        let last = frame.ops.len() - 1;
        // Nebula: 123 steps of 100 ms, 0.45 of 288 px, on the frame
        // centre; base disc: on the scene centre `(0.505 W, 0.515 H)`,
        // `0.40 * 288` wide. Both unfaded.
        assert_eq!(
            stamps[..2],
            [
                (
                    0,
                    ImageId::Nebula {
                        step: 123,
                        side_px: 130
                    },
                    (144.0, 144.0),
                    144.0,
                    1.0
                ),
                (1, ImageId::SceneBase, (145.44, 148.32), 115.2, 1.0),
            ]
        );
        // The core's glow and disc glow, then the disc: the last ops.
        assert_eq!(stamps.len(), 4);
        assert_eq!(
            (stamps[2].0, stamps[2].1, stamps[2].2),
            (last - 2, ImageId::CoreGlow, (145.44, 148.32))
        );
        assert_eq!(stamps[3].0, last - 1);
        assert!(matches!(stamps[3].1, ImageId::CoreDiscGlow { .. }));
        let Op::Circles { color, circles } = &frame.ops[last] else {
            panic!("{:?}", frame.ops[last]);
        };
        assert_eq!(*color, Rgb::new(255, 255, 245));
        assert_eq!(circles.len(), 1);
        assert_eq!((circles[0].centre.x, circles[0].centre.y), (145.44, 148.32));
        // About 180 ops a frame, the sphere's most of them.
        assert_eq!(frame.ops.len(), OPS_AT_12345_MS);
    }

    /// The ops of a 288 px frame at 12 345.678 ms.
    const OPS_AT_12345_MS: usize = 178;

    #[test]
    fn the_clock_runs_the_pieces_and_bad_times_draw_time_zero() {
        let scene = Scene::new();
        assert_eq!(
            scene.frame(f64::NAN, 288.0, 288.0, 1.0),
            scene.frame(0.0, 288.0, 288.0, 1.0)
        );
        assert_ne!(
            scene.frame(0.0, 288.0, 288.0, 1.0),
            scene.frame(1_000.0, 288.0, 288.0, 1.0)
        );
        // The scale factor sizes nothing.
        assert_eq!(
            scene.frame(1_000.0, 288.0, 288.0, 1.0),
            scene.frame(1_000.0, 288.0, 288.0, 2.5)
        );
        assert!(scene.frame(1_000.0, 0.0, 0.0, 1.0).ops.is_empty());
    }

    #[test]
    fn the_constants_shared_with_raphael_hold_config_js_values() {
        assert_eq!(CENTRAL_CORE_PROMINENT_RAY_COUNT, 9);
        assert_eq!(CENTRAL_CORE_MINOR_RAY_COUNT, 9);
        assert_eq!(CENTRAL_CORE_PROMINENT_RAY_PULSE_SPEED, 4.0);
        assert_eq!(CENTRAL_CORE_PROMINENT_MIN_REACH_FACTOR, 5.8);
        assert_eq!(CENTRAL_CORE_PROMINENT_MAX_REACH_FACTOR, 20.0);
        assert_eq!(CENTRAL_CORE_PROMINENT_SAFE_REACH, 0.94);
        assert_eq!(CENTRAL_CORE_RAY_INNER_RADIUS_FACTOR, 0.20);
        assert_eq!(CENTRAL_RAY_LINE_WIDTH, 1.45);
        assert_eq!(CENTRAL_RAY_OPACITY, 0.52);
        assert_eq!(CENTRAL_RAY_GLOW_BLUR, 6.0);
        assert_eq!(CENTRAL_CORE_MINOR_RAY_FACTOR, 2.15);
        assert_eq!(FOREGROUND_INCLINED_RAY_COUNT, 48);
        assert_eq!(FOREGROUND_INCLINED_RAY_SPEED, 5.0);
        assert_eq!(
            (
                NEBULA_SPEED,
                NEBULA_THICKNESS,
                NEBULA_SCALE,
                NEBULA_INTENSITY
            ),
            (16.0, 1.5, 10.0, 0.56)
        );
        assert_eq!(
            (
                NEBULA_LOOP_DURATION,
                NEBULA_DPR_CAP,
                NEBULA_WARP_STRENGTH,
                NEBULA_WARP_PERIOD
            ),
            (30.0, 0.45, 0.75, 24.0)
        );
        assert_eq!(TOTAL_SPHERE_PIECE_COUNT, 40);
    }
}
