//! Glowing lines (`drawGlowSegments`, `layers.js` of Raphael and
//! Processing): a batch of round-capped strokes with a canvas
//! `shadowBlur`, drawn natively as [`GLOW_FALLBACK_LAYERS`] wider, fainter
//! strokes under the line. [`GlowStyle`] holds what the two scenes set
//! differently: the colours and whether widths go through `structurePx`.

use super::frame::{FrameBuilder, LineCap, Rgb, SceneLine, ScenePoint};
use super::math::normal_cdf;

/// Native only: the `shadowBlur` fallback of a glowing line, nested wider
/// and fainter strokes under it, widest first. Each entry is the outer edge
/// of one band of the canvas shadow, as its distance past the stroke's half
/// width in sigmas of the shadow's Gaussian (`blur / 2`); each band takes
/// the shadow's mean across it ([`glow_fallback_strokes`]), so together
/// they step down like the JS glow, within about 0.02 alpha.
pub const GLOW_FALLBACK_LAYERS: [f64; 4] = [2.6, 1.6, 0.95, 0.4];

/// The look of one scene's glowing lines: `strokeStyle` colour, the
/// `shadowColor` as colour plus alpha, and how a line width and a blur in
/// JS pixels become the drawn ones.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlowStyle {
    /// `CENTRAL_RAY_STROKE_COLOR`.
    pub stroke: Rgb,
    /// `CENTRAL_RAY_GLOW_COLOR` (`rgba(…, alpha)`).
    pub glow: (Rgb, f64),
    /// `Some(min(W, H) / 1440)` when the scene passes widths and blurs
    /// through `structurePx` (Processing's mini: `lineWidth =
    /// structurePx(width, 0.5)`, `shadowBlur = structurePx(blur, 1)`);
    /// `None` uses them as given (Raphael).
    pub structure_scale: Option<f64>,
}

impl GlowStyle {
    /// The stroke width drawn for a JS `width`.
    pub fn line_width(&self, width: f64) -> f64 {
        match self.structure_scale {
            None => width,
            Some(scale) => f64::max(0.5, width * scale),
        }
    }

    /// The `shadowBlur` drawn for a JS `blur`.
    pub fn blur(&self, blur: f64) -> f64 {
        match self.structure_scale {
            None => blur,
            Some(scale) => f64::max(1.0, blur * scale),
        }
    }
}

/// The canvas shadow of a straight stroke of `half_width` pixels across it,
/// `x` pixels from its centre line: the stroke blurred with a Gaussian of
/// `sigma`, per unit of shadow alpha.
pub fn line_shadow(x: f64, half_width: f64, sigma: f64) -> f64 {
    if sigma <= 0.0 {
        return if x.abs() <= half_width { 1.0 } else { 0.0 };
    }
    normal_cdf((x + half_width) / sigma) - normal_cdf((x - half_width) / sigma)
}

/// The mean of [`line_shadow`] for `x` from `from` to `to`.
fn line_shadow_mean(from: f64, to: f64, half_width: f64, sigma: f64) -> f64 {
    if sigma <= 0.0 || to <= from {
        return line_shadow((from + to) / 2.0, half_width, sigma);
    }
    // The integral of the normal distribution function: t P(t) + p(t).
    let integral = |t: f64| t * normal_cdf(t) + (-t * t / 2.0).exp() / std::f64::consts::TAU.sqrt();
    let at =
        |x: f64| sigma * (integral((x + half_width) / sigma) - integral((x - half_width) / sigma));
    (at(to) - at(from)) / (to - from)
}

/// The strokes, widest first, that draw the `shadowBlur` of a line
/// `width_px` wide (final pixels) whose shadow alpha is `alpha` (line alpha
/// times shadow colour alpha), as `(width_px, alpha)`: one per
/// [`GLOW_FALLBACK_LAYERS`] band, each alpha chosen so the bands stacked
/// with alpha-over reach the shadow's mean across the band, which keeps the
/// glow's light.
pub fn glow_fallback_strokes(
    width_px: f64,
    blur_px: f64,
    alpha: f64,
) -> [(f64, f64); GLOW_FALLBACK_LAYERS.len()] {
    let half_width = width_px / 2.0;
    let sigma = blur_px / 2.0;
    let mut below = 0.0;
    std::array::from_fn(|i| {
        let outer = GLOW_FALLBACK_LAYERS[i];
        let inner = GLOW_FALLBACK_LAYERS.get(i + 1).copied().unwrap_or(0.0);
        let (from, to) = (half_width + inner * sigma, half_width + outer * sigma);
        let target = (alpha * line_shadow_mean(from, to, half_width, sigma)).clamp(0.0, 0.999);
        // Over what the wider strokes already lay: 1 - (1 - below)(1 - a).
        let layer = (1.0 - (1.0 - target) / (1.0 - below)).max(0.0);
        below = target.max(below);
        (2.0 * (half_width + outer * sigma), layer)
    })
}

/// `drawGlowSegments` (mini): the glow fallback layers, then the line, in
/// `style`'s colours with round caps. `width` and `blur` are the JS
/// arguments; [`GlowStyle::line_width`] and [`GlowStyle::blur`] turn them
/// into what is drawn.
pub fn draw_glow_segments<I>(
    builder: &mut FrameBuilder<I>,
    style: &GlowStyle,
    lines: &[(ScenePoint, ScenePoint)],
    width: f64,
    alpha: f64,
    blur: f64,
) {
    let width = style.line_width(width);
    let blur = style.blur(blur);
    let (glow_color, glow_alpha) = style.glow;
    let zoom = builder.zoom();
    let with_alpha = |alpha: f64| -> Vec<SceneLine> {
        lines
            .iter()
            .map(|&(from, to)| SceneLine { from, to, alpha })
            .collect()
    };
    // `shadowBlur` is not zoomed: the bands are laid out in final pixels.
    for (width_px, layer_alpha) in glow_fallback_strokes(width * zoom, blur, alpha * glow_alpha) {
        builder.segments(
            glow_color,
            width_px / zoom,
            LineCap::Round,
            &with_alpha(layer_alpha),
        );
    }
    builder.segments(style.stroke, width, LineCap::Round, &with_alpha(alpha));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scenes::kit::frame::Op;

    const STYLE: GlowStyle = GlowStyle {
        stroke: Rgb::new(236, 253, 255),
        glow: (Rgb::new(145, 230, 255), 0.9),
        structure_scale: None,
    };

    #[test]
    fn structure_px_scales_widths_and_blurs_with_their_floors() {
        // `structurePx(px, floor) = max(floor, px * minD / 1440)` at 288 px.
        let style = GlowStyle {
            structure_scale: Some(288.0 / 1440.0),
            ..STYLE
        };
        assert_eq!(style.line_width(1.45), 0.5);
        assert!((style.line_width(5.0) - 1.0).abs() < 1e-12);
        assert_eq!(style.blur(4.0), 1.0);
        assert!((style.blur(6.0) - 1.2000000000000002).abs() < 1e-12);
        assert_eq!(STYLE.line_width(0.2), 0.2);
        assert_eq!(STYLE.blur(0.5), 0.5);
    }

    #[test]
    fn a_glowing_line_is_drawn_in_its_styles_colours_at_its_scaled_width() {
        let style = GlowStyle {
            structure_scale: Some(2.0),
            ..STYLE
        };
        let mut builder = FrameBuilder::<()>::new(400.0, 400.0, 1.0);
        draw_glow_segments(
            &mut builder,
            &style,
            &[((170.0, 200.0), (230.0, 200.0))],
            1.5,
            0.5,
            3.0,
        );
        let ops = builder.finish().ops;
        assert_eq!(ops.len(), GLOW_FALLBACK_LAYERS.len() + 1);
        let strokes = glow_fallback_strokes(3.0, 6.0, 0.5 * 0.9);
        for (op, (width, alpha)) in ops.iter().zip(strokes) {
            let Op::Segments {
                color,
                width: drawn,
                segments,
            } = op
            else {
                panic!("{op:?}");
            };
            assert_eq!(*color, Rgb::new(145, 230, 255));
            assert!((f64::from(*drawn) - width).abs() < 1e-5);
            assert!((f64::from(segments[0].alpha) - alpha).abs() < 1e-6);
        }
        let Some(Op::Segments {
            color,
            width,
            segments,
        }) = ops.last()
        else {
            panic!("{ops:?}");
        };
        assert_eq!(*color, Rgb::new(236, 253, 255));
        assert_eq!(*width, 3.0);
        assert_eq!(segments[0].alpha, 0.5);
        assert!(segments[0].round_from && segments[0].round_to);
    }
}
