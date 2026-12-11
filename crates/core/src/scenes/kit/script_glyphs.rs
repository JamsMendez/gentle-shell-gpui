//! The gold and blue rings' invented blackletter (`glyphs.js`):
//! `makeScriptGlyph` and its stroke helpers, `nibReach`, `nibGlyphPolygons`,
//! `convexHull` and the justified word layout `scriptRingLayout`. Glyphs are
//! seeded per index, bit for bit with the JS `mulberry32` streams.
//!
//! Native only: [`polygon_area`] and [`subtract_convex`], which turn the
//! JS outline-font compositing (opaque nib, `destination-out` punch of the
//! eroded nib, translucent refill) into plain convex polygons.

use super::frame::ScenePoint;
use super::math::Mulberry32;
use std::f64::consts::TAU;

/// Broad nib length over the glyph height (sets the stem width).
pub const RING_SCRIPT_NIB_FRACTION: f64 = 0.2;
/// Broad nib thickness over the glyph height (sets the hairline width).
pub const RING_SCRIPT_NIB_THIN_FRACTION: f64 = 0.035;
/// Pen angle from the glyph's horizontal, as in textura hands.
pub const RING_SCRIPT_NIB_ANGLE: f64 = (35.0 * std::f64::consts::PI) / 180.0;
/// Ink gap between letters of a word, at the ring's inner edge.
pub const RING_SCRIPT_LETTER_GAP_FRACTION: f64 = 0.08;
/// Minimum space between words, before justification.
pub const RING_SCRIPT_WORD_SPACE_FRACTION: f64 = 0.25;
/// Floor for the word space, so small rings still read as words.
pub const RING_SCRIPT_WORD_SPACE_MIN_PX: f64 = 4.0;
/// Letters added beyond what fits at the gaps; the gaps tighten to fit.
pub const RING_SCRIPT_EXTRA_LETTERS: usize = 6;
pub const RING_SCRIPT_WORD_MIN: usize = 4;
pub const RING_SCRIPT_WORD_MAX: usize = 11;
/// Of the ring's edge margin: the letters nearly touch both lines.
pub const RING_SCRIPT_EDGE_MARGIN_FACTOR: f64 = 0.5;
pub const RING_SCRIPT_GOLD_SEED: u32 = 0x60d5_c41f;
pub const RING_SCRIPT_BLUE_SEED: u32 = 0x2b1e_9a73;
pub const RING_SCRIPT_STEM_PITCH: f64 = 0.3;
/// Lozenge head/foot length.
pub const RING_SCRIPT_FLICK: f64 = 0.07;
/// `RING_SCRIPT_STEM_SPANS`: `(top, bottom)` of a stem; full height is the
/// most common, then x-height, then ascender only.
pub const RING_SCRIPT_STEM_SPANS: [(f64, f64); 6] = [
    (0.5, -0.5),
    (0.5, -0.5),
    (0.5, -0.5),
    (0.2, -0.5),
    (0.2, -0.5),
    (0.5, -0.2),
];
/// Native only: pieces smaller than this (scene units squared) are dropped
/// by [`subtract_convex`]; the zero-area punches of hairlines too.
pub const POLYGON_AREA_EPSILON: f64 = 1e-6;

/// One skeleton stroke: a polyline drawn with the broad nib, its length
/// scaled by `weight`.
#[derive(Clone, Debug, PartialEq)]
pub struct ScriptStroke {
    pub points: Vec<ScenePoint>,
    pub weight: f64,
}

/// One glyph: skeleton strokes centred on `x = 0`, `y` in `-0.5..=0.5`
/// (`+y` is the glyph's top, outward on the ring), and the skeleton width.
#[derive(Clone, Debug, PartialEq)]
pub struct ScriptGlyph {
    pub strokes: Vec<ScriptStroke>,
    pub width: f64,
}

/// `RING_SCRIPT_BROAD_DIR`: the unit direction perpendicular to the nib
/// (down-right in glyph space), along which a stroke is full width.
pub fn ring_script_broad_dir() -> (f64, f64) {
    (RING_SCRIPT_NIB_ANGLE.sin(), -RING_SCRIPT_NIB_ANGLE.cos())
}

fn script_line(points: Vec<ScenePoint>, weight: f64) -> ScriptStroke {
    ScriptStroke { points, weight }
}

/// `scriptStem`: a stem at `x` from `top` down to `bottom`, entering and
/// leaving with a short broad flick so both ends read as lozenges.
fn script_stem(x: f64, top: f64, bottom: f64) -> ScriptStroke {
    let (dx, dy) = ring_script_broad_dir();
    let f = RING_SCRIPT_FLICK;
    script_line(
        vec![
            (x - dx * f, top),
            (x, top + dy * f),
            (x, bottom - dy * f),
            (x + dx * f, bottom),
        ],
        1.0,
    )
}

/// `scriptDiamond`: one short stroke along the broad direction.
fn script_diamond(x: f64, y: f64) -> ScriptStroke {
    let (dx, dy) = ring_script_broad_dir();
    let h = RING_SCRIPT_FLICK * 0.6;
    script_line(
        vec![(x - dx * h, y - dy * h), (x + dx * h, y + dy * h)],
        1.0,
    )
}

/// `scriptBowl`: an ellipse sampled every 60 degrees from 30 degrees (a
/// broken textura `o`), corners `from..=to`.
fn script_bowl(
    cx: f64,
    cy: f64,
    rx: f64,
    ry: f64,
    from: u32,
    to: u32,
    weight: f64,
) -> ScriptStroke {
    let points = (from..=to)
        .map(|i| {
            let t = std::f64::consts::PI / 6.0 + (f64::from(i) * std::f64::consts::PI) / 3.0;
            (cx + t.cos() * rx, cy + t.sin() * ry)
        })
        .collect();
    script_line(points, weight)
}

#[derive(Clone, Copy)]
struct Stem {
    x: f64,
    top: f64,
    bottom: f64,
}

/// `scriptConnector`: joins stem `a` to stem `b` with one of the textura
/// connectors, or nothing.
fn script_connector(random: &mut Mulberry32, a: Stem, b: Stem) -> Option<ScriptStroke> {
    let roll = random.next_f64();
    let mid = (a.x + b.x) / 2.0;
    if roll < 0.3 {
        // Broken arch over the shorter top.
        let top = a.top.min(b.top);
        return Some(script_line(
            vec![(a.x, top - 0.12), (mid, top), (b.x, top - 0.12)],
            0.85,
        ));
    }
    if roll < 0.5 {
        // Broken cup under the higher bottom.
        let bottom = a.bottom.max(b.bottom);
        return Some(script_line(
            vec![(a.x, bottom + 0.12), (mid, bottom), (b.x, bottom + 0.12)],
            0.85,
        ));
    }
    if roll < 0.65 {
        let y = (random.next_f64() - 0.5) * 0.3;
        return Some(script_line(vec![(a.x, y), (b.x, y)], 0.8));
    }
    if roll < 0.8 {
        // Hairline diagonal, top of one stem to the bottom of the other.
        return Some(script_line(
            vec![(a.x, a.top.min(0.35)), (b.x, b.bottom.max(-0.35))],
            0.35,
        ));
    }
    None
}

/// `pickFrom`.
fn pick_from<T: Copy>(random: &mut Mulberry32, list: &[T]) -> T {
    list[(random.next_f64() * list.len() as f64).floor() as usize]
}

/// `makeScriptGlyph`: glyph `index` of the stream seeded by `seed_base`,
/// centred on `x = 0`.
pub fn make_script_glyph(index: u32, seed_base: u32) -> ScriptGlyph {
    // `(seedBase + index * 0x9e3779b9) >>> 0`: exact in doubles, then mod 2^32.
    let seed = (u64::from(seed_base) + u64::from(index) * 0x9e37_79b9) as u32;
    let mut random = Mulberry32::new(seed);
    let mut strokes = Vec::new();
    let shape = random.next_f64();
    if shape < 0.08 {
        // A lone angular bowl, sometimes with a stem through it.
        strokes.push(script_bowl(0.0, 0.0, 0.17, 0.5, 0, 6, 0.9));
        if random.next_f64() < 0.5 {
            strokes.push(script_line(vec![(0.0, 0.3), (0.0, -0.3)], 0.5));
        }
    } else {
        let stem_count = if shape < 0.38 {
            1
        } else if shape < 0.8 {
            2
        } else {
            3
        };
        let pitch = RING_SCRIPT_STEM_PITCH * (0.85 + random.next_f64() * 0.3);
        let stems: Vec<Stem> = (0..stem_count)
            .map(|i| {
                let (top, bottom) = pick_from(&mut random, &RING_SCRIPT_STEM_SPANS);
                Stem {
                    x: f64::from(i) * pitch,
                    top,
                    bottom,
                }
            })
            .collect();
        strokes.extend(stems.iter().map(|s| script_stem(s.x, s.top, s.bottom)));
        for pair in stems.windows(2) {
            strokes.extend(script_connector(&mut random, pair[0], pair[1]));
        }
        let first = stems[0];
        let last = stems[stems.len() - 1];
        // Single stems always get an ornament, wider glyphs sometimes do.
        let ornaments = if stem_count == 1 {
            1 + (random.next_f64() * 2.0).floor() as usize
        } else {
            (random.next_f64() * 2.0).floor() as usize
        };
        for _ in 0..ornaments {
            let kind = random.next_f64();
            let upper = random.next_f64() < 0.5;
            if kind < 0.35 {
                // Half bowl on the outer side of the first or last stem.
                let left = random.next_f64() < 0.5;
                let stem = if left { first } else { last };
                let side = if left { -1.0 } else { 1.0 };
                let cy = if upper { 0.25 } else { -0.25 };
                let (from, to) = if left { (1, 4) } else { (4, 7) };
                strokes.push(script_bowl(
                    stem.x + side * pitch * 0.5,
                    cy,
                    pitch * 0.5,
                    0.25,
                    from,
                    to,
                    0.9,
                ));
            } else if kind < 0.6 {
                // Flag from the last stem.
                let y = if upper { last.top.min(0.35) } else { 0.0 };
                strokes.push(script_line(
                    vec![
                        (last.x, y),
                        (last.x + pitch * 0.55, y + 0.08),
                        (last.x + pitch * 0.7, y - 0.05),
                    ],
                    0.8,
                ));
            } else if kind < 0.8 {
                // Lozenge dot in the space a short stem leaves.
                let short = stems
                    .iter()
                    .copied()
                    .find(|s| s.top < 0.5 || s.bottom > -0.5)
                    .unwrap_or(first);
                let y = if short.top < 0.5 { 0.4 } else { -0.4 };
                strokes.push(script_diamond(short.x, y));
            } else {
                // Hairline tail off the foot of the last stem.
                strokes.push(script_line(
                    vec![
                        (last.x, last.bottom + 0.05),
                        (last.x - pitch * 0.6, last.bottom + 0.2),
                    ],
                    0.35,
                ));
            }
        }
    }
    let xs = strokes.iter().flat_map(|s| s.points.iter().map(|p| p.0));
    let (min_x, max_x) = xs.fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), x| {
        (lo.min(x), hi.max(x))
    });
    let dx = (min_x + max_x) / 2.0;
    for stroke in &mut strokes {
        for point in &mut stroke.points {
            point.0 -= dx;
        }
    }
    ScriptGlyph {
        strokes,
        width: max_x - min_x,
    }
}

/// `nibReach`: how far a nib `length` long and `thickness` wide, held at
/// [`RING_SCRIPT_NIB_ANGLE`], reaches past a skeleton point, `(x, y)`.
pub fn nib_reach(length: f64, thickness: f64) -> (f64, f64) {
    let c = RING_SCRIPT_NIB_ANGLE.cos().abs();
    let s = RING_SCRIPT_NIB_ANGLE.sin().abs();
    (
        (length * c + thickness * s) / 2.0,
        (length * s + thickness * c) / 2.0,
    )
}

/// `nibGlyphPolygons`: the broad-nib outline of real-px skeleton strokes,
/// one convex hull per segment (the nib rectangle at both ends), X mirrored
/// so the ring does not read as mirror writing. A stroke's `weight` scales
/// the nib length, never below its thickness.
pub fn nib_glyph_polygons(
    strokes: &[ScriptStroke],
    length: f64,
    thickness: f64,
) -> Vec<Vec<ScenePoint>> {
    let c = RING_SCRIPT_NIB_ANGLE.cos();
    let s = RING_SCRIPT_NIB_ANGLE.sin();
    let mut polygons = Vec::new();
    for stroke in strokes {
        let half = (length * stroke.weight).max(thickness) / 2.0;
        let t = thickness / 2.0;
        let corners = [(-half, -t), (half, -t), (half, t), (-half, t)]
            .map(|(u, v)| (u * c - v * s, u * s + v * c));
        for pair in stroke.points.windows(2) {
            let ((x0, y0), (x1, y1)) = (pair[0], pair[1]);
            let ends: Vec<ScenePoint> = corners
                .iter()
                .map(|(u, v)| (x0 + u, y0 + v))
                .chain(corners.iter().map(|(u, v)| (x1 + u, y1 + v)))
                .collect();
            polygons.push(
                convex_hull(&ends)
                    .into_iter()
                    .map(|(x, y)| (-x, y))
                    .collect(),
            );
        }
    }
    polygons
}

/// `convexHull`: Andrew's monotone chain; counter-clockwise in y-up
/// coordinates, collinear points dropped.
pub fn convex_hull(points: &[ScenePoint]) -> Vec<ScenePoint> {
    let mut sorted = points.to_vec();
    // `a[0] - b[0] || a[1] - b[1]`: `-0` and `0` compare equal, as in JS.
    let order = |a: f64, b: f64| a.partial_cmp(&b).unwrap_or(std::cmp::Ordering::Equal);
    sorted.sort_by(|a, b| order(a.0, b.0).then(order(a.1, b.1)));
    let cross = |o: ScenePoint, a: ScenePoint, b: ScenePoint| {
        (a.0 - o.0) * (b.1 - o.1) - (a.1 - o.1) * (b.0 - o.0)
    };
    let chain = |iter: &mut dyn Iterator<Item = ScenePoint>| {
        let mut half: Vec<ScenePoint> = Vec::new();
        for p in iter {
            while half.len() >= 2 && cross(half[half.len() - 2], half[half.len() - 1], p) <= 0.0 {
                half.pop();
            }
            half.push(p);
        }
        half.pop();
        half
    };
    let mut hull = chain(&mut sorted.iter().copied());
    hull.extend(chain(&mut sorted.iter().rev().copied()));
    hull
}

/// `scriptRingLayout`: lays `widths` (ink widths) out as justified words at
/// `radius` with `letter_gap` inside a word and `word_space` between words:
/// as many glyphs as fit, plus `extra_letters`, then the gaps are justified
/// so the ring closes. Returns each laid-out glyph's centre angle.
pub fn script_ring_layout(
    widths: &[f64],
    radius: f64,
    letter_gap: f64,
    word_space: f64,
    seed_base: u32,
    extra_letters: usize,
) -> Vec<f64> {
    let mut random = Mulberry32::new(seed_base);
    let circumference = TAU * radius;
    let mut spans: Vec<usize> = Vec::new();
    let mut total = 0;
    while total < widths.len() {
        let range = (RING_SCRIPT_WORD_MAX - RING_SCRIPT_WORD_MIN + 1) as f64;
        let span = RING_SCRIPT_WORD_MIN + (random.next_f64() * range).floor() as usize;
        spans.push(span);
        total += span;
    }
    let words_of = |count: usize| -> Vec<&[f64]> {
        let mut words = Vec::new();
        let mut start = 0;
        for span in &spans {
            if start >= count {
                break;
            }
            words.push(&widths[start..(start + span).min(count)]);
            start += span;
        }
        words
    };
    // Same summation order as the JS reduce, so the fits compare alike.
    let length_of = |words: &[&[f64]], gap: f64, space: f64| {
        words.iter().fold(0.0, |sum, word| {
            sum + word.iter().fold(0.0, |a, w| a + w) + gap * (word.len() as f64 - 1.0) + space
        })
    };

    let mut fitting = 0;
    while fitting < widths.len()
        && length_of(&words_of(fitting + 1), letter_gap, word_space) <= circumference
    {
        fitting += 1;
    }
    let words = words_of(widths.len().min(fitting + extra_letters));
    if words.is_empty() {
        return Vec::new();
    }

    let ink = length_of(&words, 0.0, 0.0);
    let letter_gaps = length_of(&words, letter_gap, 0.0) - ink;
    let spaces = word_space * words.len() as f64;
    let slack = circumference - ink - letter_gaps - spaces;
    let letter_room = circumference - ink - spaces;
    let gap = if slack >= 0.0 {
        letter_gap
    } else if letter_gaps > 0.0 {
        letter_gap * (letter_room / letter_gaps).max(0.0)
    } else {
        0.0
    };
    let space = if slack >= 0.0 {
        word_space + slack / words.len() as f64
    } else if letter_room >= 0.0 {
        word_space
    } else {
        ((circumference - ink) / words.len() as f64).max(0.0)
    };
    let mut angles = Vec::new();
    let mut arc = 0.0;
    for word in words {
        for (i, w) in word.iter().enumerate() {
            if i > 0 {
                arc += gap;
            }
            angles.push((arc + w / 2.0) / radius);
            arc += w;
        }
        arc += space;
    }
    angles
}

/// The signed shoelace area (positive counter-clockwise in y-up terms).
pub fn polygon_area(polygon: &[ScenePoint]) -> f64 {
    let n = polygon.len();
    (0..n)
        .map(|i| {
            let (a, b) = (polygon[i], polygon[(i + 1) % n]);
            a.0 * b.1 - b.0 * a.1
        })
        .sum::<f64>()
        / 2.0
}

/// Native only: convex `subject` minus convex `cutter`, as convex pieces
/// (the part outside each cutter edge, clipped to the inside of the edges
/// before it). A cutter that misses leaves `subject` whole; pieces under
/// [`POLYGON_AREA_EPSILON`] are dropped.
pub fn subtract_convex(subject: &[ScenePoint], cutter: &[ScenePoint]) -> Vec<Vec<ScenePoint>> {
    let orientation = polygon_area(cutter).signum();
    if polygon_area(cutter).abs() <= POLYGON_AREA_EPSILON {
        return vec![subject.to_vec()];
    }
    let mut pieces = Vec::new();
    let mut rest = subject.to_vec();
    for i in 0..cutter.len() {
        let (a, b) = (cutter[i], cutter[(i + 1) % cutter.len()]);
        let inside =
            |p: ScenePoint| orientation * ((b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0));
        let outside = clip_half_plane(&rest, |p| -inside(p));
        if polygon_area(&outside).abs() > POLYGON_AREA_EPSILON {
            pieces.push(outside);
        }
        rest = clip_half_plane(&rest, inside);
        if polygon_area(&rest).abs() <= POLYGON_AREA_EPSILON {
            // No overlap worth cutting.
            return vec![subject.to_vec()];
        }
    }
    pieces
}

/// The part of convex `polygon` where `side(p) >= 0` (Sutherland-Hodgman
/// against one half-plane).
fn clip_half_plane(polygon: &[ScenePoint], side: impl Fn(ScenePoint) -> f64) -> Vec<ScenePoint> {
    let n = polygon.len();
    let mut out = Vec::with_capacity(n + 1);
    for i in 0..n {
        let prev = polygon[(i + n - 1) % n];
        let cur = polygon[i];
        let (fp, fc) = (side(prev), side(cur));
        let crossing = || {
            let t = fp / (fp - fc);
            (prev.0 + (cur.0 - prev.0) * t, prev.1 + (cur.1 - prev.1) * t)
        };
        if fc >= 0.0 {
            if fp < 0.0 {
                out.push(crossing());
            }
            out.push(cur);
        } else if fp >= 0.0 {
            out.push(crossing());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-9, "{a} != {b}");
    }

    fn close_points(actual: &[ScenePoint], expected: &[ScenePoint]) {
        assert_eq!(actual.len(), expected.len(), "{actual:?}");
        for (a, e) in actual.iter().zip(expected) {
            close(a.0, e.0);
            close(a.1, e.1);
        }
    }

    #[test]
    fn script_glyphs_match_make_script_glyph() {
        let glyph = make_script_glyph(0, RING_SCRIPT_GOLD_SEED);
        close(glyph.width, 0.907897859805529);
        let weights: Vec<f64> = glyph.strokes.iter().map(|s| s.weight).collect();
        assert_eq!(weights, [1.0, 1.0, 1.0, 0.85, 0.85, 0.9]);
        close_points(
            &glyph.strokes[0].points,
            &[
                (-0.21806247786087576, 0.5),
                (-0.17791212731630254, 0.44265935689977054),
                (-0.17791212731630254, -0.14265935689977058),
                (-0.13776177677172932, -0.2),
            ],
        );
        close_points(
            &glyph.strokes[3].points,
            &[
                (-0.17791212731630254, -0.08000000000000002),
                (-0.0299844506476791, -0.2),
                (0.11794322602094434, -0.08000000000000002),
            ],
        );
        close_points(
            &glyph.strokes[5].points,
            &[
                (-0.32583980398492596, 0.0),
                (-0.4539489299027645, -0.12499999999999992),
                (-0.4539489299027645, -0.37499999999999994),
                (-0.325839803984926, -0.5),
            ],
        );

        let glyph = make_script_glyph(3, RING_SCRIPT_BLUE_SEED);
        close(glyph.width, 0.5956254372939346);
        let weights: Vec<f64> = glyph.strokes.iter().map(|s| s.weight).collect();
        assert_eq!(weights, [1.0, 1.0, 0.85, 0.9]);
        close_points(
            &glyph.strokes[3].points,
            &[
                (0.17338116788079588, 0.0),
                (0.2978127186469673, 0.12500000000000008),
                (0.2978127186469673, 0.375),
                (0.17338116788079594, 0.5),
            ],
        );
    }

    #[test]
    fn nib_reach_and_hull_match_glyphs_js() {
        let (x, y) = nib_reach(1.5245628896819114, 1.0);
        close(x, 0.9112126220405582);
        close(y, 0.8468026967728978);
        let hull = convex_hull(&[
            (0.0, 0.0),
            (1.0, 0.0),
            (1.0, 1.0),
            (0.0, 1.0),
            (0.5, 0.5),
            (1.0, 0.0),
        ]);
        assert_eq!(hull, [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)]);
        // A zero-size nib collapses a segment's hull to its two ends.
        let line = convex_hull(&[(1.0, 2.0), (1.0, 2.0), (3.0, 4.0), (3.0, 4.0)]);
        assert_eq!(line, [(1.0, 2.0), (3.0, 4.0)]);
    }

    #[test]
    fn nib_polygons_are_mirrored_segment_hulls() {
        let stroke = ScriptStroke {
            points: vec![(0.0, 0.0), (0.0, 2.0)],
            weight: 1.0,
        };
        let polygons = nib_glyph_polygons(std::slice::from_ref(&stroke), 2.0, 0.0);
        assert_eq!(polygons.len(), 1);
        let (c, s) = (RING_SCRIPT_NIB_ANGLE.cos(), RING_SCRIPT_NIB_ANGLE.sin());
        // The nib's ends at both skeleton points, X mirrored.
        close_points(
            &polygons[0],
            &[(c, -s), (-c, s), (-c, 2.0 + s), (c, 2.0 - s)],
        );
        // A light stroke never gets shorter than the nib is thick.
        let light = ScriptStroke {
            weight: 0.1,
            ..stroke
        };
        let polygons = nib_glyph_polygons(&[light], 2.0, 1.0);
        let reach = polygons[0].iter().map(|p| p.0).fold(f64::MIN, f64::max);
        close(reach, 0.5 * c + 0.5 * s);
    }

    #[test]
    fn layout_justifies_words_like_script_ring_layout() {
        let widths = [
            3.0, 4.0, 5.0, 3.0, 4.0, 5.0, 3.0, 4.0, 5.0, 3.0, 4.0, 5.0, 3.0, 4.0, 5.0, 6.0, 6.0,
            6.0, 6.0, 6.0,
        ];
        let overflowing = script_ring_layout(&widths, 10.0, 0.5, 2.0, 7, 6);
        let expected = [
            0.15, 0.5, 0.95, 1.35, 1.7, 2.15, 2.55, 2.9, 3.35, 3.75, 4.1, 4.55, 4.95, 5.3, 5.75,
            6.3, 6.9, 7.5, 8.1,
        ];
        assert_eq!(overflowing.len(), expected.len());
        for (a, e) in overflowing.iter().zip(expected) {
            close(*a, e);
        }
        let roomy = script_ring_layout(&widths, 30.0, 0.5, 2.0, 7, 0);
        assert_eq!(roomy.len(), 20);
        close(roomy[3], 0.5);
        close(roomy[4], 1.3707963267948964);
        close(roomy[19], 5.429055647051356);
        let tight = script_ring_layout(&widths[..9], 4.0, 0.5, 2.0, 7, 3);
        let expected = [0.375, 1.25, 2.375, 3.375, 4.25, 5.375, 6.375, 7.25];
        assert_eq!(tight.len(), expected.len());
        for (a, e) in tight.iter().zip(expected) {
            close(*a, e);
        }
        assert!(script_ring_layout(&[], 10.0, 0.5, 2.0, 7, 6).is_empty());
    }

    #[test]
    fn subtracting_a_convex_hole_leaves_disjoint_convex_pieces() {
        let square = [(0.0, 0.0), (4.0, 0.0), (4.0, 4.0), (0.0, 4.0)];
        let hole = [(1.0, 1.0), (1.0, 3.0), (2.0, 3.0), (2.0, 1.0)];
        let pieces = subtract_convex(&square, &hole);
        assert!(pieces.len() >= 2, "{pieces:?}");
        let total: f64 = pieces.iter().map(|p| polygon_area(p).abs()).sum();
        close(total, 16.0 - 2.0);
        for piece in &pieces {
            // Convex: every turn has the same sign.
            let n = piece.len();
            let turns: Vec<f64> = (0..n)
                .map(|i| {
                    let (a, b, c) = (piece[i], piece[(i + 1) % n], piece[(i + 2) % n]);
                    (b.0 - a.0) * (c.1 - b.1) - (b.1 - a.1) * (c.0 - b.0)
                })
                .collect();
            assert!(turns.iter().all(|t| *t >= -1e-12) || turns.iter().all(|t| *t <= 1e-12));
        }
        // A cutter that misses leaves the subject whole; one that covers it
        // leaves nothing.
        let far = [(9.0, 9.0), (10.0, 9.0), (10.0, 10.0)];
        assert_eq!(subtract_convex(&square, &far), [square.to_vec()]);
        let cover = [(-1.0, -1.0), (5.0, -1.0), (5.0, 5.0), (-1.0, 5.0)];
        assert!(subtract_convex(&square, &cover).is_empty());
        close(polygon_area(&square), 16.0);
        close(polygon_area(&hole), -2.0);
    }
}
