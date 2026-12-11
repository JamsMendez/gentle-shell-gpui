//! The 48 foreground perspective rays: `createForegroundInclinedRays`
//! (`sphere.js`, one seed per index) and `drawPerspectiveRays` with
//! `perspectiveRayStart` / `perspectiveRayEndpoint` / `visibleCanvasBounds`
//! (`layers.js`). Each ray turns on its own, alternating direction.
//! Processing draws the same rays (same seeds) about its own centre and
//! zoom, in its own colours ([`draw_perspective_rays`] takes all three).

use super::TAU;
use super::central_core::{
    CENTRAL_CORE_RAY_INNER_RADIUS_FACTOR, CENTRAL_RAY_GLOW_BLUR, CENTRAL_RAY_LINE_WIDTH,
    CENTRAL_RAY_OPACITY, GlowStyle, draw_glow_segments, normalized_central_core_radius,
};
use super::frame::ScenePoint;
use crate::scenes::kit::frame::FrameBuilder;
use crate::scenes::kit::math::{Mulberry32, fract};

pub const FOREGROUND_INCLINED_RAY_COUNT: usize = 48;
/// Signed multiplier of every ray's angular speed.
pub const FOREGROUND_INCLINED_RAY_SPEED: f64 = 5.0;

/// One ray's seeded descriptor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InclinedRay {
    pub angular_offset: f64,
    pub angular_speed: f64,
    pub inclination: f64,
}

/// `createForegroundInclinedRays`: ray `index` from its own
/// `mulberry32((0x7f4a7c15 + index * 0x9e3779b9) >>> 0)`.
pub fn create_foreground_inclined_rays(count: usize) -> Vec<InclinedRay> {
    (0..count)
        .map(|index| {
            // JS: (0x7f4a7c15 + index * 0x9e3779b9) >>> 0, exact for any
            // realistic count, so u32 wrapping matches.
            let seed = 0x7f4a_7c15_u32.wrapping_add((index as u32).wrapping_mul(0x9e37_79b9));
            let mut random = Mulberry32::new(seed);
            let direction = if index % 2 == 0 { 1.0 } else { -1.0 };
            let i = index as f64;
            let angular_offset =
                fract(i * 0.6180339887498949 + (random.next_f64() - 0.5) * 0.035) * TAU;
            let angular_speed = direction * (0.10 + random.next_f64() * 0.32 + i * 1e-6);
            let inclination = (45.0 + random.next_f64() * 15.0) * std::f64::consts::PI / 180.0;
            InclinedRay {
                angular_offset,
                angular_speed,
                inclination,
            }
        })
        .collect()
}

/// `visibleCanvasBounds`: the scene rectangle that, zoomed by `zoom` about
/// `(cx, cy)`, fills the frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    pub left: f64,
    pub right: f64,
    pub top: f64,
    pub bottom: f64,
}

pub fn visible_canvas_bounds(cx: f64, cy: f64, width: f64, height: f64, zoom: f64) -> Bounds {
    Bounds {
        left: cx - cx / zoom,
        right: cx + (width - cx) / zoom,
        top: cy - cy / zoom,
        bottom: cy + (height - cy) / zoom,
    }
}

/// `firstRayBoundaryLength`: how far `(dx, dy)` runs from `(cx, cy)` before
/// leaving `bounds`.
pub fn first_ray_boundary_length(cx: f64, cy: f64, dx: f64, dy: f64, bounds: &Bounds) -> f64 {
    let horizontal = if dx.abs() < 1e-9 {
        f64::INFINITY
    } else if dx > 0.0 {
        (bounds.right - cx) / dx.abs()
    } else {
        (cx - bounds.left) / dx.abs()
    };
    let vertical = if dy.abs() < 1e-9 {
        f64::INFINITY
    } else if dy > 0.0 {
        (bounds.bottom - cy) / dy.abs()
    } else {
        (cy - bounds.top) / dy.abs()
    };
    horizontal.min(vertical)
}

/// `perspectiveRayDirection`: the ray's direction with its vertical axis
/// foreshortened by its inclination.
pub fn perspective_ray_direction(phase: f64, ray: &InclinedRay) -> (f64, f64) {
    // perspectiveRayAngle
    let angle = ray.angular_offset + phase * ray.angular_speed * FOREGROUND_INCLINED_RAY_SPEED;
    (angle.cos(), angle.sin() * ray.inclination.sin())
}

/// `perspectiveRayStart`: where the ray leaves the central core.
pub fn perspective_ray_start(
    centre: ScenePoint,
    min_d: f64,
    phase: f64,
    ray: &InclinedRay,
) -> ScenePoint {
    let (dx, dy) = perspective_ray_direction(phase, ray);
    let inner_radius =
        min_d * normalized_central_core_radius(phase) * CENTRAL_CORE_RAY_INNER_RADIUS_FACTOR;
    (centre.0 + dx * inner_radius, centre.1 + dy * inner_radius)
}

/// `perspectiveRayEndpoint`: where the ray leaves the visible frame for the
/// given zoom.
pub fn perspective_ray_endpoint(
    centre: ScenePoint,
    width: f64,
    height: f64,
    zoom: f64,
    phase: f64,
    ray: &InclinedRay,
) -> ScenePoint {
    let (dx, dy) = perspective_ray_direction(phase, ray);
    let bounds = visible_canvas_bounds(centre.0, centre.1, width, height, zoom);
    let length = first_ray_boundary_length(centre.0, centre.1, dx, dy, &bounds);
    (centre.0 + dx * length, centre.1 + dy * length)
}

/// `drawPerspectiveRays`: every ray from `centre` (scene units) to the
/// edge of the frame as seen at `zoom` (`visibleCanvasBounds`), as one
/// glowing line batch in `style`. Raphael passes the frame centre and
/// `MINI_SCENE_ZOOM`: the JS passes the default `viewZoom` (1) there,
/// which reaches past the frame, while `MINI_SCENE_ZOOM` ends at the frame
/// edge; both are beyond the edge fade, so the visible ray is the same.
pub fn draw_perspective_rays<I>(
    builder: &mut FrameBuilder<I>,
    rays: &[InclinedRay],
    phase: f64,
    centre: ScenePoint,
    zoom: f64,
    style: &GlowStyle,
) {
    let (width, height, min_d) = (builder.width(), builder.height(), builder.min_side());
    let lines: Vec<(ScenePoint, ScenePoint)> = rays
        .iter()
        .map(|ray| {
            (
                perspective_ray_start(centre, min_d, phase, ray),
                perspective_ray_endpoint(centre, width, height, zoom, phase, ray),
            )
        })
        .collect();
    // FOREGROUND_INCLINED_RAY_BATCH_SIZE (128) exceeds the 48 rays: one batch.
    draw_glow_segments(
        builder,
        style,
        &lines,
        CENTRAL_RAY_LINE_WIDTH,
        CENTRAL_RAY_OPACITY,
        CENTRAL_RAY_GLOW_BLUR,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scenes::raphael::MINI_SCENE_ZOOM;
    use crate::scenes::raphael::central_core::{CENTRAL_RAY_STROKE_COLOR, RAPHAEL_GLOW};
    use crate::scenes::raphael::frame::{FrameBuilder, Op};

    const PHASE: f64 = 2.5856727538923416;

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-9, "{a} != {b}");
    }

    fn close_point(a: ScenePoint, b: (f64, f64)) {
        close(a.0, b.0);
        close(a.1, b.1);
    }

    #[test]
    fn rays_match_sphere_js() {
        let rays = create_foreground_inclined_rays(FOREGROUND_INCLINED_RAY_COUNT);
        assert_eq!(rays.len(), 48);
        assert_eq!(
            rays[0],
            InclinedRay {
                angular_offset: 6.1906476009646845,
                angular_speed: 0.10997298151254654,
                inclination: 0.9432425108042806,
            }
        );
        assert_eq!(
            rays[1],
            InclinedRay {
                angular_offset: 3.9656939058472203,
                angular_speed: -0.20460793426430227,
                inclination: 0.8370521118374492,
            }
        );
        assert_eq!(
            rays[47],
            InclinedRay {
                angular_offset: 0.2839132224295339,
                angular_speed: -0.25297937365782264,
                inclination: 0.8846578152784632,
            }
        );
    }

    #[test]
    fn ray_ends_match_layers_js() {
        let rays = create_foreground_inclined_rays(48);
        let bounds = visible_canvas_bounds(120.0, 120.0, 240.0, 240.0, MINI_SCENE_ZOOM);
        close(bounds.left, 31.157177759680167);
        close(bounds.right, 208.84282224031983);
        close(bounds.top, 31.157177759680167);
        close(bounds.bottom, 208.84282224031983);
        let centre = (120.0, 120.0);
        for (index, start, zoomed_end, unzoomed_end) in [
            (
                0,
                (120.504674975432, 121.65811688115593),
                (147.04076512397913, 208.84282224031983),
                (156.52396145295862, 240.0),
            ),
            (
                5,
                (119.26005176745093, 121.44200612790922),
                (74.41136620777651, 208.84282224031983),
                (58.42343233684372, 240.0),
            ),
            (
                47,
                (117.91559659391508, 119.74818133511727),
                (31.157177759680167, 109.26681811416134),
                (0.0, 105.50269122679772),
            ),
        ] {
            let ray = &rays[index];
            close_point(perspective_ray_start(centre, 240.0, PHASE, ray), start);
            close_point(
                perspective_ray_endpoint(centre, 240.0, 240.0, MINI_SCENE_ZOOM, PHASE, ray),
                zoomed_end,
            );
            close_point(
                perspective_ray_endpoint(centre, 240.0, 240.0, 1.0, PHASE, ray),
                unzoomed_end,
            );
        }
    }

    #[test]
    fn rays_draw_as_one_glowing_batch() {
        let rays = create_foreground_inclined_rays(48);
        let mut builder = FrameBuilder::new(240.0, 240.0, crate::scenes::raphael::MINI_SCENE_ZOOM);
        let centre = builder.centre();
        draw_perspective_rays(
            &mut builder,
            &rays,
            PHASE,
            centre,
            MINI_SCENE_ZOOM,
            &RAPHAEL_GLOW,
        );
        let ops = builder.finish().ops;
        let Some(Op::Segments {
            color,
            width,
            segments,
        }) = ops.last()
        else {
            panic!("{:?}", ops.last());
        };
        assert_eq!(*color, CENTRAL_RAY_STROKE_COLOR);
        assert!((f64::from(*width) - 1.45 * MINI_SCENE_ZOOM).abs() < 1e-5);
        let first = segments[0];
        assert!(first.round_from);
        assert!((f64::from(first.from.x) - 120.68166448931599).abs() < 1e-4);
        assert!((f64::from(first.from.y) - 122.23961847137733).abs() < 1e-4);
        assert!((f64::from(first.alpha) - 0.52).abs() < 1e-6);
        // Every ray reaches past the fade, so each is cut at its outer radius.
        let ends = segments
            .iter()
            .filter(|s| {
                let d = f64::from(s.to.x - 120.0).hypot(f64::from(s.to.y - 120.0));
                (d - 115.2).abs() < 1e-3
            })
            .count();
        assert_eq!(ends, 48);
        // The glow fallback: wider, fainter strokes under the line.
        assert!(ops.len() > 1);
        for op in &ops[..ops.len() - 1] {
            let Op::Segments {
                width: glow_width,
                segments,
                ..
            } = op
            else {
                panic!("{op:?}");
            };
            assert!(glow_width > width);
            assert!(segments.iter().all(|s| s.alpha < first.alpha));
        }
    }
}
