//! The golden hexadecagon: `coreRadius` (mini branch), `wallpaperCoreRadius`,
//! the vertices and the pulse radius (`hexadecagon.js`), and `drawGoldenHexadecagon`
//! (`layers.js`): two chromatic offset copies, the glow, and the white-hot
//! core stroke, rotating with the clock and breathing with the pulse.

use super::frame::{
    FrameBuilder, ImageId, Rgb, ScenePoint, WALLPAPER_DISC_GLOW_RADIUS, WALLPAPER_DISC_GLOW_STEP,
    WALLPAPER_PULSE_GLOW_LEVELS,
};
use super::{GLYPH_RING_BLUE_OUTER_FACTOR, MINI_RING_RADIUS_FRACTION, MINI_SCENE_ZOOM, TAU};

pub const HEXADECAGON_SIDES: usize = 16;
pub const HEXADECAGON_PULSE_STROKE_FACTOR: f64 = 1.35;
pub const HEXADECAGON_PULSE_BLUR_BASE: f64 = 26.0;
pub const HEXADECAGON_PULSE_BLUR_RANGE: f64 = 30.0;
pub const HEXADECAGON_STROKE_WIDTH_FACTOR: f64 = 0.012;
pub const HEXADECAGON_CHROMATIC_OFFSET_FACTOR: f64 = 0.005;
pub const HEXADECAGON_PULSE_RADIUS_SCALE: f64 = 0.018;
/// `rgba(255,250,232,0.98)`.
pub const HEXADECAGON_RING_CORE_COLOR: (Rgb, f64) = (Rgb::new(255, 250, 232), 0.98);
/// `rgba(255,196,64,0.95)`: the core stroke's `shadowColor`.
pub const HEXADECAGON_RING_GLOW_COLOR: (Rgb, f64) = (Rgb::new(255, 196, 64), 0.95);
/// `rgba(255,214,110,0.24)` (offset `-x`) and `rgba(255,140,20,0.20)` (`+x`).
pub const HEXADECAGON_CHROMATIC_COLORS: [(Rgb, f64); 2] = [
    (Rgb::new(255, 214, 110), 0.24),
    (Rgb::new(255, 140, 20), 0.20),
];
/// The wallpaper's margin between the blue ring and the short side's edge.
pub const GLYPH_SYSTEM_OUTER_MARGIN_PX: f64 = 50.0;
/// The wallpaper's core radius over the short side when the margin leaves
/// no room.
pub const HEXADECAGON_FALLBACK_RADIUS_FACTOR: f64 = 0.168;
/// `render-loop.js`: the mini main ring's device width in the 288 px window.
pub const MINI_POLYGON_STROKE_PX: f64 = 0.75;

/// `coreRadius` (mini): the hexadecagon radius in scene units, chosen so the
/// blue ring's outer edge, magnified by the zoom, is
/// `MINI_RING_RADIUS_FRACTION` of the short side.
pub fn core_radius(min_d: f64) -> f64 {
    min_d * MINI_RING_RADIUS_FRACTION / (GLYPH_RING_BLUE_OUTER_FACTOR * MINI_SCENE_ZOOM)
}

/// `hexadecagonPulseRadius`: every vertex's radius at `pulse`.
pub fn hexadecagon_pulse_radius(r: f64, pulse: f64) -> f64 {
    r * (1.0 + pulse * HEXADECAGON_PULSE_RADIUS_SCALE)
}

/// `hexadecagonVertices`: the regular 16-gon around the origin, first vertex
/// straight up.
pub fn hexadecagon_vertices(r: f64, pulse: f64) -> [ScenePoint; HEXADECAGON_SIDES] {
    let radius = hexadecagon_pulse_radius(r, pulse);
    std::array::from_fn(|index| {
        let angle = -std::f64::consts::FRAC_PI_2 + index as f64 * TAU / HEXADECAGON_SIDES as f64;
        (angle.cos() * radius, angle.sin() * radius)
    })
}

/// `wallpaperCoreRadius`: the full wallpaper's hexadecagon radius; the mini
/// glyph-ring metrics scale against its value at a 1080 px short side.
pub fn wallpaper_core_radius(min_d: f64) -> f64 {
    let margin_based = (min_d / 2.0 - GLYPH_SYSTEM_OUTER_MARGIN_PX) / GLYPH_RING_BLUE_OUTER_FACTOR;
    if margin_based > 0.0 {
        return margin_based;
    }
    min_d * HEXADECAGON_FALLBACK_RADIUS_FACTOR
}

/// `miniStrokeK`: keeps the main ring at `MINI_POLYGON_STROKE_PX` in the
/// 288 px mini.
pub fn mini_stroke_k() -> f64 {
    MINI_POLYGON_STROKE_PX
        / (core_radius(288.0) * HEXADECAGON_STROKE_WIDTH_FACTOR * 1.3 * MINI_SCENE_ZOOM)
}

/// The chromatic copies' stroke width for core radius `r` at `pulse`; the
/// core stroke is 1.3 times it.
fn chromatic_stroke_width(r: f64, pulse: f64) -> f64 {
    let pulse_stroke = 1.0 + pulse * HEXADECAGON_PULSE_STROKE_FACTOR;
    r * HEXADECAGON_STROKE_WIDTH_FACTOR * pulse_stroke * mini_stroke_k()
}

/// The core stroke's `shadowBlur` at `pulse` (`pulseBlur`).
fn pulse_blur(pulse: f64) -> f64 {
    HEXADECAGON_PULSE_BLUR_BASE + pulse * HEXADECAGON_PULSE_BLUR_RANGE
}

/// How [`raster::bake`](super::raster::bake) bakes [`ImageId::HexadecagonGlow`], in bake pixels around the image
/// centre. The image holds only the canvas shadow (Gaussian, sigma =
/// `blur / 2`) of a closed regular 16-gon of `vertex_radius` (first vertex
/// straight up) stroked opaque with `line_width`, round joins, tinted
/// `color` at full alpha; it is `2 * half_size` pixels square. The stamp
/// carries the shadow alpha and scales the image by
/// `core radius on screen / core_radius`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HexadecagonGlowBake {
    pub core_radius: f64,
    pub vertex_radius: f64,
    pub line_width: f64,
    pub blur: f64,
    pub half_size: f64,
    pub color: Rgb,
}

/// The bake of the glow at pulse `level / WALLPAPER_PULSE_GLOW_LEVELS` and
/// `blur = core_radius * WALLPAPER_DISC_GLOW_STEP^blur_step`.
pub fn hexadecagon_glow_bake(level: u8, blur_step: i16) -> HexadecagonGlowBake {
    let pulse = f64::from(level) / f64::from(WALLPAPER_PULSE_GLOW_LEVELS);
    let core_radius = WALLPAPER_DISC_GLOW_RADIUS;
    let vertex_radius = hexadecagon_pulse_radius(core_radius, pulse);
    let line_width = chromatic_stroke_width(core_radius, pulse) * 1.3;
    let blur = core_radius * WALLPAPER_DISC_GLOW_STEP.powi(i32::from(blur_step));
    HexadecagonGlowBake {
        core_radius,
        vertex_radius,
        line_width,
        blur,
        // `miniHexadecagonGlowLayer`'s layer: the shape plus 2 blurs and 2 px.
        half_size: vertex_radius + line_width + 2.0 * blur + 2.0,
        color: HEXADECAGON_RING_GLOW_COLOR.0,
    }
}

/// The [`ImageId::HexadecagonGlow`] blur step for a pulse level and a core
/// radius of `radius_px` on screen (`shadowBlur` is not zoomed).
fn glow_blur_step(level: u8, radius_px: f64) -> i16 {
    let pulse = f64::from(level) / f64::from(WALLPAPER_PULSE_GLOW_LEVELS);
    let ratio = pulse_blur(pulse) / radius_px;
    (ratio.ln() / WALLPAPER_DISC_GLOW_STEP.ln())
        .round()
        .clamp(f64::from(i16::MIN), f64::from(i16::MAX)) as i16
}

/// `drawGoldenHexadecagon` (mini).
pub fn draw_golden_hexadecagon(builder: &mut FrameBuilder, progress: f64, pulse: f64) {
    let r = core_radius(builder.min_side());
    if r <= 0.0 {
        return;
    }
    let (cx, cy) = builder.centre();
    let rot = progress * TAU * 0.18;
    let (sin, cos) = rot.sin_cos();
    let vertices = hexadecagon_vertices(r, pulse);
    let placed = |offset: f64| -> Vec<ScenePoint> {
        vertices
            .iter()
            .map(|&(x, y)| {
                let x = x + offset;
                (cx + x * cos - y * sin, cy + x * sin + y * cos)
            })
            .collect()
    };
    let chromatic_width = chromatic_stroke_width(r, pulse);
    let offset = r * HEXADECAGON_CHROMATIC_OFFSET_FACTOR;
    for ((color, alpha), offset) in HEXADECAGON_CHROMATIC_COLORS
        .into_iter()
        .zip([-offset, offset])
    {
        builder.polyline(color, alpha, chromatic_width, true, &placed(offset));
    }

    // The glow (`shadowBlur`, drawn under the core stroke): the two nearest
    // baked pulse levels, cross-faded (`stampWallpaperPulseGlow`).
    let radius_px = r * builder.zoom();
    let levels = f64::from(WALLPAPER_PULSE_GLOW_LEVELS);
    let t = pulse.clamp(0.0, 1.0) * levels;
    let low = t.floor().min(levels - 1.0);
    let f = t - low;
    let shadow_alpha = HEXADECAGON_RING_CORE_COLOR.1 * HEXADECAGON_RING_GLOW_COLOR.1;
    for (level, weight) in [(low as u8, 1.0 - f), (low as u8 + 1, f)] {
        if weight <= 0.0 {
            continue;
        }
        let blur_step = glow_blur_step(level, radius_px);
        let bake = hexadecagon_glow_bake(level, blur_step);
        builder.stamp(
            ImageId::HexadecagonGlow { level, blur_step },
            (cx, cy),
            bake.half_size * radius_px / bake.core_radius,
            shadow_alpha * weight,
        );
    }

    let (color, alpha) = HEXADECAGON_RING_CORE_COLOR;
    builder.polyline(color, alpha, chromatic_width * 1.3, true, &placed(0.0));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scenes::raphael::frame::Op;

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-9, "{a} != {b}");
    }

    fn close32(a: f32, b: f64) {
        assert!((f64::from(a) - b).abs() < 1e-4, "{a} != {b}");
    }

    #[test]
    fn core_radius_and_vertices_match_hexadecagon_js() {
        close(core_radius(240.0), 30.244365017981217);
        close(core_radius(288.0), 36.293238021577466);
        close(hexadecagon_pulse_radius(30.0, 0.5), 30.269999999999996);
        let vertices = hexadecagon_vertices(30.0, 0.5);
        close(vertices[0].0, 0.0);
        close(vertices[0].1, -30.269999999999996);
        close(vertices[5].0, 27.965833449116644);
        close(vertices[5].1, 11.583827497691265);
        close(vertices[15].0, -11.583827497691283);
        close(vertices[15].1, -27.96583344911664);
        close(mini_stroke_k(), 0.9807358440170939);
    }

    #[test]
    fn pulsing_ring_matches_draw_golden_hexadecagon() {
        // ms = 12345.678 at 240 x 240: progress 0.4115226, pulse 0.95733.
        let mut builder = FrameBuilder::new(240.0, 240.0, crate::scenes::raphael::MINI_SCENE_ZOOM);
        draw_golden_hexadecagon(&mut builder, 0.41152259999999996, 0.9573316036278081);
        let ops = builder.finish().ops;
        let polylines: Vec<_> = ops
            .iter()
            .filter_map(|op| match op {
                Op::Polyline {
                    color,
                    alpha,
                    width,
                    closed,
                    points,
                } => Some((*color, *alpha, *width, *closed, points.clone())),
                _ => None,
            })
            .collect();
        assert_eq!(polylines.len(), 3);
        let (color, alpha, width, closed, points) = &polylines[0];
        assert_eq!(*color, HEXADECAGON_CHROMATIC_COLORS[0].0);
        close32(*alpha, 0.24);
        close32(*width, 1.1021142619699715);
        assert!(*closed);
        assert_eq!(points.len(), HEXADECAGON_SIDES);
        close32(points[0].x, 138.46732292304694);
        close32(points[0].y, 82.7734180774541);
        assert_eq!(polylines[1].0, HEXADECAGON_CHROMATIC_COLORS[1].0);
        let (color, alpha, width, _, points) = &polylines[2];
        assert_eq!(*color, HEXADECAGON_RING_CORE_COLOR.0);
        close32(*alpha, 0.98);
        close32(*width, 1.4327485405609628);
        close32(points[0].x, 138.64985214669667);
        close32(points[0].y, 82.86508769027358);
        // Paint order: copies, glow, core stroke.
        assert!(matches!(ops[2], Op::Stamp { .. }));
        assert!(matches!(ops.last(), Some(Op::Polyline { .. })));
    }

    #[test]
    fn the_glow_cross_fades_the_two_nearest_pulse_levels() {
        let mut builder = FrameBuilder::new(240.0, 240.0, crate::scenes::raphael::MINI_SCENE_ZOOM);
        draw_golden_hexadecagon(&mut builder, 0.4, 0.9573316036278081);
        let stamps: Vec<_> = builder
            .finish()
            .ops
            .into_iter()
            .filter_map(|op| match op {
                Op::Stamp {
                    image: ImageId::HexadecagonGlow { level, .. },
                    alpha,
                    ..
                } => Some((level, alpha)),
                _ => None,
            })
            .collect();
        assert_eq!(stamps.iter().map(|s| s.0).collect::<Vec<_>>(), [7, 8]);
        let total: f32 = stamps.iter().map(|s| s.1).sum();
        close32(total, 0.98 * 0.95);
        assert!(stamps[1].1 > stamps[0].1);
    }

    #[test]
    fn the_quiet_glow_has_the_js_layer_size() {
        // Between pulses the JS mini stamps a 192 px layer (half 71.074 scene
        // units = 96 px) for blur 26 around the 240 px window's ring.
        let mut builder = FrameBuilder::new(240.0, 240.0, crate::scenes::raphael::MINI_SCENE_ZOOM);
        draw_golden_hexadecagon(&mut builder, 0.4, 0.0);
        let stamps: Vec<_> = builder
            .finish()
            .ops
            .into_iter()
            .filter_map(|op| match op {
                Op::Stamp {
                    image,
                    half_size,
                    centre,
                    ..
                } => Some((image, half_size, centre)),
                _ => None,
            })
            .collect();
        assert_eq!(stamps.len(), 1);
        let (image, half_size, centre) = stamps[0];
        let ImageId::HexadecagonGlow { level, blur_step } = image else {
            panic!("{image:?}");
        };
        assert_eq!(level, 0);
        assert!(
            (f64::from(half_size) - 96.0).abs() < 0.02 * 96.0,
            "{half_size}"
        );
        assert_eq!((centre.x, centre.y), (120.0, 120.0));
        let bake = hexadecagon_glow_bake(level, blur_step);
        close(bake.core_radius, 64.0);
        close(bake.vertex_radius, 64.0);
        // The JS quiet layer's line width over r: 0.46272303250166574 / 30.244365017981217.
        close(bake.line_width / 64.0, 0.015299479166666666);
        let blur_on_screen = bake.blur * 30.244365017981217 * MINI_SCENE_ZOOM / 64.0;
        assert!(
            (blur_on_screen - 26.0).abs() < 0.015 * 26.0,
            "{blur_on_screen}"
        );
        assert_eq!(bake.color, HEXADECAGON_RING_GLOW_COLOR.0);
    }
}
