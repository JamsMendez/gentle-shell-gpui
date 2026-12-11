//! T19 (stub): the centre of the scene, owned by this file alone: base
//! disc, orbit blocks, octagon, tetrahedron, perspective rays and cyan
//! core, plus the bakes of [`ImageId::CoreGlow`],
//! [`ImageId::CoreDiscGlow`] and [`ImageId::SceneBase`] (their specs are
//! on the variants).
//!
//! Source (`processing/js/`):
//!
//! - base disc: `main.js` `render` (`drawMiniSceneBase(ctx, cx, cy, minD *
//!   0.32, minD * 0.40)` after the scene, `destination-over`, so painted
//!   first here), `render-loop.js:80-112`, colour
//!   [`MINI_SCENE_BASE_RGB`](crate::scenes::raphael::scene_base::MINI_SCENE_BASE_RGB)
//!   / `MINI_SCENE_BASE_ALPHA`;
//! - orbit blocks: `layers.js:1202-1271` (`orbitBlockTiltShape`,
//!   `orbitBlockRadius`, `drawOrbitBlocks`; fill `rgba(255,252,238,0.70)`,
//!   glow sprite `'orbit-block'` `sprites.js:115`, blur
//!   `structurePx(ORBIT_BLOCK_GLOW_BLUR, 1)`, alpha
//!   `ORBIT_BLOCK_GLOW_ALPHA * ORBIT_BLOCK_OPACITY`); tuning
//!   `config.js:79-94`, `:304-305`. Phases: `createOrbitBlocks`
//!   (`scene-data.js:67-75`) takes ONE draw from the shared `rnd =
//!   mulberry32(0x4a77cafe)` (`math.js:27`) after it has fed, in order,
//!   `BASE_STAR_COUNT` (1280) `seededStar`s (`scene-data.js:12-27`, 8 or 9
//!   draws each: `glint` draws only when `bright`), 72 radial streaks
//!   (`:35-43`, 7 or 8 draws: `width` draws a second time only when its
//!   first draw is `>= 0.16`), 34 aurora blobs (`:47-55`, 7 draws) and
//!   180 grain specks (`:57-63`, 5 or 6 draws: `size` likewise at
//!   `>= 0.14`); replay that stream exactly and pin the offset under
//!   `node`;
//! - octagon: `layers.js:1350-1456` (`octagonMiniStrokeK` uses
//!   [`MINI_POLYGON_STROKE_PX`](crate::scenes::raphael::hexadecagon::MINI_POLYGON_STROKE_PX),
//!   `octagonVisibleOuterRadius`, `drawCentralOctagon`; the mini takes the
//!   `shadowBlur` path, `pulseBlur = (20 + pulse * 18) * miniK`: draw it
//!   as glow fallback strokes under the polyline, not as a baked image,
//!   since the octagon turns);
//! - tetrahedron: `layers.js:1273-1321` (`rotate3`, `perspectiveScale`,
//!   `project3`, `TETRAHEDRON_VERTICES`, `tetrahedronState`) and
//!   `drawTriangularPrism` `:1458` (`stampGlowLine('prism-edge', …)` as
//!   glow fallback strokes); tuning `config.js:98`, `:141-146`;
//! - rays: `drawMiniPerspectiveRays` `layers.js:788`: call
//!   [`raphael::rays::draw_perspective_rays`](crate::scenes::raphael::rays::draw_perspective_rays)
//!   with the rays of
//!   [`create_foreground_inclined_rays`](crate::scenes::raphael::rays::create_foreground_inclined_rays)`(FOREGROUND_INCLINED_RAY_COUNT)`
//!   (same seeds), `layout.centre()`,
//!   [`MINI_SCENE_ZOOM`](super::MINI_SCENE_ZOOM) and
//!   [`Layout::glow_style`](super::Layout::glow_style);
//! - core: `drawMiniCentralCore` `layers.js:1568-1629`: spokes through
//!   [`raphael::central_core::draw_central_core_spokes`](crate::scenes::raphael::central_core::draw_central_core_spokes)
//!   with `layout.centre()` and `layout.glow_style()`, then the
//!   [`ImageId::CoreGlow`] stamp (radius `r * 5.1`), the
//!   [`ImageId::CoreDiscGlow`] stamp and the disc (`r * 0.88`,
//!   `rgba(255,255,245,0.96)`), with `r = minD *
//!   normalized_central_core_radius(phase)`.
//!
//! Public API (T20 calls exactly these, in the paint order of
//! [`super`]; `clock` values from [`Clock`](super::Clock)):
//!
//! - `pub struct Centre`, `Clone + Debug`, holding the orbit-block phases
//!   and the inclined rays (built once per scene).
//! - `pub fn Centre::new() -> Self`
//! - `pub fn Centre::draw_base(&self, builder: &mut FrameBuilder, layout: &Layout)`
//! - `pub fn Centre::draw_orbit_blocks(&self, builder: &mut FrameBuilder, layout: &Layout, phase: f64)`
//! - `pub fn Centre::draw_octagon(&self, builder: &mut FrameBuilder, layout: &Layout, progress: f64, pulse: f64)`
//! - `pub fn Centre::draw_tetrahedron(&self, builder: &mut FrameBuilder, layout: &Layout, progress: f64)`
//! - `pub fn Centre::draw_rays(&self, builder: &mut FrameBuilder, layout: &Layout, phase: f64)`
//! - `pub fn Centre::draw_core(&self, builder: &mut FrameBuilder, layout: &Layout, phase: f64)`
//! - `pub fn bake(image: &ImageId) -> Bitmap`: the three centre images;
//!   [`ImageId::Nebula`] is not this file's and returns an empty bitmap.
//!
//! Native fallbacks (see the feature's design table):
//!
//! - the orbit blocks' rotated blurred-rect glow (`stampGlow('orbit-block')`)
//!   becomes two fainter polygons per block, rotated in geometry: the
//!   glow rectangle expanded by [`ORBIT_BLOCK_GLOW_SPREAD_SIGMAS`] sigmas
//!   at the shadow's mean across that band, and the rectangle itself
//!   bringing the inside up to the shadow there. The JS stamps glow, fill,
//!   glow, fill…; here every glow goes under every fill (the blocks never
//!   touch, and the glows reach under two pixels);
//! - the octagon's `shadowBlur` and the tetrahedron's `stampGlowLine`
//!   capsules become [`kit::glow`](crate::scenes::kit::glow) fallback
//!   strokes under the line; the tetrahedron's edges are batched per pass
//!   (all chroma, all glows, all strokes), where the JS interleaves glow
//!   and stroke per edge, and its `screen` is alpha-over;
//! - the core glow's per-stop colours are baked into one RGBA image,
//!   interpolated unpremultiplied as canvas gradients are.

use super::{
    BASE_STAR_COUNT, CAMERA_DENOMINATOR_MIN, CAMERA_DISTANCE, FOREGROUND_INCLINED_RAY_COUNT,
    FrameBuilder, ImageId, Layout, MINI_SCENE_ZOOM, OCTAGON_RADIUS_FACTOR, ORBIT_BLOCK_COUNT,
    ORBIT_BLOCK_GLOW_ALPHA, ORBIT_BLOCK_GLOW_BLUR, ORBIT_BLOCK_OCTAGON_GAP, ORBIT_BLOCK_SIZE_SCALE,
    ORBIT_BLOCK_SPEED, ORBIT_BLOCK_TILT_DEGREES, TAU, TETRAHEDRON_CAMERA_FAR,
    TETRAHEDRON_CAMERA_NEAR, TETRAHEDRON_FAR_SCALE, TETRAHEDRON_NEAR_SCALE,
    TRIANGULAR_PRISM_ROTATION_SPEED,
};
use crate::scenes::kit::frame::{LineCap, Rgb, SceneLine, ScenePoint};
use crate::scenes::kit::glow::{glow_fallback_strokes, line_shadow};
use crate::scenes::kit::math::{Mulberry32, clamp01, mix, pingpong01, smoothstep};
use crate::scenes::kit::raster::{Bitmap, RADIAL_BAKE_SIDE, length, radial_bake, shadow_bake};
use crate::scenes::raphael::central_core::{
    draw_central_core_spokes, gradient_alpha, normalized_central_core_radius,
};
use crate::scenes::raphael::frame::{WALLPAPER_DISC_GLOW_RADIUS, WALLPAPER_DISC_GLOW_STEP};
use crate::scenes::raphael::hexadecagon::MINI_POLYGON_STROKE_PX;
use crate::scenes::raphael::rays::{
    InclinedRay, create_foreground_inclined_rays, draw_perspective_rays,
};
use crate::scenes::raphael::scene_base::{MINI_SCENE_BASE_ALPHA, MINI_SCENE_BASE_RGB};
use crate::scenes::raphael::stars::{RND_SEED, seeded_star};

// --- Shared `rnd` stream (`scene-data.js`) ---------------------------------

/// `radialStreaks` (`scene-data.js:35`): descriptors drawn from `rnd`.
const RADIAL_STREAK_COUNT: usize = 72;
/// `aurora` (`scene-data.js:47`).
const AURORA_COUNT: usize = 34;
/// `filmGrain` (`scene-data.js:57`).
const FILM_GRAIN_COUNT: usize = 180;

/// `createOrbitBlocks(ORBIT_BLOCK_COUNT)`'s `phaseOffset`: the one draw the
/// orbit blocks take from the shared `rnd = mulberry32(0x4a77cafe)` after
/// the base stars, the radial streaks, the aurora and the film grain have
/// taken theirs, in `scene-data.js` order. Only the number of draws
/// matters, so the descriptors are not kept.
pub fn orbit_block_phase_offset() -> f64 {
    let mut rnd = Mulberry32::new(RND_SEED);
    for _ in 0..BASE_STAR_COUNT {
        seeded_star(&mut rnd);
    }
    // a, z, lane, speed; `width: rnd() < 0.16 ? 1.8 : 0.55 + rnd() * 0.85`;
    // alpha, cyan.
    for _ in 0..RADIAL_STREAK_COUNT {
        draw(&mut rnd, 4);
        if rnd.next_f64() >= 0.16 {
            rnd.next_f64();
        }
        draw(&mut rnd, 2);
    }
    // a, orbit, rx, ry, phase, green, alpha.
    for _ in 0..AURORA_COUNT {
        draw(&mut rnd, 7);
    }
    // x, y, phase; `size: rnd() < 0.14 ? 1.5 : 0.55 + rnd() * 0.7`; alpha.
    for _ in 0..FILM_GRAIN_COUNT {
        draw(&mut rnd, 3);
        if rnd.next_f64() >= 0.14 {
            rnd.next_f64();
        }
        draw(&mut rnd, 1);
    }
    (rnd.next_f64() - 0.5) * 0.10
}

fn draw(rnd: &mut Mulberry32, count: usize) {
    for _ in 0..count {
        rnd.next_f64();
    }
}

/// `orbitBlocks` (`createOrbitBlocks`): `index / count * TAU + phaseOffset`.
pub fn orbit_block_phases() -> [f64; ORBIT_BLOCK_COUNT] {
    let offset = orbit_block_phase_offset();
    std::array::from_fn(|index| index as f64 / ORBIT_BLOCK_COUNT as f64 * TAU + offset)
}

// --- Base disc (`main.js` `render`, `render-loop.js:80-112`) ---------------

/// `drawMiniSceneBase(ctx, cx, cy, minD * 0.32, minD * 0.40)`: solid radius.
pub const MINI_SCENE_BASE_SOLID_FACTOR: f64 = 0.32;
/// … and falloff radius, over `min(W, H)`.
pub const MINI_SCENE_BASE_FALLOFF_FACTOR: f64 = 0.40;

/// [`ImageId::SceneBase`]'s alpha at `t`, the distance from the centre
/// over the falloff radius (`miniSceneBaseGradient`).
pub fn scene_base_alpha(t: f64) -> f64 {
    let solid = MINI_SCENE_BASE_SOLID_FACTOR / MINI_SCENE_BASE_FALLOFF_FACTOR;
    gradient_alpha(
        &[
            (0.0, MINI_SCENE_BASE_ALPHA),
            (solid, MINI_SCENE_BASE_ALPHA),
            (1.0, 0.0),
        ],
        t,
    )
}

// --- Orbit blocks (`layers.js:1202-1271`) ----------------------------------

/// `layers.js:1208`.
pub const ORBIT_BLOCK_OPACITY: f64 = 0.70;
/// `layers.js:1210`: eye distance for the tilt's perspective, in sides.
pub const ORBIT_BLOCK_PERSPECTIVE: f64 = 2.5;
/// `MINI_ORBIT_BLOCK_RGBA` (`'255,252,238'`).
pub const ORBIT_BLOCK_RGB: Rgb = Rgb::new(255, 252, 238);
/// `GLOW_STYLES['orbit-block']` colour (`sprites.js:115`).
pub const ORBIT_BLOCK_GLOW_RGB: Rgb = Rgb::new(255, 255, 255);
/// `config.js:301`: the glow sprites' bucket base width.
pub const GLOW_BUCKET_BASE: f64 = 4.0;
/// `config.js:302`: the glow sprites' bucket ratio.
pub const GLOW_BUCKET_RATIO: f64 = 1.25;
/// Native only: how far, in sigmas of the glow's Gaussian, the outer glow
/// polygon reaches past the glow rectangle.
pub const ORBIT_BLOCK_GLOW_SPREAD_SIGMAS: f64 = 2.0;

/// `orbitBlockTiltShape`: the tilted square's sides as fractions of its
/// side (`+x` away from the centre).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OrbitBlockShape {
    pub inner_x: f64,
    pub inner_half: f64,
    pub outer_x: f64,
    pub outer_half: f64,
}

pub fn orbit_block_tilt_shape() -> OrbitBlockShape {
    let tilt = ORBIT_BLOCK_TILT_DEGREES * std::f64::consts::PI / 180.0;
    let depth = 0.5 * tilt.sin();
    let half = 0.5 * tilt.cos();
    let inner_scale = ORBIT_BLOCK_PERSPECTIVE / (ORBIT_BLOCK_PERSPECTIVE - depth);
    let outer_scale = ORBIT_BLOCK_PERSPECTIVE / (ORBIT_BLOCK_PERSPECTIVE + depth);
    OrbitBlockShape {
        inner_x: half * inner_scale,
        inner_half: 0.5 * inner_scale,
        outer_x: half * outer_scale,
        outer_half: 0.5 * outer_scale,
    }
}

/// `orbitBlockSideRatio`: the side over the orbit radius.
pub fn orbit_block_side_ratio() -> f64 {
    TAU / ORBIT_BLOCK_COUNT as f64 / 2.0 * ORBIT_BLOCK_SIZE_SCALE
}

/// `orbitBlockRadius`: the orbit radius whose squares' inner sides keep
/// `ORBIT_BLOCK_OCTAGON_GAP` clear of the octagon's visible edge.
pub fn orbit_block_radius(min_d: f64, shape: &OrbitBlockShape) -> f64 {
    let r = min_d * OCTAGON_RADIUS_FACTOR;
    let inner_edge = octagon_visible_outer_radius(r) + r * ORBIT_BLOCK_OCTAGON_GAP;
    inner_edge / (1.0 - orbit_block_side_ratio() * shape.inner_x)
}

/// `glowSprite`'s bucket width for a sprite `width` wide.
fn glow_bucket_width(base: f64, width: f64) -> f64 {
    let step = ((width / base).ln() / GLOW_BUCKET_RATIO.ln()).round();
    base * GLOW_BUCKET_RATIO.powf(step)
}

/// The two glow polygons' `(expansion, alpha)`, outer first, for a glow
/// rectangle whose shorter half side is `half` and whose shadow alpha is
/// `alpha`, blurred with `sigma`: the outer one at the shadow's mean
/// across `0..spread` past the edge, the inner one (the rectangle) laid
/// over it up to the shadow at the centre.
fn rect_glow_layers(half: f64, sigma: f64, alpha: f64) -> [(f64, f64); 2] {
    const SAMPLES: usize = 8;
    let spread = ORBIT_BLOCK_GLOW_SPREAD_SIGMAS * sigma;
    let mean = (0..SAMPLES)
        .map(|i| {
            line_shadow(
                half + spread * (i as f64 + 0.5) / SAMPLES as f64,
                half,
                sigma,
            )
        })
        .sum::<f64>()
        / SAMPLES as f64;
    let outer = (alpha * mean).clamp(0.0, 0.999);
    let centre = (alpha * line_shadow(0.0, half, sigma)).clamp(0.0, 0.999);
    let inner = (1.0 - (1.0 - centre) / (1.0 - outer)).max(0.0);
    [(spread, outer), (0.0, inner)]
}

// --- Octagon (`layers.js:1336-1456`) ---------------------------------------

/// `layers.js:1340`: stroke growth at full pulse.
pub const OCTAGON_PULSE_STROKE_GAIN: f64 = 0.72;
/// `layers.js:1342`: largest radial vertex wobble at full pulse.
pub const OCTAGON_PULSE_WOBBLE: f64 = 0.025;
/// `layers.js:1344`: chroma copies' stroke width in full-scene px.
pub const OCTAGON_CHROMA_STROKE_PX: f64 = 6.8;
/// `layers.js:1345`: chroma copies' sideways offset in full-scene px.
pub const OCTAGON_CHROMA_OFFSET_PX: f64 = 2.1;
/// The full scene's octagon stroke (`ctx.lineWidth = 5.1 * miniK * …`).
pub const OCTAGON_STROKE_PX: f64 = 5.1;
/// `rgba(40,220,255,0.20)` (offset `-x`) and `rgba(255,72,120,0.16)` (`+x`).
pub const OCTAGON_CHROMA_COLORS: [(Rgb, f64); 2] = [
    (Rgb::new(40, 220, 255), 0.20),
    (Rgb::new(255, 72, 120), 0.16),
];
/// `rgba(255,255,244,0.95)`.
pub const OCTAGON_STROKE_COLOR: (Rgb, f64) = (Rgb::new(255, 255, 244), 0.95);
/// `rgba(255,255,245,0.90)`: the stroke's `shadowColor`.
pub const OCTAGON_GLOW_COLOR: (Rgb, f64) = (Rgb::new(255, 255, 245), 0.90);

/// `octagonMiniStrokeK` (mini): `MINI_POLYGON_STROKE_PX / 5.1`.
pub fn octagon_mini_stroke_k() -> f64 {
    MINI_POLYGON_STROKE_PX / OCTAGON_STROKE_PX
}

/// `octagonVisibleOuterRadius`: the farthest the octagon's line reaches.
pub fn octagon_visible_outer_radius(r: f64) -> f64 {
    let k = octagon_mini_stroke_k();
    r * (1.0 + OCTAGON_PULSE_WOBBLE)
        + OCTAGON_CHROMA_STROKE_PX * k * (1.0 + OCTAGON_PULSE_STROKE_GAIN) / 2.0
        + OCTAGON_CHROMA_OFFSET_PX * k
}

/// The octagon's vertices in its own frame (before `rotate(rot)`), moved
/// `offset` along its `x`.
fn octagon_vertices(r: f64, progress: f64, pulse: f64, offset: f64) -> [ScenePoint; 8] {
    std::array::from_fn(|i| {
        let a = -std::f64::consts::FRAC_PI_2 + i as f64 * TAU / 8.0;
        let wobble = pulse * r * OCTAGON_PULSE_WOBBLE * (a * 3.0 + progress * TAU).sin();
        (a.cos() * (r + wobble) + offset, a.sin() * (r + wobble))
    })
}

// --- Tetrahedron (`layers.js:1273-1321`, `:1458-1498`) ---------------------

/// `TETRAHEDRON_VERTICES`.
pub const TETRAHEDRON_VERTICES: [[f64; 3]; 4] = [
    [0.00, -1.20, 0.00],
    [-1.05, 0.72, -0.78],
    [1.05, 0.72, -0.78],
    [0.00, 0.72, 1.05],
];
/// `TETRAHEDRON_EDGES`.
pub const TETRAHEDRON_EDGES: [[usize; 2]; 6] = [[0, 1], [0, 2], [0, 3], [1, 2], [2, 3], [3, 1]];
/// `rgba(40,220,255,0.22)` and `rgba(255,72,120,0.18)`: the chroma passes.
pub const TETRAHEDRON_CHROMA_COLORS: [(Rgb, f64); 2] = [
    (Rgb::new(40, 220, 255), 0.22),
    (Rgb::new(255, 72, 120), 0.18),
];
/// `rgba(255,255,244,0.88)`: the edges.
pub const TETRAHEDRON_STROKE_COLOR: (Rgb, f64) = (Rgb::new(255, 255, 244), 0.88);
/// `GLOW_LINE_STYLES['prism-edge']` (`sprites.js:194`).
pub const PRISM_EDGE_GLOW_RGB: Rgb = Rgb::new(255, 255, 245);
/// `config.js:306`: the glow lines' bucket base width.
pub const GLOW_LINE_BASE_WIDTH: f64 = 0.5;
/// `stampGlowLine('prism-edge', …, 14 / 3.2, …)`: blur per line width.
pub const PRISM_EDGE_BLUR_PER_WIDTH: f64 = 14.0 / 3.2;

/// `rotate3`: `v` turned about x, then y, then z.
pub fn rotate3(v: [f64; 3], ax: f64, ay: f64, az: f64) -> [f64; 3] {
    let [x, y, z] = v;
    let y1 = y * ax.cos() - z * ax.sin();
    let z1 = y * ax.sin() + z * ax.cos();
    let x1 = x;
    let x2 = x1 * ay.cos() + z1 * ay.sin();
    let z2 = -x1 * ay.sin() + z1 * ay.cos();
    let y2 = y1;
    let x3 = x2 * az.cos() - y2 * az.sin();
    let y3 = x2 * az.sin() + y2 * az.cos();
    [x3, y3, z2]
}

/// `perspectiveScale`.
pub fn perspective_scale(z: f64) -> f64 {
    2.7 / f64::max(CAMERA_DENOMINATOR_MIN, CAMERA_DISTANCE - z)
}

/// `tetrahedronState`: the wanted scale and the camera-space vertices.
pub fn tetrahedron_state(progress: f64, min_d: f64) -> (f64, [[f64; 3]; 4]) {
    let approach = smoothstep(0.0, 1.0, pingpong01(progress));
    let rotation_phase = progress * TAU * TRIANGULAR_PRISM_ROTATION_SPEED;
    let ax = 0.86 + rotation_phase.sin() * 0.13;
    let ay = 0.48 + rotation_phase;
    let az = -0.10 + rotation_phase.cos() * 0.10;
    let camera_travel = mix(TETRAHEDRON_CAMERA_FAR, TETRAHEDRON_CAMERA_NEAR, approach);
    let vertices = TETRAHEDRON_VERTICES.map(|v| {
        let [x, y, z] = rotate3(v, ax, ay, az);
        [x, y, z + camera_travel]
    });
    (
        min_d * mix(TETRAHEDRON_FAR_SCALE, TETRAHEDRON_NEAR_SCALE, approach),
        vertices,
    )
}

/// `drawTriangularPrism`'s projected vertices `(x, y, perspective)`: the
/// wanted scale, kept inside the frame's safe margin about the centre.
pub fn tetrahedron_points(layout: &Layout, progress: f64) -> [[f64; 3]; 4] {
    let (cx, cy) = layout.centre();
    let (desired, vertices) = tetrahedron_state(progress, layout.min_d);
    let safe_margin = f64::max(layout.structure_px(14.0, 3.0), layout.min_d * 0.035);
    let x_limit = f64::max(1.0, cx.min(layout.width - cx) - safe_margin);
    let y_limit = f64::max(1.0, cy.min(layout.height - cy) - safe_margin);
    let max_projected = |axis: usize| {
        vertices
            .iter()
            .map(|v| v[axis].abs() * perspective_scale(v[2]))
            .fold(f64::NEG_INFINITY, f64::max)
    };
    let safe = f64::min(x_limit / max_projected(0), y_limit / max_projected(1));
    let scale = desired.min(safe);
    vertices.map(|v| {
        let f = perspective_scale(v[2]);
        [cx + v[0] * scale * f, cy + v[1] * scale * f, f]
    })
}

// --- Central core (`layers.js:1545-1629`) ----------------------------------

/// `glowRadius = r * 5.1`: the core glow's radius over the core radius.
pub const CORE_GLOW_RADIUS_FACTOR: f64 = 5.1;
/// `miniCentralCoreGlowGradient`'s stops: `(offset, [r, g, b], alpha)`.
pub const CORE_GLOW_STOPS: [(f64, Rgb, f64); 5] = [
    (0.00, Rgb::new(255, 255, 247), 1.00),
    (0.16, Rgb::new(255, 255, 242), 0.98),
    (0.30, Rgb::new(240, 255, 245), 0.72),
    (0.55, Rgb::new(120, 255, 230), 0.28),
    (1.00, Rgb::new(40, 220, 220), 0.0),
];
/// The hot disc's radius over the core radius.
pub const CORE_DISC_RADIUS_FACTOR: f64 = 0.88;
/// `rgba(255,255,245,0.96)`: the hot disc.
pub const CORE_DISC_COLOR: (Rgb, f64) = (Rgb::new(255, 255, 245), 0.96);
/// `rgba(255,255,245,0.80)`: its `shadowColor`.
pub const CORE_DISC_GLOW_COLOR: (Rgb, f64) = (Rgb::new(255, 255, 245), 0.80);
/// `shadowBlur = structurePx(20, 1)`.
pub const CORE_DISC_GLOW_BLUR: f64 = 20.0;

/// The core glow's straight `[r, g, b, a]` (`0..=255` colour, `0..=1`
/// alpha) at `t`, the distance over its radius: the stops interpolated
/// unpremultiplied, clamped at the ends.
pub fn core_glow_rgba(t: f64) -> [f64; 4] {
    let rgba = |(_, c, a): (f64, Rgb, f64)| [f64::from(c.r), f64::from(c.g), f64::from(c.b), a];
    let first = CORE_GLOW_STOPS[0];
    let last = CORE_GLOW_STOPS[CORE_GLOW_STOPS.len() - 1];
    if t <= first.0 {
        return rgba(first);
    }
    if t >= last.0 {
        return rgba(last);
    }
    CORE_GLOW_STOPS
        .windows(2)
        .find(|pair| t <= pair[1].0)
        .map_or(rgba(last), |pair| {
            let (a, b) = (rgba(pair[0]), rgba(pair[1]));
            let f = (t - pair[0].0) / (pair[1].0 - pair[0].0);
            std::array::from_fn(|i| a[i] + (b[i] - a[i]) * f)
        })
}

/// How [`bake`] bakes [`ImageId::CoreDiscGlow`]: the disc's radius and
/// blur in bake pixels and the image's half side.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CoreDiscGlowBake {
    pub disc_radius: f64,
    pub blur: f64,
    pub half_size: f64,
}

pub fn core_disc_glow_bake(blur_step: i16) -> CoreDiscGlowBake {
    let disc_radius = WALLPAPER_DISC_GLOW_RADIUS;
    let blur = disc_radius * WALLPAPER_DISC_GLOW_STEP.powi(i32::from(blur_step));
    CoreDiscGlowBake {
        disc_radius,
        blur,
        half_size: disc_radius + 2.0 * blur + 2.0,
    }
}

/// The [`ImageId::CoreDiscGlow`] step of a `blur_px` shadow round a disc
/// of `disc_px`.
fn core_disc_glow_step(blur_px: f64, disc_px: f64) -> i16 {
    ((blur_px / disc_px).ln() / WALLPAPER_DISC_GLOW_STEP.ln())
        .round()
        .clamp(f64::from(i16::MIN), f64::from(i16::MAX)) as i16
}

// --- The pieces ------------------------------------------------------------

/// The centre of the Processing mini: seeded data built once per scene.
#[derive(Clone, Debug)]
pub struct Centre {
    orbit_phases: [f64; ORBIT_BLOCK_COUNT],
    rays: Vec<InclinedRay>,
}

impl Default for Centre {
    fn default() -> Self {
        Self::new()
    }
}

impl Centre {
    pub fn new() -> Self {
        Self {
            orbit_phases: orbit_block_phases(),
            rays: create_foreground_inclined_rays(FOREGROUND_INCLINED_RAY_COUNT),
        }
    }

    /// `orbitBlocks[i].phase`.
    pub fn orbit_phases(&self) -> &[f64; ORBIT_BLOCK_COUNT] {
        &self.orbit_phases
    }

    /// `drawMiniSceneBase` (`destination-over`, so painted first):
    /// [`ImageId::SceneBase`] at the scene centre, `0.40 * minD` wide, in
    /// final pixels and unfaded.
    pub fn draw_base(&self, builder: &mut FrameBuilder, layout: &Layout) {
        if layout.min_d <= 0.0 {
            return;
        }
        builder.stamp_screen(
            ImageId::SceneBase,
            layout.centre(),
            layout.min_d * MINI_SCENE_BASE_FALLOFF_FACTOR,
            1.0,
        );
    }

    /// `drawOrbitBlocks`: the glows (two polygon batches), then the 24
    /// trapezoids (one batch).
    pub fn draw_orbit_blocks(&self, builder: &mut FrameBuilder, layout: &Layout, phase: f64) {
        if layout.min_d <= 0.0 {
            return;
        }
        let (cx, cy) = layout.centre();
        let shape = orbit_block_tilt_shape();
        let radius = orbit_block_radius(layout.min_d, &shape);
        let side = radius * orbit_block_side_ratio();
        let inner_x = -shape.inner_x * side;
        let inner_half = shape.inner_half * side;
        let outer_x = shape.outer_x * side;
        let outer_half = shape.outer_half * side;
        let glow_width = outer_x - inner_x;
        let glow_height = 2.0 * inner_half;
        let glow_shift = (outer_x + inner_x) / 2.0;
        // The sprite is baked at its bucket's width and scaled to the
        // block's, blur included.
        let unit = glow_width / glow_bucket_width(GLOW_BUCKET_BASE, glow_width);
        let sigma = layout.structure_px(ORBIT_BLOCK_GLOW_BLUR, 1.0) / 2.0 * unit;
        let layers = rect_glow_layers(
            glow_width.min(glow_height) / 2.0,
            sigma,
            ORBIT_BLOCK_GLOW_ALPHA * ORBIT_BLOCK_OPACITY,
        );

        let frames: Vec<(ScenePoint, f64, f64)> = self
            .orbit_phases
            .iter()
            .map(|block| {
                let angle = block + phase * ORBIT_BLOCK_SPEED;
                let (sin, cos) = angle.sin_cos();
                ((cx + cos * radius, cy + sin * radius), cos, sin)
            })
            .collect();
        let place = |local: &[ScenePoint]| -> Vec<Vec<ScenePoint>> {
            frames
                .iter()
                .map(|&((x0, y0), cos, sin)| {
                    local
                        .iter()
                        .map(|&(x, y)| (x0 + x * cos - y * sin, y0 + x * sin + y * cos))
                        .collect()
                })
                .collect()
        };
        for (grow, alpha) in layers {
            let (hw, hh) = (glow_width / 2.0 + grow, glow_height / 2.0 + grow);
            let rect = [
                (glow_shift - hw, -hh),
                (glow_shift + hw, -hh),
                (glow_shift + hw, hh),
                (glow_shift - hw, hh),
            ];
            builder.polygons(ORBIT_BLOCK_GLOW_RGB, alpha, &place(&rect));
        }
        let trapezoid = [
            (inner_x, -inner_half),
            (outer_x, -outer_half),
            (outer_x, outer_half),
            (inner_x, inner_half),
        ];
        builder.polygons(ORBIT_BLOCK_RGB, ORBIT_BLOCK_OPACITY, &place(&trapezoid));
    }

    /// `drawCentralOctagon` (mini): the two chroma copies, the glow
    /// fallback strokes, the line.
    pub fn draw_octagon(
        &self,
        builder: &mut FrameBuilder,
        layout: &Layout,
        progress: f64,
        pulse: f64,
    ) {
        let r = layout.min_d * OCTAGON_RADIUS_FACTOR;
        if r <= 0.0 {
            return;
        }
        let (cx, cy) = layout.centre();
        let rot = progress * TAU * 0.18;
        let (sin, cos) = rot.sin_cos();
        let placed = |offset: f64| -> Vec<ScenePoint> {
            octagon_vertices(r, progress, pulse, offset)
                .iter()
                .map(|&(x, y)| (cx + x * cos - y * sin, cy + x * sin + y * cos))
                .collect()
        };
        let pulse_stroke = 1.0 + pulse * OCTAGON_PULSE_STROKE_GAIN;
        let k = octagon_mini_stroke_k();
        let offset = OCTAGON_CHROMA_OFFSET_PX * k;
        for ((color, alpha), offset) in OCTAGON_CHROMA_COLORS.into_iter().zip([-offset, offset]) {
            let width = OCTAGON_CHROMA_STROKE_PX * k * pulse_stroke;
            builder.polyline(color, alpha, width, true, &placed(offset));
        }
        let line = placed(0.0);
        let width = OCTAGON_STROKE_PX * k * pulse_stroke;
        let blur = (20.0 + pulse * 18.0) * k;
        let (stroke, stroke_alpha) = OCTAGON_STROKE_COLOR;
        let (glow, glow_alpha) = OCTAGON_GLOW_COLOR;
        let zoom = builder.zoom();
        for (glow_width, alpha) in
            glow_fallback_strokes(width * zoom, blur, stroke_alpha * glow_alpha)
        {
            builder.polyline(glow, alpha, glow_width / zoom, true, &line);
        }
        builder.polyline(stroke, stroke_alpha, width, true, &line);
    }

    /// `drawTriangularPrism`: the two chroma passes, the edges' glow
    /// fallback strokes (`stampGlowLine`), the edges.
    pub fn draw_tetrahedron(&self, builder: &mut FrameBuilder, layout: &Layout, progress: f64) {
        if layout.min_d <= 0.0 {
            return;
        }
        let pts = tetrahedron_points(layout, progress);
        let edge = |[a, b]: [usize; 2], (dx, dy): (f64, f64), alpha: f64| SceneLine {
            from: (pts[a][0] + dx, pts[a][1] + dy),
            to: (pts[b][0] + dx, pts[b][1] + dy),
            alpha,
        };
        let (off_x, off_y) = (layout.structure_px(1.7, 0.3), layout.structure_px(0.6, 0.1));
        let chroma_width = layout.structure_px(3.8, 0.5);
        for ((color, alpha), offset) in TETRAHEDRON_CHROMA_COLORS
            .into_iter()
            .zip([(-off_x, off_y), (off_x, -off_y)])
        {
            let lines = TETRAHEDRON_EDGES.map(|e| edge(e, offset, alpha));
            builder.segments(color, chroma_width, LineCap::Round, &lines);
        }

        let line_width = layout.structure_px(3.2, 0.5);
        let edge_alpha = TETRAHEDRON_EDGES.map(|[a, b]| {
            let depth_alpha = clamp01((pts[a][2] + pts[b][2]) * 0.46);
            0.54 + depth_alpha * 0.40
        });
        // `glowLineSprite`: the capsule is baked at its bucket's width, and
        // that width (not the line's) is drawn.
        let glow_width = glow_bucket_width(GLOW_LINE_BASE_WIDTH, line_width);
        let glow_blur = glow_width * PRISM_EDGE_BLUR_PER_WIDTH;
        let (stroke, stroke_alpha) = TETRAHEDRON_STROKE_COLOR;
        let zoom = builder.zoom();
        let glows = edge_alpha.map(|alpha| {
            glow_fallback_strokes(glow_width * zoom, glow_blur, 0.68 * stroke_alpha * alpha)
        });
        for layer in 0..glows[0].len() {
            let lines: Vec<SceneLine> = TETRAHEDRON_EDGES
                .iter()
                .zip(&glows)
                .map(|(&e, strokes)| edge(e, (0.0, 0.0), strokes[layer].1))
                .collect();
            builder.segments(
                PRISM_EDGE_GLOW_RGB,
                glows[0][layer].0 / zoom,
                LineCap::Round,
                &lines,
            );
        }
        let lines: Vec<SceneLine> = TETRAHEDRON_EDGES
            .iter()
            .zip(edge_alpha)
            .map(|(&e, alpha)| edge(e, (0.0, 0.0), stroke_alpha * alpha))
            .collect();
        builder.segments(stroke, line_width, LineCap::Round, &lines);
    }

    /// `drawMiniPerspectiveRays`: Raphael's 48 rays about the scene centre,
    /// at the mini's zoom (1), in Processing's glow style.
    pub fn draw_rays(&self, builder: &mut FrameBuilder, layout: &Layout, phase: f64) {
        draw_perspective_rays(
            builder,
            &self.rays,
            phase,
            layout.centre(),
            MINI_SCENE_ZOOM,
            &layout.glow_style(),
        );
    }

    /// `drawMiniCentralCore`: the 9 + 9 spokes, the cyan glow
    /// ([`ImageId::CoreGlow`], radius `r * 5.1`), the hot disc's shadow
    /// ([`ImageId::CoreDiscGlow`]) and the disc.
    pub fn draw_core(&self, builder: &mut FrameBuilder, layout: &Layout, phase: f64) {
        if layout.min_d <= 0.0 {
            return;
        }
        let centre = layout.centre();
        draw_central_core_spokes(builder, centre, phase, &layout.glow_style());
        let r = layout.min_d * normalized_central_core_radius(phase);
        let zoom = builder.zoom();
        builder.stamp(
            ImageId::CoreGlow,
            centre,
            r * CORE_GLOW_RADIUS_FACTOR * zoom,
            1.0,
        );
        let disc = r * CORE_DISC_RADIUS_FACTOR;
        let disc_px = disc * zoom;
        // `shadowBlur` is not zoomed.
        let blur_step = core_disc_glow_step(layout.structure_px(CORE_DISC_GLOW_BLUR, 1.0), disc_px);
        let spec = core_disc_glow_bake(blur_step);
        let (disc_color, disc_alpha) = CORE_DISC_COLOR;
        builder.stamp(
            ImageId::CoreDiscGlow { blur_step },
            centre,
            spec.half_size * disc_px / spec.disc_radius,
            CORE_DISC_GLOW_COLOR.1 * disc_alpha,
        );
        builder.circles(disc_color, &[(centre, disc, disc_alpha)]);
    }
}

/// Bakes the centre's images as their [`ImageId`] variants document;
/// [`ImageId::Nebula`] is not this file's (an empty bitmap).
pub fn bake(image: &ImageId) -> Bitmap {
    match *image {
        ImageId::CoreGlow => core_glow_image(),
        ImageId::CoreDiscGlow { blur_step } => {
            let spec = core_disc_glow_bake(blur_step);
            shadow_bake(
                spec.half_size,
                spec.blur,
                CORE_DISC_GLOW_COLOR.0,
                |grid, x, y| ((spec.disc_radius - length(x, y)) * grid.scale + 0.5).clamp(0.0, 1.0),
            )
        }
        ImageId::SceneBase => radial_bake(MINI_SCENE_BASE_RGB, scene_base_alpha),
        ImageId::Nebula { .. } => Bitmap::default(),
    }
}

/// [`ImageId::CoreGlow`]: [`core_glow_rgba`] at every pixel centre of a
/// [`RADIAL_BAKE_SIDE`] square, unit radius.
fn core_glow_image() -> Bitmap {
    let side = RADIAL_BAKE_SIDE;
    let half = f64::from(side) / 2.0;
    let mut rgba = Vec::with_capacity(4 * side as usize * side as usize);
    for y in 0..side {
        for x in 0..side {
            let t = length(f64::from(x) + 0.5 - half, f64::from(y) + 0.5 - half) / half;
            let [r, g, b, a] = core_glow_rgba(t);
            rgba.extend_from_slice(&[
                r.round() as u8,
                g.round() as u8,
                b.round() as u8,
                (a.clamp(0.0, 1.0) * 255.0).round() as u8,
            ]);
        }
    }
    Bitmap {
        width: side,
        height: side,
        rgba,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scenes::kit::frame::{Op as KitOp, Point};
    use crate::scenes::kit::glow::GLOW_FALLBACK_LAYERS;
    use crate::scenes::processing::Op;

    // `main.js` clock at ms = 12345.678 (`animationProgress`, `octagonPulse`).
    const PROGRESS: f64 = 0.41152259999999996;
    const PHASE: f64 = 2.5856727538923416;
    const PULSE: f64 = 0.8847603149777433;

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-9, "{a} != {b}");
    }

    fn near(a: Point, (x, y): (f64, f64)) {
        assert!(
            (f64::from(a.x) - x).abs() < 1e-3 && (f64::from(a.y) - y).abs() < 1e-3,
            "{a:?} != ({x}, {y})"
        );
    }

    fn near32(a: f32, b: f64) {
        assert!((f64::from(a) - b).abs() < 1e-5, "{a} != {b}");
    }

    fn ops(width: f32, height: f32, draw: impl Fn(&Centre, &mut FrameBuilder, &Layout)) -> Vec<Op> {
        let mut builder = FrameBuilder::new(width, height, MINI_SCENE_ZOOM);
        draw(&Centre::new(), &mut builder, &Layout::new(width, height));
        builder.finish().ops
    }

    #[test]
    fn the_orbit_blocks_replay_the_shared_stream() {
        // `createOrbitBlocks(24)` after 1280 stars, 72 streaks, 34 aurora
        // blobs and 180 grain specks, under node.
        assert_eq!(orbit_block_phase_offset(), 0.011940865917131305);
        let phases = Centre::new().orbit_phases;
        assert_eq!(phases[0], 0.011940865917131305);
        assert_eq!(phases[1], 0.2737402537162807);
        assert_eq!(phases[12], 3.1535335195069245);
        assert_eq!(phases[23], 6.033326785297568);
    }

    #[test]
    fn orbit_blocks_match_draw_orbit_blocks() {
        let shape = orbit_block_tilt_shape();
        close(shape.inner_x, 0.4949924645029186);
        close(shape.inner_half, 0.5461637553853455);
        close(shape.outer_x, 0.4178368010113802);
        close(shape.outer_half, 0.46103189996588145);
        close(
            octagon_visible_outer_radius(288.0 * 0.168),
            50.76242352941176,
        );
        close(orbit_block_radius(288.0, &shape), 54.372370842284866);
        close(
            orbit_block_radius(288.0, &shape) * orbit_block_side_ratio(),
            5.337995024886938,
        );

        let ops = ops(288.0, 288.0, |c, b, l| c.draw_orbit_blocks(b, l, PHASE));
        assert_eq!(ops.len(), 3);
        for op in &ops[..2] {
            let KitOp::Polygons {
                color,
                alpha,
                polygons,
            } = op
            else {
                panic!("{op:?}");
            };
            assert_eq!(*color, ORBIT_BLOCK_GLOW_RGB);
            assert!(*alpha > 0.0 && *alpha < 0.35, "{alpha}");
            assert_eq!(polygons.len(), 24);
        }
        let KitOp::Polygons {
            color,
            alpha,
            polygons,
        } = &ops[2]
        else {
            panic!("{:?}", ops[2]);
        };
        assert_eq!(*color, Rgb::new(255, 252, 238));
        near32(*alpha, 0.7);
        assert_eq!(polygons.len(), 24);
        for (point, expected) in polygons[0].iter().zip([
            (196.76927398204552, 155.37754305479297),
            (201.4644064007908, 156.75784481709047),
            (200.52065441156248, 161.58849076995168),
            (195.65125344891652, 161.10019204013855),
        ]) {
            near(*point, expected);
        }
        near(polygons[23][0], (196.84689793813675, 141.8520694289329));
        near(polygons[23][2], (202.0779647360616, 146.88045553215193));
    }

    #[test]
    fn the_octagon_matches_draw_central_octagon() {
        let ops = ops(288.0, 288.0, |c, b, l| {
            c.draw_octagon(b, l, PROGRESS, PULSE)
        });
        assert_eq!(ops.len(), 2 + GLOW_FALLBACK_LAYERS.len() + 1);
        let polyline = |op: &Op| match op {
            KitOp::Polyline {
                color,
                alpha,
                width,
                closed,
                points,
            } => {
                assert!(*closed);
                assert_eq!(points.len(), 8);
                (*color, *alpha, *width, points.clone())
            }
            other => panic!("{other:?}"),
        };
        let (color, alpha, width, points) = polyline(&ops[0]);
        assert_eq!(color, Rgb::new(40, 220, 255));
        near32(alpha, 0.20);
        near32(width, 1.637027426783975);
        near(points[0], (166.47074246979156, 105.75623405466064));
        let (color, alpha, _, points) = polyline(&ops[1]);
        assert_eq!(color, Rgb::new(255, 72, 120));
        near32(alpha, 0.16);
        near(points[0], (167.02269205233523, 106.03343352724897));
        // `shadowBlur` 5.283189069058733 with `rgba(255,255,245,0.90)`.
        let glow = glow_fallback_strokes(1.2277705700879813, 5.283189069058733, 0.95 * 0.90);
        for (op, (glow_width, glow_alpha)) in ops[2..6].iter().zip(glow) {
            let (color, alpha, width, _) = polyline(op);
            assert_eq!(color, Rgb::new(255, 255, 245));
            near32(alpha, glow_alpha);
            near32(width, glow_width);
        }
        let (color, alpha, width, points) = polyline(&ops[6]);
        assert_eq!(color, Rgb::new(255, 255, 244));
        near32(alpha, 0.95);
        near32(width, 1.2277705700879813);
        near(points[0], (166.7467172610634, 105.8948337909548));
        near(points[3], (160.3311321130388, 193.2589014744322));
        near(points[7], (129.8932616441062, 101.40259050280392));
    }

    fn segments(op: &Op) -> (Rgb, f32, &[crate::scenes::kit::frame::Segment]) {
        match op {
            KitOp::Segments {
                color,
                width,
                segments,
            } => (*color, *width, segments),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn the_tetrahedron_matches_draw_triangular_prism() {
        let ops = ops(288.0, 288.0, |c, b, l| c.draw_tetrahedron(b, l, PROGRESS));
        assert_eq!(ops.len(), 2 + GLOW_FALLBACK_LAYERS.len() + 1);
        let (color, width, lines) = segments(&ops[0]);
        assert_eq!(color, Rgb::new(40, 220, 255));
        near32(width, 0.76);
        assert_eq!(lines.len(), 6);
        near(lines[0].from, (137.1775176768916, 105.86069683485593));
        near(lines[0].to, (79.8603082949502, 215.93843150943536));
        near32(lines[0].alpha, 0.22);
        let (color, _, lines) = segments(&ops[1]);
        assert_eq!(color, Rgb::new(255, 72, 120));
        near(lines[0].from, (137.8575176768916, 105.62069683485592));
        near(lines[5].from, (162.67707761813594, 125.68714820828997));
        // `stampGlowLine`: bucket width 0.625, blur 0.625 * 14 / 3.2, alpha
        // 0.68 * 0.88 * edgeAlpha.
        let glow = glow_fallback_strokes(0.625, 0.625 * 14.0 / 3.2, 0.43572214502289036);
        for (op, (glow_width, glow_alpha)) in ops[2..6].iter().zip(glow) {
            let (color, width, lines) = segments(op);
            assert_eq!(color, Rgb::new(255, 255, 245));
            near32(width, glow_width);
            near32(lines[0].alpha, glow_alpha);
        }
        let (color, width, lines) = segments(&ops[6]);
        assert_eq!(color, Rgb::new(255, 255, 244));
        near32(width, 0.6400000000000001);
        near(lines[0].from, (137.5175176768916, 105.74069683485592));
        near(lines[0].to, (80.2003082949502, 215.81843150943536));
        near32(lines[0].alpha, 0.88 * 0.7281452958270226);
        assert!(lines.iter().all(|l| l.round_from && l.round_to));
    }

    #[test]
    fn the_tetrahedron_keeps_inside_the_safe_margin() {
        // 320 x 200 at ms = 30000 (progress 1): the wanted scale (168) is
        // cut so the lowest vertex stops at H - 7.
        let (desired, vertices) = tetrahedron_state(1.0, 200.0);
        close(desired, 168.0);
        close(vertices[0][0], 0.5927042924038274);
        close(vertices[3][2], 0.0013992281994362754);
        let pts = tetrahedron_points(&Layout::new(320.0, 200.0), 1.0);
        close(pts[0][0], 202.04064309139017);
        close(pts[0][1], 36.640797246506665);
        close(pts[1][0], 196.87302396555384);
        close(pts[1][1], 151.61036722740693);
        close(pts[2][0], 143.04654244391847);
        close(pts[2][1], 193.0);
        let (_, vertices) = tetrahedron_state(PROGRESS, 288.0);
        close(vertices[1][1], 1.0664289378708294);
    }

    #[test]
    fn the_rays_are_raphaels_about_the_scene_centre_in_cyan() {
        let ops = ops(288.0, 288.0, |c, b, l| c.draw_rays(b, l, PHASE));
        assert_eq!(ops.len(), GLOW_FALLBACK_LAYERS.len() + 1);
        let (color, width, lines) = segments(&ops[4]);
        assert_eq!(color, Rgb::new(236, 253, 255));
        near32(width, 0.5);
        near(lines[0].from, (146.0456099705184, 150.30974025738712));
        near32(lines[0].alpha, 0.52);
        let (color, _, _) = segments(&ops[0]);
        assert_eq!(color, Rgb::new(145, 230, 255));
    }

    #[test]
    fn the_core_matches_draw_mini_central_core() {
        let ops = ops(288.0, 288.0, |c, b, l| c.draw_core(b, l, PHASE));
        let layers = GLOW_FALLBACK_LAYERS.len();
        assert_eq!(ops.len(), 2 * (layers + 1) + 3);
        let (color, width, lines) = segments(&ops[layers]);
        assert_eq!(color, Rgb::new(236, 253, 255));
        near32(width, 0.5);
        near(lines[0].from, (147.97102957954334, 148.37343543029567));
        near(lines[0].to, (237.3191251944318, 150.25976420885596));
        let (_, _, minor) = segments(&ops[2 * layers + 1]);
        near(minor[0].from, (147.83013579062788, 149.1543961769411));
        near(minor[0].to, (171.13395974924964, 157.28975890211703));
        let centre = Point {
            x: 145.44,
            y: 148.32,
        };
        let KitOp::Stamp {
            image,
            centre: at,
            half_size,
            alpha,
        } = ops[2 * layers + 2]
        else {
            panic!("{:?}", ops[2 * layers + 2]);
        };
        assert_eq!((image, at), (ImageId::CoreGlow, centre));
        near32(half_size, 64.55563640803736);
        near32(alpha, 1.0);
        let disc = 11.139011772367233;
        // `structurePx(20, 1)` = 4 px round an 11.14 px disc: 1.03^-35.
        let KitOp::Stamp {
            image,
            centre: at,
            half_size,
            alpha,
        } = ops[2 * layers + 3]
        else {
            panic!("{:?}", ops[2 * layers + 3]);
        };
        assert_eq!(
            (image, at),
            (ImageId::CoreDiscGlow { blur_step: -35 }, centre)
        );
        let spec = core_disc_glow_bake(-35);
        near32(half_size, spec.half_size * disc / 64.0);
        near32(alpha, 0.80 * 0.96);
        let KitOp::Circles { color, circles } = &ops[2 * layers + 4] else {
            panic!("{:?}", ops[2 * layers + 4]);
        };
        assert_eq!(*color, Rgb::new(255, 255, 245));
        assert_eq!(circles[0].centre, centre);
        near32(circles[0].radius, disc);
        near32(circles[0].alpha, 0.96);
    }

    #[test]
    fn the_base_is_stamped_first_about_the_scene_centre() {
        for (width, height, centre, half) in [
            (288.0, 288.0, (145.44, 148.32), 115.2),
            (320.0, 200.0, (161.6, 103.0), 80.0),
        ] {
            let ops = ops(width, height, |c, b, l| c.draw_base(b, l));
            let [
                KitOp::Stamp {
                    image,
                    centre: at,
                    half_size,
                    alpha,
                },
            ] = ops.as_slice()
            else {
                panic!("{ops:?}");
            };
            assert_eq!(*image, ImageId::SceneBase);
            near(*at, centre);
            near32(*half_size, half);
            assert_eq!(*alpha, 1.0);
        }
        assert!(ops(0.0, 0.0, |c, b, l| c.draw_base(b, l)).is_empty());
    }

    #[test]
    fn nothing_is_drawn_on_an_empty_frame() {
        let all = |c: &Centre, b: &mut FrameBuilder, l: &Layout| {
            c.draw_orbit_blocks(b, l, PHASE);
            c.draw_octagon(b, l, PROGRESS, PULSE);
            c.draw_tetrahedron(b, l, PROGRESS);
            c.draw_rays(b, l, PHASE);
            c.draw_core(b, l, PHASE);
        };
        assert!(ops(0.0, 0.0, all).is_empty());
    }

    #[test]
    fn the_core_glow_bake_follows_its_coloured_stops() {
        assert_eq!(core_glow_rgba(0.0), [255.0, 255.0, 247.0, 1.0]);
        let mid = core_glow_rgba(0.425);
        for (a, b) in mid.iter().zip([180.0, 255.0, 237.5, 0.5]) {
            close(*a, b);
        }
        assert_eq!(core_glow_rgba(1.5), [40.0, 220.0, 220.0, 0.0]);
        let bitmap = bake(&ImageId::CoreGlow);
        assert_eq!((bitmap.width, bitmap.height), (256, 256));
        assert_eq!(bitmap.pixel(128, 128), [255, 255, 247, 255]);
        assert_eq!(bitmap.pixel(0, 0)[3], 0);
        // t = 0.55 is 70.4 pixels out: about the 0.55 stop.
        let [r, g, b, a] = bitmap.pixel(128 + 70, 128);
        assert!(
            (115..=125).contains(&r) && g == 255 && (229..=231).contains(&b),
            "{r} {g} {b}"
        );
        assert!((70..=73).contains(&a), "{a}");
    }

    #[test]
    fn the_base_bake_is_solid_to_0_32_then_soft_to_0_40() {
        close(scene_base_alpha(0.0), 0.9);
        close(scene_base_alpha(0.8), 0.9);
        close(scene_base_alpha(0.9), 0.45);
        close(scene_base_alpha(1.0), 0.0);
        let bitmap = bake(&ImageId::SceneBase);
        assert_eq!(bitmap.width, 256);
        assert_eq!(bitmap.pixel(128, 128), [1, 4, 10, 230]);
        assert_eq!(bitmap.pixel(0, 128)[3], 4, "t = 0.996");
        assert_eq!(bitmap.pixel(0, 0)[3], 0);
    }

    #[test]
    fn the_disc_glow_bake_is_the_blurred_disc() {
        let spec = core_disc_glow_bake(-35);
        close(spec.disc_radius, 64.0);
        close(spec.blur, 64.0 * 1.03_f64.powi(-35));
        let bitmap = bake(&ImageId::CoreDiscGlow { blur_step: -35 });
        let side = (2.0 * spec.half_size).ceil() as u32;
        assert_eq!((bitmap.width, bitmap.height), (side, side));
        let c = side / 2;
        assert_eq!(bitmap.pixel(c, c), [255, 255, 245, 255]);
        // Half the light at the disc's edge, none in the corner.
        let edge = bitmap.pixel(c + 64, c)[3];
        assert!((110..=145).contains(&edge), "{edge}");
        assert_eq!(bitmap.pixel(0, 0)[3], 0);
        assert!(
            bake(&ImageId::Nebula {
                step: 0,
                side_px: 8
            })
            .rgba
            .is_empty()
        );
    }
}
