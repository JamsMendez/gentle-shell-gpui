//! CPU raster helpers the Companion scenes bake their images with: an RGBA
//! [`Bitmap`], radial-gradient discs ([`radial_bake`]), canvas
//! `shadowBlur` glows ([`shadow_bake`], a Gaussian of sigma `blur / 2` as
//! three box passes per axis), and the JS `lighter` sum ([`add_light`]).

use super::frame::Rgb;

/// An 8-bit RGBA image, row-major from the top-left pixel, with straight
/// (not premultiplied) alpha: `rgba[4 * (y * width + x) ..][..4]` is
/// `[r, g, b, a]`. The app converts it to whatever its renderer needs.
/// Transparent pixels keep the image's colour, so filtering never darkens
/// an edge.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Bitmap {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl Bitmap {
    /// A `side x side` image of `color`, alpha from `alpha` per pixel
    /// (clamped to `0..=1`).
    pub(crate) fn square(side: u32, color: Rgb, alpha: impl Fn(u32, u32) -> f64) -> Self {
        let mut rgba = Vec::with_capacity(4 * side as usize * side as usize);
        for y in 0..side {
            for x in 0..side {
                let a = (alpha(x, y).clamp(0.0, 1.0) * 255.0).round() as u8;
                rgba.extend_from_slice(&[color.r, color.g, color.b, a]);
            }
        }
        Self {
            width: side,
            height: side,
            rgba,
        }
    }

    /// `[r, g, b, a]` at `(x, y)`.
    pub fn pixel(&self, x: u32, y: u32) -> [u8; 4] {
        let at = 4 * (y as usize * self.width as usize + x as usize);
        [
            self.rgba[at],
            self.rgba[at + 1],
            self.rgba[at + 2],
            self.rgba[at + 3],
        ]
    }
}

/// Side of every radial bake (the radial gradients and the base disc).
pub const RADIAL_BAKE_SIDE: u32 = 256;
/// Largest side of a glow bake; a larger bake is drawn at a reduced scale
/// (a blur is smooth, so it loses nothing visible).
pub const GLOW_BAKE_MAX_SIDE: u32 = 256;
/// Box passes per axis approximating the Gaussian.
pub(crate) const BOX_BLUR_PASSES: usize = 3;

/// Layers added as the JS `lighter` does, as one straight-alpha pixel that
/// paints their light with plain alpha-over. Over black (`beneath` zero) it
/// paints the clamped sum of the premultiplied layers, at the alpha the
/// layers need: their joint coverage (`1 - product(1 - a)`), or the sum's
/// brightest channel where that is more, so no channel needs more than 255.
///
/// `beneath` (`0..=1` RGB) estimates the light the pixel covers: the pixel
/// adds back what its alpha hides of it, aiming at `min(1, beneath + sum)`.
/// Reaching that exactly can take more alpha, which leaves less of the real
/// light beneath showing; `trust` (`0..=1`) is how far the alpha goes from
/// what the layers need towards that. A transparent pixel keeps `fallback`.
pub fn add_light(layers: &[(Rgb, f64)], beneath: [f64; 3], trust: f64, fallback: Rgb) -> [u8; 4] {
    let mut sum = [0.0_f64; 3];
    let mut clear = 1.0;
    for &(color, alpha) in layers {
        let alpha = alpha.clamp(0.0, 1.0);
        for (total, channel) in sum.iter_mut().zip([color.r, color.g, color.b]) {
            *total += f64::from(channel) / 255.0 * alpha;
        }
        clear *= 1.0 - alpha;
    }
    let beneath = beneath.map(|channel| channel.clamp(0.0, 1.0));
    let target: [f64; 3] = std::array::from_fn(|c| (beneath[c] + sum[c]).min(1.0));
    let own = (1.0 - clear).max(sum.iter().copied().fold(0.0, f64::max).min(1.0));
    // `color + (1 - alpha) * beneath = target` with `color <= alpha`.
    let exact = (0..3)
        .filter(|&c| beneath[c] < 1.0)
        .map(|c| (target[c] - beneath[c]) / (1.0 - beneath[c]))
        .fold(own, f64::max);
    let alpha = ((own + (exact - own) * trust.clamp(0.0, 1.0)).clamp(0.0, 1.0) * 255.0).round();
    if alpha <= 0.0 {
        return [fallback.r, fallback.g, fallback.b, 0];
    }
    let a = alpha / 255.0;
    let [r, g, b] = std::array::from_fn(|c| {
        let color = (target[c] - (1.0 - a) * beneath[c]).clamp(0.0, a);
        (color / a * 255.0).round().min(255.0) as u8
    });
    [r, g, b, alpha as u8]
}

/// A unit-radius disc [`RADIAL_BAKE_SIDE`] wide: `alpha_at(distance /
/// radius)` at each pixel centre.
pub(crate) fn radial_bake(color: Rgb, alpha_at: impl Fn(f64) -> f64) -> Bitmap {
    let half = f64::from(RADIAL_BAKE_SIDE) / 2.0;
    Bitmap::square(RADIAL_BAKE_SIDE, color, |x, y| {
        let dx = f64::from(x) + 0.5 - half;
        let dy = f64::from(y) + 0.5 - half;
        alpha_at(length(dx, dy) / half)
    })
}

/// Bitmap pixels laid over a bake's `2 * half_size` square, centred.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Grid {
    pub(crate) side: u32,
    /// Bitmap pixels per bake pixel.
    pub(crate) scale: f64,
}

impl Grid {
    pub(crate) fn new(side: u32, half_size: f64) -> Self {
        Self {
            side,
            scale: f64::from(side) / (2.0 * half_size),
        }
    }

    /// The centre of bitmap pixel `(x, y)` in bake pixels from the centre.
    pub(crate) fn centre_of(self, x: u32, y: u32) -> (f64, f64) {
        let half = f64::from(self.side) / 2.0;
        (
            (f64::from(x) + 0.5 - half) / self.scale,
            (f64::from(y) + 0.5 - half) / self.scale,
        )
    }

    /// How much of a pixel `distance` bake pixels from a stroke's centre
    /// line a stroke of `width` covers: the band's overlap with the
    /// pixel's one-pixel span across the line, so a hairline keeps its ink.
    pub(crate) fn stroke_coverage(self, distance: f64, width: f64) -> f64 {
        let distance = distance * self.scale;
        let half_width = width * self.scale / 2.0;
        ((distance + half_width).min(0.5) - (distance - half_width).max(-0.5)).clamp(0.0, 1.0)
    }
}

/// A canvas shadow: `coverage(grid, x, y)` (in bake pixels from the centre)
/// sampled at every pixel centre, blurred with sigma `blur / 2`, tinted
/// `color`; [`GLOW_BAKE_MAX_SIDE`] at most.
pub(crate) fn shadow_bake(
    half_size: f64,
    blur: f64,
    color: Rgb,
    coverage: impl Fn(Grid, f64, f64) -> f64,
) -> Bitmap {
    if !(half_size.is_finite() && half_size > 0.0) {
        return Bitmap::square(1, color, |_, _| 0.0);
    }
    let side = (2.0 * half_size)
        .ceil()
        .clamp(1.0, f64::from(GLOW_BAKE_MAX_SIDE)) as u32;
    let grid = Grid::new(side, half_size);
    let n = side as usize;
    let mut alpha = vec![0.0_f32; n * n];
    for y in 0..side {
        for x in 0..side {
            let (bx, by) = grid.centre_of(x, y);
            alpha[y as usize * n + x as usize] = coverage(grid, bx, by) as f32;
        }
    }
    gaussian_blur(&mut alpha, n, blur / 2.0 * grid.scale);
    Bitmap::square(side, color, |x, y| {
        f64::from(alpha[y as usize * n + x as usize])
    })
}

/// Blurs the `side x side` `values` (zero outside) with a Gaussian of
/// `sigma` pixels, as [`BOX_BLUR_PASSES`] box blurs along each axis.
pub(crate) fn gaussian_blur(values: &mut [f32], side: usize, sigma: f64) {
    let radii = box_radii(sigma);
    if radii.iter().all(|r| *r == 0) {
        return;
    }
    let mut scratch = vec![0.0_f32; values.len()];
    for _axis in 0..2 {
        for &radius in &radii {
            box_blur_rows(values, &mut scratch, side, radius);
        }
        transpose(values, &mut scratch, side);
    }
}

/// The box radii whose passes add up to a Gaussian of `sigma`
/// (the widths `w` with `sum (w^2 - 1) / 12 = sigma^2`).
pub(crate) fn box_radii(sigma: f64) -> [usize; BOX_BLUR_PASSES] {
    if !(sigma.is_finite() && sigma > 0.0) {
        return [0; BOX_BLUR_PASSES];
    }
    let n = BOX_BLUR_PASSES as f64;
    let variance = 12.0 * sigma * sigma;
    let ideal = (variance / n + 1.0).sqrt();
    let mut lower = ideal.floor().max(1.0);
    if lower % 2.0 == 0.0 {
        lower -= 1.0;
    }
    let lower_count =
        ((variance - n * lower * lower - 4.0 * n * lower - 3.0 * n) / (-4.0 * lower - 4.0)).round();
    std::array::from_fn(|i| {
        let width = if (i as f64) < lower_count {
            lower
        } else {
            lower + 2.0
        };
        ((width - 1.0) / 2.0) as usize
    })
}

/// One box blur of `radius` along every row, zero outside.
fn box_blur_rows(values: &mut [f32], scratch: &mut [f32], side: usize, radius: usize) {
    if radius == 0 {
        return;
    }
    let norm = 1.0 / (2 * radius + 1) as f64;
    let mut prefix = vec![0.0_f64; side + 1];
    for (row, out) in values
        .chunks_exact(side)
        .zip(scratch.chunks_exact_mut(side))
    {
        for (i, v) in row.iter().enumerate() {
            prefix[i + 1] = prefix[i] + f64::from(*v);
        }
        for (x, o) in out.iter_mut().enumerate() {
            let hi = (x + radius + 1).min(side);
            let lo = x.saturating_sub(radius);
            *o = ((prefix[hi] - prefix[lo]) * norm) as f32;
        }
    }
    values.copy_from_slice(scratch);
}

/// Swaps rows and columns of the square `values`.
fn transpose(values: &mut [f32], scratch: &mut [f32], side: usize) {
    for y in 0..side {
        for x in 0..side {
            scratch[x * side + y] = values[y * side + x];
        }
    }
    values.copy_from_slice(scratch);
}

/// `|(x, y)|` (a plain square root: `hypot`'s overflow care is not needed
/// here and costs several times more per pixel).
pub(crate) fn length(x: f64, y: f64) -> f64 {
    (x * x + y * y).sqrt()
}

/// The squared distance from `p` to the segment `a -> b`.
pub(crate) fn distance_sq_to_segment(p: (f64, f64), a: (f64, f64), b: (f64, f64)) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let length_sq = dx * dx + dy * dy;
    let t = if length_sq > 0.0 {
        (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / length_sq).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let (ex, ey) = (p.0 - a.0 - t * dx, p.1 - a.1 - t * dy);
    ex * ex + ey * ey
}
