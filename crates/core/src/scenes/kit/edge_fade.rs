//! The mini edge fade (`applyMiniEdgeFade` / `miniEdgeFadeGradient`,
//! `render-loop.js`). The JS masks the finished frame with a
//! `destination-in` radial gradient; here the same alpha ramp is a pure
//! function multiplied into every primitive (see
//! [`FrameBuilder`](super::frame::FrameBuilder)).

/// Where the fade starts, as a fraction of the short side.
pub const MINI_EDGE_FADE_INNER: f64 = 0.41;
/// Where everything is transparent, as a fraction of the short side.
pub const MINI_EDGE_FADE_OUTER: f64 = 0.48;
/// Native only: pieces a line is cut into where it crosses the fade ring,
/// so its alpha steps down along the way.
pub const EDGE_FADE_PIECES: usize = 4;
/// Native only: radial images that reach past the fade are baked with the
/// fade folded in, at this ratio step of `fade radius / image radius`
/// (same 3% step as `WALLPAPER_DISC_GLOW_STEP`).
pub const RADIAL_EDGE_FADE_STEP: f64 = 1.03;

/// The mask alpha at `u = distance / outer fade radius` (`0` outside).
pub fn edge_fade_profile(u: f64) -> f64 {
    // `miniEdgeFadeGradient`: opaque to the inner stop, then 0.84, 0.5,
    // 0.16 at a quarter, half and three quarters of the way, 0 at the end.
    let inner = MINI_EDGE_FADE_INNER / MINI_EDGE_FADE_OUTER;
    let at = |step: f64| inner + (1.0 - inner) * step;
    let stops = [
        (0.0, 1.0),
        (inner, 1.0),
        (at(0.25), 0.84),
        (at(0.5), 0.5),
        (at(0.75), 0.16),
        (1.0, 0.0),
    ];
    if u.is_nan() || u >= 1.0 {
        return 0.0;
    }
    if u <= inner {
        return 1.0;
    }
    stops
        .windows(2)
        .find(|pair| u <= pair[1].0)
        .map_or(0.0, |pair| {
            let ((a, alpha_a), (b, alpha_b)) = (pair[0], pair[1]);
            alpha_a + (alpha_b - alpha_a) * (u - a) / (b - a)
        })
}

/// The mask alpha `distance` logical pixels from the centre of a frame whose
/// short side is `min_d`.
pub fn edge_fade(distance: f64, min_d: f64) -> f64 {
    let outer = min_d * MINI_EDGE_FADE_OUTER;
    if outer <= 0.0 {
        return 0.0;
    }
    edge_fade_profile(distance / outer)
}

/// The fade step a centred radial image of `radius_px` needs, or `None` when
/// it ends before the fade starts (so the plain image is exact).
pub fn radial_edge_fade_step(radius_px: f64, min_d: f64) -> Option<i16> {
    if radius_px <= min_d * MINI_EDGE_FADE_INNER {
        return None;
    }
    let ratio = min_d * MINI_EDGE_FADE_OUTER / radius_px;
    let step = (ratio.ln() / RADIAL_EDGE_FADE_STEP.ln()).round();
    // An empty frame (ratio 0) fades everything: the lowest step does too.
    Some(step.clamp(f64::from(i16::MIN), f64::from(i16::MAX)) as i16)
}

/// The fade radius, relative to an image's own radius, that `step` stands for.
pub fn radial_edge_fade_ratio(step: i16) -> f64 {
    RADIAL_EDGE_FADE_STEP.powi(i32::from(step))
}

/// A stretch `t0..t1` of a line (parameter along it) and its fade.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct FadedPiece {
    pub t0: f64,
    pub t1: f64,
    pub fade: f64,
}

/// The most cuts [`fade_line`] makes along a line: the two ends of its
/// stretch inside the outer radius, plus at most the two points where it
/// crosses the inner radius (each kept only strictly between those ends).
const MAX_CUTS: usize = 4;

/// The most pieces [`fade_line`] cuts a line into. Its [`MAX_CUTS`] cuts
/// bound the stretches between them to `MAX_CUTS - 1`; a stretch yields
/// one piece (inside the inner radius) or at most [`EDGE_FADE_PIECES`]
/// (through the ring, the hidden ones dropped), whatever its length or
/// the line's ends: a zero-length or non-finite line, one wholly inside
/// or outside, or `min_d` 0 makes fewer. Geometrically the middle stretch
/// lies inside the inner radius, so a line makes at most `2 *
/// EDGE_FADE_PIECES + 1`; but a line all but tangent to the inner radius
/// can see its middle stretch's midpoint rounded just outside it, so the
/// capacity takes the count that holds for any classification.
const MAX_FADED_PIECES: usize = (MAX_CUTS - 1) * EDGE_FADE_PIECES;

/// The pieces of one [`fade_line`], in order along the line, without an
/// allocation (it runs for every line of every frame); a slice of
/// [`FadedPiece`]s.
#[derive(Clone, Copy, Debug)]
pub(crate) struct FadedPieces {
    pieces: [FadedPiece; MAX_FADED_PIECES],
    len: usize,
}

impl FadedPieces {
    fn push(&mut self, piece: FadedPiece) {
        // Never full ([`MAX_FADED_PIECES`]); were it, the release build
        // drops the piece rather than panic while a frame is built.
        debug_assert!(self.len < MAX_FADED_PIECES, "fade_line overflow");
        if let Some(slot) = self.pieces.get_mut(self.len) {
            *slot = piece;
            self.len += 1;
        }
    }
}

impl std::ops::Deref for FadedPieces {
    type Target = [FadedPiece];

    fn deref(&self) -> &[FadedPiece] {
        &self.pieces[..self.len]
    }
}

/// Cuts the line `a -> b` (relative to the fade centre) at the outer fade
/// radius and into [`EDGE_FADE_PIECES`] pieces wherever it runs through the
/// fade ring. Stretches inside the inner radius stay whole with fade 1.
pub(crate) fn fade_line(a: (f64, f64), b: (f64, f64), min_d: f64) -> FadedPieces {
    let outer = min_d * MINI_EDGE_FADE_OUTER;
    let inner = min_d * MINI_EDGE_FADE_INNER;
    let d = (b.0 - a.0, b.1 - a.1);
    let at = |t: f64| (a.0 + d.0 * t).hypot(a.1 + d.1 * t);
    let mut pieces = FadedPieces {
        pieces: [FadedPiece {
            t0: 0.0,
            t1: 0.0,
            fade: 0.0,
        }; MAX_FADED_PIECES],
        len: 0,
    };
    let Some((start, end)) = inside_circle(a, d, outer) else {
        return pieces;
    };
    // `start`, the inner radius's cuts strictly between, `end`.
    let mut cuts = [start; MAX_CUTS];
    let mut cut_count = 1;
    if let Some((t0, t1)) = inside_circle(a, d, inner) {
        for t in [t0, t1] {
            if t > start && t < end {
                cuts[cut_count] = t;
                cut_count += 1;
            }
        }
    }
    cuts[cut_count] = end;
    cut_count += 1;
    for pair in cuts[..cut_count].windows(2) {
        let (s, e) = (pair[0], pair[1]);
        if e <= s {
            continue;
        }
        if at((s + e) / 2.0) <= inner {
            pieces.push(FadedPiece {
                t0: s,
                t1: e,
                fade: 1.0,
            });
            continue;
        }
        let step = (e - s) / EDGE_FADE_PIECES as f64;
        for i in 0..EDGE_FADE_PIECES {
            let t0 = s + step * i as f64;
            let t1 = if i + 1 == EDGE_FADE_PIECES {
                e
            } else {
                t0 + step
            };
            let fade = edge_fade(at((t0 + t1) / 2.0), min_d);
            if fade > 0.0 {
                pieces.push(FadedPiece { t0, t1, fade });
            }
        }
    }
    pieces
}

/// The stretch of `a + t * d`, `t` in `0..=1`, within `radius` of the origin.
fn inside_circle(a: (f64, f64), d: (f64, f64), radius: f64) -> Option<(f64, f64)> {
    if radius <= 0.0 {
        return None;
    }
    let qa = d.0 * d.0 + d.1 * d.1;
    let qb = 2.0 * (a.0 * d.0 + a.1 * d.1);
    let qc = a.0 * a.0 + a.1 * a.1 - radius * radius;
    if qa <= f64::EPSILON {
        return (qc <= 0.0).then_some((0.0, 1.0));
    }
    let disc = qb * qb - 4.0 * qa * qc;
    if disc < 0.0 {
        return None;
    }
    let root = disc.sqrt();
    let t0 = ((-qb - root) / (2.0 * qa)).max(0.0);
    let t1 = ((-qb + root) / (2.0 * qa)).min(1.0);
    (t0 < t1).then_some((t0, t1))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-9, "{a} != {b}");
    }

    #[test]
    fn fade_follows_the_gradient_stops() {
        for (distance, alpha) in [
            (0.0, 1.0),
            (50.0, 1.0),
            (98.4, 1.0),
            (100.0, 0.9390476190476184),
            (104.7, 0.67),
            (106.8, 0.5),
            (110.0, 0.24095238095238009),
            (115.2, 0.0),
            (130.0, 0.0),
        ] {
            close(edge_fade(distance, 240.0), alpha);
        }
        close(edge_fade(85.0, 200.0), 0.862857142857143);
        close(edge_fade(0.0, 0.0), 0.0);
    }

    #[test]
    fn radial_images_inside_the_fade_need_no_step() {
        assert_eq!(radial_edge_fade_step(64.0, 240.0), None);
        let step = radial_edge_fade_step(197.8, 240.0).expect("reaches the fade");
        let ratio = radial_edge_fade_ratio(step);
        assert!((ratio - 115.2 / 197.8).abs() < 0.02 * ratio, "{ratio}");
    }

    #[test]
    fn a_line_is_cut_at_the_outer_radius_and_fades_in_pieces() {
        let pieces = fade_line((0.0, 0.0), (200.0, 0.0), 240.0);
        assert_eq!(pieces.len(), 1 + EDGE_FADE_PIECES);
        close(pieces[0].t0, 0.0);
        close(pieces[0].t1, 98.4 / 200.0);
        close(pieces[0].fade, 1.0);
        close(pieces.last().unwrap().t1, 115.2 / 200.0);
        for pair in pieces.windows(2) {
            close(pair[0].t1, pair[1].t0);
            assert!(pair[1].fade < pair[0].fade);
        }
        assert!(fade_line((120.0, 0.0), (200.0, 50.0), 240.0).is_empty());
    }

    #[test]
    fn no_line_makes_more_pieces_than_the_bound_and_they_run_in_order() {
        let min_d = 240.0;
        let inner = min_d * MINI_EDGE_FADE_INNER;
        let outer = min_d * MINI_EDGE_FADE_OUTER;
        // `(a, b, min_d)`.
        type Line = ((f64, f64), (f64, f64), f64);
        let mut lines: Vec<Line> = Vec::new();
        // Tangent to each radius and grazing it from either side, across
        // and along the line.
        for radius in [inner, outer] {
            for margin in [0.0, 1e-12, -1e-12, 1e-9, -1e-9, 1e-6, -1e-6] {
                let y = radius + margin;
                lines.push(((-200.0, y), (200.0, y), min_d));
                lines.push(((-200.0, y), (0.0, y), min_d));
                lines.push(((0.0, y), (200.0, y), min_d));
                lines.push(((y, -200.0), (y, 200.0), min_d));
                lines.push(((-1e6, y), (1e6, y), min_d));
            }
        }
        // Through the centre, zero length, wholly inside or outside,
        // huge, non-finite, and an empty frame.
        lines.extend([
            ((-200.0, 0.0), (200.0, 0.0), min_d),
            ((-200.0, -200.0), (200.0, 200.0), min_d),
            ((0.0, 0.0), (0.0, 0.0), min_d),
            ((105.0, 0.0), (105.0, 0.0), min_d),
            ((10.0, 10.0), (-20.0, 30.0), min_d),
            ((300.0, 0.0), (0.0, 300.0), min_d),
            ((-1e300, 1.0), (1e300, 1.0), min_d),
            ((f64::NAN, 0.0), (10.0, 0.0), min_d),
            ((f64::INFINITY, 0.0), (0.0, 0.0), min_d),
            ((f64::NEG_INFINITY, 5.0), (f64::INFINITY, 5.0), min_d),
            ((-200.0, 0.0), (200.0, 0.0), 0.0),
            ((-200.0, 0.0), (200.0, 0.0), f64::NAN),
        ]);
        // A fixed-seed sweep over and round the fade ring.
        let mut state = 0x9e37_79b9_7f4a_7c15_u64;
        let mut next = || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            (state >> 11) as f64 / (1u64 << 53) as f64 * 400.0 - 200.0
        };
        for _ in 0..20_000 {
            lines.push(((next(), next()), (next(), next()), min_d));
        }
        let mut seen_most = 0;
        for (a, b, min_d) in lines {
            let pieces = fade_line(a, b, min_d);
            assert!(pieces.len() <= MAX_FADED_PIECES, "{a:?} {b:?}");
            seen_most = seen_most.max(pieces.len());
            for piece in pieces.iter() {
                assert!(
                    0.0 <= piece.t0 && piece.t0 < piece.t1 && piece.t1 <= 1.0,
                    "{a:?} {b:?} {piece:?}"
                );
                assert!(piece.fade > 0.0 && piece.fade <= 1.0, "{a:?} {b:?}");
            }
            for pair in pieces.windows(2) {
                // Where the previous ended, or past a hidden gap. A ring
                // piece ends at `t0 + step` and the next starts at `s +
                // step * (i + 1)`: the two roundings may differ by an ulp
                // (a `t` is at most 1).
                assert!(
                    pair[1].t0 >= pair[0].t1 - 2.0 * f64::EPSILON,
                    "{a:?} {b:?} {pair:?}"
                );
            }
        }
        assert_eq!(seen_most, 2 * EDGE_FADE_PIECES + 1);
    }

    #[test]
    fn a_chord_through_the_ring_fades_at_both_ends() {
        let pieces = fade_line((-200.0, 50.0), (200.0, 50.0), 240.0);
        assert_eq!(pieces.len(), 2 * EDGE_FADE_PIECES + 1);
        let inner = &pieces[EDGE_FADE_PIECES];
        close(inner.fade, 1.0);
        assert!(pieces[0].fade < 0.5 && pieces.last().unwrap().fade < 0.5);
    }
}
