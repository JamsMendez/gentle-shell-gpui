//! Test only: the colour a display list paints at one point of a black
//! frame, composited with plain alpha-over as the app's painter does, hard
//! edged. A polygon batch is filled once where its polygons overlap (the
//! painter tessellates it so); a polyline covers once; the lines of a
//! segment batch each lay their alpha over the others (GPUI blends a
//! path's triangles one over another); stamps are sampled bilinearly from
//! their bakes.

use std::collections::HashMap;

use super::frame::{ImageId, Op, Point};
use super::raster;
use crate::scenes::kit::raster::Bitmap;

/// Bakes each image once and composites ops at points.
#[derive(Default)]
pub(crate) struct Compositor {
    bakes: HashMap<ImageId, Bitmap>,
}

impl Compositor {
    /// The `0..=1` RGB `ops` paint at `(x, y)` over black.
    pub(crate) fn at(&mut self, ops: &[Op], x: f32, y: f32) -> [f64; 3] {
        let p = Point { x, y };
        let mut rgb = [0.0; 3];
        for op in ops {
            match op {
                Op::Circles { color, circles } => {
                    for c in circles {
                        if distance(p, c.centre) <= c.radius {
                            over(&mut rgb, unit(*color), f64::from(c.alpha));
                        }
                    }
                }
                Op::Polygons {
                    color,
                    alpha,
                    polygons,
                } => {
                    if polygons.iter().any(|polygon| inside_convex(p, polygon)) {
                        over(&mut rgb, unit(*color), f64::from(*alpha));
                    }
                }
                Op::Polyline {
                    color,
                    alpha,
                    width,
                    closed,
                    points,
                } => {
                    let n = points.len();
                    let edges = if *closed { n } else { n.saturating_sub(1) };
                    let covered = (0..edges).any(|i| {
                        segment_distance(p, points[i], points[(i + 1) % n], true, true)
                            .is_some_and(|d| d <= width / 2.0)
                    });
                    if covered {
                        over(&mut rgb, unit(*color), f64::from(*alpha));
                    }
                }
                Op::Segments {
                    color,
                    width,
                    segments,
                } => {
                    // The painter strokes 8-bit alpha steps.
                    for segment in segments {
                        let covers = segment_distance(
                            p,
                            segment.from,
                            segment.to,
                            segment.round_from,
                            segment.round_to,
                        )
                        .is_some_and(|d| d <= width / 2.0);
                        if covers {
                            let step = (segment.alpha.clamp(0.0, 1.0) * 255.0).round();
                            over(&mut rgb, unit(*color), f64::from(step) / 255.0);
                        }
                    }
                }
                Op::Stamp {
                    image,
                    centre,
                    half_size,
                    alpha,
                } => {
                    let bitmap = self
                        .bakes
                        .entry(*image)
                        .or_insert_with(|| raster::bake(image));
                    let u = (x - (centre.x - half_size)) / (2.0 * half_size);
                    let v = (y - (centre.y - half_size)) / (2.0 * half_size);
                    let sample = bilinear(bitmap, u, v);
                    over_premultiplied(&mut rgb, sample, f64::from(*alpha));
                }
            }
        }
        rgb
    }
}

/// Alpha-over of a shape of `color` at `alpha`.
fn over(rgb: &mut [f64; 3], color: [f64; 3], alpha: f64) {
    for c in 0..3 {
        rgb[c] = rgb[c] * (1.0 - alpha) + color[c] * alpha;
    }
}

/// Alpha-over of a premultiplied sample at `alpha`.
fn over_premultiplied(rgb: &mut [f64; 3], sample: [f64; 4], alpha: f64) {
    for c in 0..3 {
        rgb[c] = rgb[c] * (1.0 - sample[3] * alpha) + sample[c] * alpha;
    }
}

fn unit(color: super::frame::Rgb) -> [f64; 3] {
    [color.r, color.g, color.b].map(|c| f64::from(c) / 255.0)
}

/// The premultiplied `[r, g, b, a]` at `(u, v)` (`0..1` across the image),
/// bilinear between pixel centres, transparent outside.
fn bilinear(bitmap: &Bitmap, u: f32, v: f32) -> [f64; 4] {
    let x = f64::from(u) * f64::from(bitmap.width) - 0.5;
    let y = f64::from(v) * f64::from(bitmap.height) - 0.5;
    let (x0, y0) = (x.floor(), y.floor());
    let (fx, fy) = (x - x0, y - y0);
    let fetch = |px: f64, py: f64| -> [f64; 4] {
        if px < 0.0 || py < 0.0 || px >= f64::from(bitmap.width) || py >= f64::from(bitmap.height) {
            return [0.0; 4];
        }
        let [r, g, b, a] = bitmap.pixel(px as u32, py as u32).map(f64::from);
        let a = a / 255.0;
        [r / 255.0 * a, g / 255.0 * a, b / 255.0 * a, a]
    };
    let mut out = [0.0; 4];
    for (dx, dy, w) in [
        (0.0, 0.0, (1.0 - fx) * (1.0 - fy)),
        (1.0, 0.0, fx * (1.0 - fy)),
        (0.0, 1.0, (1.0 - fx) * fy),
        (1.0, 1.0, fx * fy),
    ] {
        let sample = fetch(x0 + dx, y0 + dy);
        for k in 0..4 {
            out[k] += sample[k] * w;
        }
    }
    out
}

fn distance(a: Point, b: Point) -> f32 {
    (a.x - b.x).hypot(a.y - b.y)
}

/// The distance from `p` to the stroke's centre line, or `None` past a
/// butt end.
fn segment_distance(p: Point, a: Point, b: Point, round_a: bool, round_b: bool) -> Option<f32> {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let length_sq = dx * dx + dy * dy;
    let t = if length_sq > 0.0 {
        ((p.x - a.x) * dx + (p.y - a.y) * dy) / length_sq
    } else {
        0.0
    };
    if (t < 0.0 && !round_a) || (t > 1.0 && !round_b) {
        return None;
    }
    let t = t.clamp(0.0, 1.0);
    Some((p.x - a.x - t * dx).hypot(p.y - a.y - t * dy))
}

fn inside_convex(p: Point, polygon: &[Point]) -> bool {
    let n = polygon.len();
    let (mut positive, mut negative) = (false, false);
    for i in 0..n {
        let (a, b) = (polygon[i], polygon[(i + 1) % n]);
        let cross = (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x);
        positive |= cross > 0.0;
        negative |= cross < 0.0;
    }
    n >= 3 && !(positive && negative)
}
