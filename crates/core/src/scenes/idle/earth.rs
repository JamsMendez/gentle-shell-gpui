//! The Idle scene's Earth (`earth.js`): noise tables, the equirectangular
//! texture, the globe raster, its rim light and flare.
//!
//! The mini path of `drawEarth`, at the centre of the frame (no zoom):
//!
//! - **Globe**: `renderEarthGrayPixels` (the grayscale fast path, which is
//!   byte-identical to the reference loop) over the one-time
//!   equirectangular bake ([`equirect_texture`]), quantized to whole
//!   texels of longitude ([`EARTH_LONGITUDE_STEPS`] per turn) so the app's
//!   image atlas does not churn every frame. Stamped as
//!   [`EarthImage::Globe`].
//! - **Rim light**: the 90 radial-gradient segments of `paintEarthRim`,
//!   screen-fixed, baked once per size as [`EarthImage::Rim`].
//! - **Flare**: `drawSpark` lives with the scene's light (`idle::light`);
//!   [`draw`] returns its per-frame arguments ([`EarthFlare`]) for the
//!   caller to paint right after the rim.

use std::f64::consts::{PI, TAU};
use std::sync::OnceLock;

use crate::scenes::kit::frame::{FrameBuilder, Rgb, ScenePoint};
use crate::scenes::kit::math::{Mulberry32, clamp01, mix, smoothstep};
use crate::scenes::kit::raster::Bitmap;

/// The globe's radius over the scene basis.
pub const EARTH_RADIUS_FRACTION: f64 = 0.2237;
/// Radians of longitude at `t = 0`.
pub const EARTH_LONGITUDE: f64 = 0.0;
/// Degrees per second the surface turns (longitude advances).
pub const EARTH_ROTATION_DEGREES_PER_SECOND: f64 = 4.8;
/// The globe raster's largest side, in pixels.
pub const EARTH_TEXTURE_SIZE_MAX: f64 = 1024.0;
pub const EARTH_NOISE_SEED: u32 = 0x0e57_a71a;
/// The fractal-noise cutoff between ocean and land.
pub const EARTH_LAND_THRESHOLD: f64 = 0.50;
/// The cloud-noise cutoff for cloud cover.
pub const EARTH_CLOUD_THRESHOLD: f64 = 0.54;
pub const EARTH_OCEAN_COLOR_DEEP: [f64; 3] = [6.0, 6.0, 6.0];
pub const EARTH_OCEAN_COLOR_SHALLOW: [f64; 3] = [46.0, 46.0, 46.0];
pub const EARTH_LAND_COLOR: [f64; 3] = [70.0, 70.0, 70.0];
pub const EARTH_CLOUD_COLOR: [f64; 3] = [238.0, 238.0, 238.0];
pub const EARTH_TERMINATOR_SOFTNESS: f64 = 0.85;
pub const EARTH_NIGHT_FLOOR: f64 = 0.22;
pub const EARTH_DAY_BRIGHTNESS: f64 = 2.6;
/// `rgba(235,235,235,0.85)`.
pub const EARTH_RIM_LIGHT_COLOR: (Rgb, f64) = (Rgb::new(235, 235, 235), 0.85);
/// `rgba(255,255,255,0.95)`.
pub const EARTH_FLARE_COLOR: (Rgb, f64) = (Rgb::new(255, 255, 255), 0.95);
/// The flare's size over the scene basis.
pub const EARTH_FLARE_SIZE_FRACTION: f64 = 0.018;
/// The flare's ray length over the scene basis.
pub const EARTH_FLARE_RAY_LENGTH_FRACTION: f64 = 0.075;
/// Seconds of one fade-off-and-back-on cycle of the flare.
pub const EARTH_FLARE_BLINK_PERIOD_SECONDS: f64 = 3.5;
pub const EARTH_FLARE_BLINK_MIN_INTENSITY: f64 = 0.0;
pub const EARTH_EQUIRECT_HEIGHT: usize = 320;
pub const EARTH_EQUIRECT_WIDTH: usize = EARTH_EQUIRECT_HEIGHT * 2;

/// `config.js` scene fit, private copies for the mini basis (`miniRingBasis`).
const MINI_RING_RADIUS_FRACTION: f64 = 0.40;
const DISC_BORDER_OUTER_RADIUS_FRACTION: f64 = 0.792;
const SCENE_BASIS_MIN_PX: f64 = 10.0;

/// Native only: globe rasters per turn, one texel of the equirectangular
/// texture each (a step of 0.5625 degrees, 117 ms of spin).
pub const EARTH_LONGITUDE_STEPS: u16 = EARTH_EQUIRECT_WIDTH as u16;
/// Native only: the rim image's half side in globe radii (the rim's outer
/// edge, `1.035`, plus room for its anti-aliasing).
pub const EARTH_RIM_BAKE_HALF: f64 = 1.08;

/// The rim's radii in globe radii (`paintEarthRim`).
const RIM_INNER: f64 = 0.95;
const RIM_OUTER: f64 = 1.035;
const RIM_SEGMENT_COUNT: usize = 90;

/// The images the Earth stamps; [`bake`] renders each.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EarthImage {
    /// The lit globe turned to `longitude_step` of [`EARTH_LONGITUDE_STEPS`],
    /// `side_px` square (the JS `renderEarthFrame(size, longitude)`).
    Globe { longitude_step: u16, side_px: u16 },
    /// The rim light, `side_px` square, covering [`EARTH_RIM_BAKE_HALF`]
    /// globe radii each side of the centre.
    Rim { side_px: u16 },
}

/// `makeNoiseHash(seed)`: 4096 `Float32` values of `mulberry32(seed)`.
#[derive(Clone, Debug)]
pub struct NoiseHash {
    table: Box<[f32; 4096]>,
}

impl NoiseHash {
    pub fn new(seed: u32) -> Self {
        let mut random = Mulberry32::new(seed);
        let mut table = Box::new([0.0_f32; 4096]);
        for value in table.iter_mut() {
            *value = random.next_f64() as f32;
        }
        Self { table }
    }

    /// `hash3(x, y, z)` on integer lattice coordinates. The JS products and
    /// sum are exact doubles (well under 2^53 here), then `ToInt32` and
    /// `Math.abs(h) & 4095`.
    pub fn hash3(&self, x: i64, y: i64, z: i64) -> f32 {
        let left = x
            .wrapping_mul(374_761_393)
            .wrapping_add(y.wrapping_mul(668_265_263))
            .wrapping_add(z.wrapping_mul(2_147_483_647)) as i32;
        let right = x.wrapping_mul(2_246_822_519) as i32;
        self.table[((left ^ right).unsigned_abs() & 4095) as usize]
    }

    fn at(&self, x: f64, y: f64, z: f64) -> f64 {
        f64::from(self.hash3(x as i64, y as i64, z as i64))
    }

    /// `valueNoise3`: trilinear value noise with smoothstep blends.
    pub fn value_noise3(&self, x: f64, y: f64, z: f64) -> f64 {
        let (xi, yi, zi) = (x.floor(), y.floor(), z.floor());
        let (xf, yf, zf) = (x - xi, y - yi, z - zi);
        let u = smoothstep(0.0, 1.0, xf);
        let v = smoothstep(0.0, 1.0, yf);
        let w = smoothstep(0.0, 1.0, zf);
        let c000 = self.at(xi, yi, zi);
        let c100 = self.at(xi + 1.0, yi, zi);
        let c010 = self.at(xi, yi + 1.0, zi);
        let c110 = self.at(xi + 1.0, yi + 1.0, zi);
        let c001 = self.at(xi, yi, zi + 1.0);
        let c101 = self.at(xi + 1.0, yi, zi + 1.0);
        let c011 = self.at(xi, yi + 1.0, zi + 1.0);
        let c111 = self.at(xi + 1.0, yi + 1.0, zi + 1.0);
        let x00 = mix(c000, c100, u);
        let x10 = mix(c010, c110, u);
        let x01 = mix(c001, c101, u);
        let x11 = mix(c011, c111, u);
        let y0 = mix(x00, x10, v);
        let y1 = mix(x01, x11, v);
        mix(y0, y1, w)
    }

    /// `fractalNoise3`: `octaves` of [`Self::value_noise3`], normalized.
    pub fn fractal_noise3(&self, x: f64, y: f64, z: f64, octaves: u32) -> f64 {
        let (mut value, mut amplitude, mut frequency, mut total) = (0.0, 0.5, 1.0, 0.0);
        for _ in 0..octaves {
            value += amplitude * self.value_noise3(x * frequency, y * frequency, z * frequency);
            total += amplitude;
            amplitude *= 0.5;
            frequency *= 2.0;
        }
        value / total
    }
}

/// `EARTH_TERRAIN_HASH`.
pub fn terrain_hash() -> &'static NoiseHash {
    static HASH: OnceLock<NoiseHash> = OnceLock::new();
    HASH.get_or_init(|| NoiseHash::new(EARTH_NOISE_SEED))
}

/// `EARTH_CLOUD_HASH`, seeded `(EARTH_NOISE_SEED ^ 0x5bd1e995) >>> 0`.
pub fn cloud_hash() -> &'static NoiseHash {
    static HASH: OnceLock<NoiseHash> = OnceLock::new();
    HASH.get_or_init(|| NoiseHash::new(EARTH_NOISE_SEED ^ 0x5bd1_e995))
}

/// `EARTH_EQUIRECT_GRAY`: the one-time equirectangular bake
/// (`renderEquirectangularTexture`), [`EARTH_EQUIRECT_WIDTH`] x
/// [`EARTH_EQUIRECT_HEIGHT`] `Float32` texels, row-major. Every Earth
/// colour is gray, so one channel holds the texture. Baked on first use.
pub fn equirect_texture() -> &'static [f32] {
    static TEXTURE: OnceLock<Vec<f32>> = OnceLock::new();
    TEXTURE.get_or_init(bake_equirect)
}

fn bake_equirect() -> Vec<f32> {
    let (w, h) = (EARTH_EQUIRECT_WIDTH, EARTH_EQUIRECT_HEIGHT);
    let (terrain_hash, cloud_hash) = (terrain_hash(), cloud_hash());
    let mut gray = Vec::with_capacity(w * h);
    for py in 0..h {
        let lat = (py as f64 / (h - 1) as f64 - 0.5) * PI;
        let (cos_lat, sin_lat) = (lat.cos(), lat.sin());
        for px in 0..w {
            let lon = (px as f64 / w as f64) * TAU;
            let sx = cos_lat * lon.cos();
            let sz = cos_lat * lon.sin();
            let sy = sin_lat;
            let terrain = terrain_hash.fractal_noise3(sx * 1.8, sy * 1.8, sz * 1.8, 5);
            let clouds =
                cloud_hash.fractal_noise3(sx * 3.4 + 5.0, sy * 3.4 + 5.0, sz * 3.4 + 5.0, 5);
            let mut r = if terrain > EARTH_LAND_THRESHOLD {
                EARTH_LAND_COLOR[0]
            } else {
                let ocean_depth = clamp01((terrain - (EARTH_LAND_THRESHOLD - 0.28)) / 0.28);
                mix(
                    EARTH_OCEAN_COLOR_DEEP[0],
                    EARTH_OCEAN_COLOR_SHALLOW[0],
                    ocean_depth,
                )
            };
            if clouds > EARTH_CLOUD_THRESHOLD {
                let cloud_amount =
                    clamp01((clouds - EARTH_CLOUD_THRESHOLD) / (1.0 - EARTH_CLOUD_THRESHOLD));
                r = mix(r, EARTH_CLOUD_COLOR[0], cloud_amount * 0.92);
            }
            gray.push(r as f32);
        }
    }
    gray
}

/// The quantized longitude step shown at `longitude` radians.
pub fn longitude_step(longitude: f64) -> u16 {
    if !longitude.is_finite() {
        return 0;
    }
    (longitude / TAU * f64::from(EARTH_LONGITUDE_STEPS))
        .floor()
        .rem_euclid(f64::from(EARTH_LONGITUDE_STEPS)) as u16
}

/// The longitude, in radians, a globe step is baked at.
pub fn step_longitude(step: u16) -> f64 {
    f64::from(step % EARTH_LONGITUDE_STEPS) * TAU / f64::from(EARTH_LONGITUDE_STEPS)
}

/// The globe's longitude at `t_seconds` (`renderFrame`'s `earthLongitude`).
pub fn earth_longitude(t_seconds: f64) -> f64 {
    EARTH_LONGITUDE + (EARTH_ROTATION_DEGREES_PER_SECOND * PI / 180.0) * t_seconds
}

/// `drawEarth`'s globe raster side for a globe of `radius` logical pixels
/// at `scale_factor` device pixels per logical pixel (the JS `DPR`).
pub fn globe_side_px(radius: f64, scale_factor: f64) -> u16 {
    let size = (radius * 2.0 * scale_factor + 2.0 + 0.5).floor();
    size.clamp(2.0, EARTH_TEXTURE_SIZE_MAX) as u16
}

/// The rim image's side for a globe of `radius` at `scale_factor`.
pub fn rim_side_px(radius: f64, scale_factor: f64) -> u16 {
    (2.0 * EARTH_RIM_BAKE_HALF * radius * scale_factor)
        .ceil()
        .clamp(2.0, EARTH_TEXTURE_SIZE_MAX) as u16
}

/// The Earth's place in a mini frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EarthLayout {
    pub centre: ScenePoint,
    pub radius: f64,
    /// `activeSceneBasis()` in the mini: the flare's size reference.
    pub basis: f64,
}

/// The mini layout: the frame centre, `basis * EARTH_RADIUS_FRACTION`.
pub fn mini_layout(width: f64, height: f64) -> EarthLayout {
    let room = width.min(height) * MINI_RING_RADIUS_FRACTION;
    let basis = SCENE_BASIS_MIN_PX.max(room / DISC_BORDER_OUTER_RADIUS_FRACTION);
    EarthLayout {
        centre: (width / 2.0, height / 2.0),
        radius: basis * EARTH_RADIUS_FRACTION,
        basis,
    }
}

/// The arguments `drawEarth` passes to `drawSpark(context, x, y, size,
/// intensity, color, rayLength)` this frame, in final logical pixels (the
/// mini has no zoom). `intensity` is `0` at the blink's dimmest point,
/// where `drawSpark` draws nothing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EarthFlare {
    pub centre: ScenePoint,
    pub size: f64,
    pub ray_length: f64,
    pub intensity: f64,
    /// `EARTH_FLARE_COLOR`'s RGB.
    pub color: Rgb,
    /// `EARTH_FLARE_COLOR`'s alpha (before `applyBrightness(color,
    /// intensity)`).
    pub alpha: f64,
}

/// The flare's blink intensity at `t_seconds`.
pub fn flare_intensity(t_seconds: f64) -> f64 {
    let t = if t_seconds.is_finite() {
        t_seconds
    } else {
        0.0
    };
    let blink_phase = (t / EARTH_FLARE_BLINK_PERIOD_SECONDS) * TAU;
    let blink_wave = (blink_phase.sin() + 1.0) / 2.0;
    mix(EARTH_FLARE_BLINK_MIN_INTENSITY, 1.0, blink_wave)
}

/// `drawEarth` (mini): stamps the globe (turned to `t_seconds`) and the
/// rim light into `builder` and returns the flare for the caller to draw
/// next. `scale_factor` (the JS `DPR`) sizes the rasters; `image` maps an
/// [`EarthImage`] to the builder's image id.
pub fn draw<I>(
    builder: &mut FrameBuilder<I>,
    t_seconds: f64,
    scale_factor: f64,
    image: impl Fn(EarthImage) -> I,
) -> EarthFlare {
    let t = if t_seconds.is_finite() {
        t_seconds
    } else {
        0.0
    };
    let layout = mini_layout(builder.width(), builder.height());
    let (cx, cy) = layout.centre;
    let radius = layout.radius;
    let scale_factor = if scale_factor.is_finite() && scale_factor > 0.0 {
        scale_factor
    } else {
        1.0
    };
    builder.stamp(
        image(EarthImage::Globe {
            longitude_step: longitude_step(earth_longitude(t)),
            side_px: globe_side_px(radius, scale_factor),
        }),
        layout.centre,
        radius,
        1.0,
    );
    builder.stamp(
        image(EarthImage::Rim {
            side_px: rim_side_px(radius, scale_factor),
        }),
        layout.centre,
        radius * EARTH_RIM_BAKE_HALF,
        1.0,
    );
    EarthFlare {
        centre: (cx, cy - radius * 0.98),
        size: layout.basis * EARTH_FLARE_SIZE_FRACTION,
        ray_length: layout.basis * EARTH_FLARE_RAY_LENGTH_FRACTION,
        intensity: flare_intensity(t),
        color: EARTH_FLARE_COLOR.0,
        alpha: EARTH_FLARE_COLOR.1,
    }
}

/// Bakes `image` as its variant documents.
pub fn bake(image: &EarthImage) -> Bitmap {
    match *image {
        EarthImage::Globe {
            longitude_step,
            side_px,
        } => globe_bake(step_longitude(longitude_step), u32::from(side_px.max(2))),
        EarthImage::Rim { side_px } => rim_bake(u32::from(side_px.max(2))),
    }
}

/// One globe pixel's fixed lookups (`buildEarthDiscLookup`,
/// `buildEarthCloudVisibilityLookup`, `buildEarthGrayTables`), with the
/// JS `Float32` stores.
struct GlobeTexel {
    lon: f32,
    row_lo: usize,
    row_hi: usize,
    fv: f64,
    light: f32,
    rim: f32,
    cloud_visibility: f32,
}

fn globe_texel(nx: f64, ny: f64, distance_squared: f64) -> GlobeTexel {
    let nz = (1.0 - distance_squared).max(0.0).sqrt();
    let lat = (-ny).clamp(-1.0, 1.0).asin() as f32;
    let lon = nz.atan2(nx) as f32;
    let up_facing = clamp01(-ny * 0.95 + 0.12);
    let view_facing = clamp01(nz);
    let day_weight =
        up_facing.powf(1.0 / EARTH_TERMINATOR_SOFTNESS.max(0.05)) * (0.65 + 0.35 * view_facing);
    let light =
        mix(EARTH_NIGHT_FLOOR, EARTH_DAY_BRIGHTNESS, day_weight) * (0.6 + 0.4 * view_facing);
    let rim = day_weight * (1.0 - view_facing).powf(3.0) * 0.6;
    let cloud_visibility = smoothstep(0.22, 0.6, clamp01(-ny * 0.9 + 0.35));

    let (ew, eh) = (EARTH_EQUIRECT_WIDTH, EARTH_EQUIRECT_HEIGHT);
    let v = clamp01(f64::from(lat) / PI + 0.5) * (eh - 1) as f64;
    let v0 = v.floor();
    let v1 = (v0 + 1.0).min((eh - 1) as f64);
    GlobeTexel {
        lon,
        row_lo: v0 as usize * ew,
        row_hi: v1 as usize * ew,
        fv: v - v0,
        light: light as f32,
        rim: rim as f32,
        cloud_visibility: cloud_visibility as f32,
    }
}

/// `renderEarthGrayPixels` for one pixel: its gray byte at `longitude`.
fn globe_gray(texel: &GlobeTexel, longitude: f64, gray: &[f32]) -> u8 {
    let ew = EARTH_EQUIRECT_WIDTH as f64;
    let x = (f64::from(texel.lon) + longitude) / TAU;
    let s = (x - x.floor()) * ew + ew;
    let u = if s >= 2.0 * ew { s - 2.0 * ew } else { s - ew };
    let u0 = u as usize;
    let u1 = if u0 + 1 == EARTH_EQUIRECT_WIDTH {
        0
    } else {
        u0 + 1
    };
    let fu = u - u0 as f64;
    let (lo, hi) = (texel.row_lo, texel.row_hi);
    let a00 = f64::from(gray[lo + u0]);
    let a10 = f64::from(gray[lo + u1]);
    let a01 = f64::from(gray[hi + u0]);
    let a11 = f64::from(gray[hi + u1]);
    let top = a00 + (a10 - a00) * fu;
    let bottom = a01 + (a11 - a01) * fu;
    let r0 = top + (bottom - top) * texel.fv;
    let dim = r0 * 0.55;
    let mut rr = dim + (r0 - dim) * f64::from(texel.cloud_visibility);
    rr = rr + (235.0 - rr) * f64::from(texel.rim);
    let lit = (rr * f64::from(texel.light)) / 255.0;
    let scaled = clamp01(lit) * 255.0;
    if scaled < 0.5 {
        0
    } else {
        (scaled + 0.5) as u8
    }
}

/// The globe raster (`renderEarthFrame(size, longitude)`): opaque gray
/// inside the JS disc (`radius = size / 2 - 1`, pixel-index centred).
///
/// Native only: the JS leaves a hard pixel silhouette (its clip circle
/// lies just outside it) that its high-quality upscale smooths. Here every
/// JS inside pixel stays opaque and the one-pixel ring just outside it is
/// feathered (alpha `radius + 1 - distance`, below 255) in the limb's
/// colour, so filtering never pulls the edge towards black.
fn globe_bake(longitude: f64, side: u32) -> Bitmap {
    let gray = equirect_texture();
    let radius = f64::from(side) / 2.0 - 1.0;
    let mut rgba = Vec::with_capacity(4 * side as usize * side as usize);
    for py in 0..side {
        let ny = (f64::from(py) - radius) / radius;
        for px in 0..side {
            let nx = (f64::from(px) - radius) / radius;
            let distance_squared = nx * nx + ny * ny;
            let distance = distance_squared.sqrt();
            let (texel, alpha) = if distance_squared > 1.0 {
                let feather = ((radius + 1.0 - distance * radius) * 255.0).round();
                if feather <= 0.0 {
                    rgba.extend_from_slice(&[0, 0, 0, 0]);
                    continue;
                }
                let texel = globe_texel(nx / distance, ny / distance, 1.0);
                (texel, feather.min(254.0) as u8)
            } else {
                (globe_texel(nx, ny, distance_squared), 255)
            };
            let value = globe_gray(&texel, longitude, gray);
            rgba.extend_from_slice(&[value, value, value, alpha]);
        }
    }
    Bitmap {
        width: side,
        height: side,
        rgba,
    }
}

/// `applyBrightness`'s alpha: `(a * brightness).toFixed(3)`.
fn to_fixed_3(value: f64) -> f64 {
    (value * 1000.0).round() / 1000.0
}

/// `paintEarthRim`: 90 annulus segments over the top +-70 degrees, from
/// `0.95` to `1.035` globe radii, each a radial gradient from clear to
/// `EARTH_RIM_LIGHT_COLOR` dimmed by the segment's angular fade. Alpha is
/// interpolated premultiplied, so the colour is the rim colour throughout.
/// The image spans [`EARTH_RIM_BAKE_HALF`] globe radii each side; the
/// edges are anti-aliased by pixel coverage.
fn rim_bake(side: u32) -> Bitmap {
    let (color, base_alpha) = EARTH_RIM_LIGHT_COLOR;
    let half = f64::from(side) / 2.0;
    let px_per_unit = half / EARTH_RIM_BAKE_HALF;
    let half_angle = 70.0 * PI / 180.0;
    let start = -PI / 2.0 - half_angle;
    let alphas: Vec<f64> = (0..RIM_SEGMENT_COUNT)
        .map(|s| {
            let t0 = s as f64 / RIM_SEGMENT_COUNT as f64;
            let t1 = (s + 1) as f64 / RIM_SEGMENT_COUNT as f64;
            let angular_fade = (PI * (t0 + t1) / 2.0).sin();
            if angular_fade <= 0.01 {
                0.0
            } else {
                to_fixed_3(base_alpha * angular_fade)
            }
        })
        .collect();
    Bitmap::square(side, color, |x, y| {
        let ux = (f64::from(x) + 0.5 - half) / px_per_unit;
        let uy = (f64::from(y) + 0.5 - half) / px_per_unit;
        let d = (ux * ux + uy * uy).sqrt();
        let radial = clamp01((RIM_OUTER - d) * px_per_unit + 0.5)
            * clamp01((d - RIM_INNER) * px_per_unit + 0.5);
        if radial <= 0.0 {
            return 0.0;
        }
        let angle = uy.atan2(ux);
        let along = (angle - start) / (2.0 * half_angle);
        // Angular coverage at the arc's two ends, in pixels at this radius.
        let arc_px = 2.0 * half_angle * d * px_per_unit;
        let ends = clamp01(along * arc_px + 0.5) * clamp01((1.0 - along) * arc_px + 0.5);
        if ends <= 0.0 {
            return 0.0;
        }
        let segment =
            ((along * RIM_SEGMENT_COUNT as f64).floor() as usize).min(RIM_SEGMENT_COUNT - 1);
        let gradient = clamp01((d - RIM_INNER) / (RIM_OUTER - RIM_INNER));
        gradient * alphas[segment] * radial * ends
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scenes::kit::frame::{Op, Point};

    // Every pinned number below comes from running `earth.js` (with
    // `config.js` and `math.js`) under node.

    #[test]
    fn noise_tables_match_the_js_hashes() {
        assert_eq!(EARTH_NOISE_SEED ^ 0x5bd1_e995, 1_434_865_295);
        let terrain = terrain_hash();
        for ((x, y, z), value) in [
            ((0, 0, 0), 0.5505995154380798),
            ((1, 2, 3), 0.8351244330406189),
            ((-5, 7, -11), 0.05282037705183029),
            ((28, -28, 13), 0.9749542474746704),
            ((134, -60, 99), 0.7540457844734192),
            ((-134, 134, -134), 0.21165946125984192),
        ] {
            assert_eq!(f64::from(terrain.hash3(x, y, z)), value, "{x} {y} {z}");
        }
        let cloud = cloud_hash();
        for ((x, y, z), value) in [
            ((0, 0, 0), 0.3237673044204712),
            ((1, 2, 3), 0.37485092878341675),
            ((-5, 7, -11), 0.09478498250246048),
            ((134, -60, 99), 0.1237916499376297),
        ] {
            assert_eq!(f64::from(cloud.hash3(x, y, z)), value, "{x} {y} {z}");
        }
    }

    #[test]
    fn value_and_fractal_noise_match_the_js() {
        let (terrain, cloud) = (terrain_hash(), cloud_hash());
        assert_eq!(terrain.value_noise3(0.3, -1.7, 2.25), 0.3547027745704055);
        assert_eq!(cloud.value_noise3(5.5, 4.2, -3.9), 0.4173894523441791);
        assert_eq!(
            terrain.fractal_noise3(0.3, -1.7, 2.25, 5),
            0.44263242947135434
        );
        assert_eq!(cloud.fractal_noise3(5.5, 4.2, -3.9, 5), 0.39641988466528927);
    }

    #[test]
    fn the_equirectangular_texture_matches_the_js_bake() {
        let texture = equirect_texture();
        assert_eq!(texture.len(), 640 * 320);
        for ((x, y), value) in [
            ((0, 0), 125.4599838256836),
            ((100, 50), 29.99678611755371),
            ((320, 160), 24.616228103637695),
            ((639, 319), 103.03713989257812),
            ((17, 203), 34.45884323120117),
            ((500, 90), 31.323312759399414),
        ] {
            assert_eq!(f64::from(texture[y * 640 + x]), value, "{x} {y}");
        }
        let sum: f64 = texture.iter().map(|v| f64::from(*v)).sum();
        assert_eq!(sum, 13182355.523329258);
        assert_eq!(texture.iter().filter(|v| **v == 70.0).count(), 51743);
    }

    /// `(count, sum of gray)` over the JS disc's (opaque) pixels.
    fn disc_stats(bitmap: &Bitmap) -> (usize, u64) {
        bitmap
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|p| p[3] == 255)
            .fold((0, 0), |(n, s), p| (n + 1, s + u64::from(p[0])))
    }

    #[test]
    fn globe_pixels_match_render_earth_frame() {
        let globe = bake(&EarthImage::Globe {
            longitude_step: 37,
            side_px: 72,
        });
        assert_eq!((globe.width, globe.height), (72, 72));
        for ((x, y), value) in [
            ((36, 36), 16),
            ((35, 10), 137),
            ((20, 40), 5),
            ((50, 60), 9),
            ((36, 68), 4),
            ((5, 35), 9),
            ((70, 35), 11),
        ] {
            assert_eq!(globe.pixel(x, y), [value, value, value, 255], "{x} {y}");
        }
        assert_eq!(globe.pixel(0, 0)[3], 0);
        assert_eq!(disc_stats(&globe), (3853, 128516));
        let small = |longitude_step, side_px| {
            disc_stats(&bake(&EarthImage::Globe {
                longitude_step,
                side_px,
            }))
        };
        assert_eq!(small(0, 40), (1129, 38511));
        assert_eq!(small(100, 41), (1184, 40101));
    }

    #[test]
    fn the_globe_edge_is_anti_aliased_without_darkening() {
        let globe = bake(&EarthImage::Globe {
            longitude_step: 0,
            side_px: 72,
        });
        // Pixel row 35 is the disc's centre row (radius 35, index-centred).
        let row: Vec<[u8; 4]> = (0..72).map(|x| globe.pixel(x, 35)).collect();
        assert_eq!(row[0][3], 255);
        assert_eq!(row[70][3], 255);
        assert_eq!(row[71][3], 0);
        // The feathered ring just outside the disc carries the limb's
        // gray, not black.
        let feathered: Vec<&[u8; 4]> = globe
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|p| p[3] > 0 && p[3] < 255)
            .collect();
        assert!(feathered.len() > 100, "{}", feathered.len());
        assert!(feathered.iter().any(|p| p[0] > 0));
        assert!(feathered.iter().all(|p| p[0] == p[1] && p[1] == p[2]));
    }

    #[test]
    fn the_globe_turns_in_texel_steps() {
        assert_eq!(EARTH_LONGITUDE_STEPS, 640);
        assert_eq!(longitude_step(earth_longitude(0.0)), 0);
        // 4.8 degrees a second: 10 s is 48 degrees, 85.33 steps.
        assert_eq!(longitude_step(earth_longitude(10.0)), 85);
        // One full turn every 75 s.
        assert_eq!(longitude_step(earth_longitude(75.0 + 10.0)), 85);
        assert_eq!(longitude_step(-0.001), 639);
        assert_eq!(longitude_step(f64::NAN), 0);
        assert_eq!(step_longitude(640), 0.0);
        let at = |longitude_step| {
            bake(&EarthImage::Globe {
                longitude_step,
                side_px: 48,
            })
        };
        assert_ne!(at(0), at(1));
        assert_eq!(at(3), at(643));
    }

    #[test]
    fn the_rim_lights_only_the_top_limb() {
        let side = 216;
        let rim = bake(&EarthImage::Rim { side_px: side });
        assert_eq!((rim.width, rim.height), (u32::from(side), u32::from(side)));
        let half = f64::from(side) / 2.0;
        let px = half / EARTH_RIM_BAKE_HALF;
        let at = |angle_deg: f64, r: f64| {
            let a = angle_deg.to_radians();
            let x = (half + a.cos() * r * px).floor() as u32;
            let y = (half + a.sin() * r * px).floor() as u32;
            rim.pixel(x, y)
        };
        // Top (segment 45, alpha 0.850), just inside the outer edge.
        let top = at(-90.0, 1.025);
        assert_eq!(&top[..3], &[235, 235, 235]);
        let expected = 0.85 * (1.025 - 0.95) / (1.035 - 0.95) * 255.0;
        assert!((f64::from(top[3]) - expected).abs() < 6.0, "{top:?}");
        assert_eq!(at(-90.0, 0.9)[3], 0, "inside the rim");
        assert_eq!(at(-90.0, 1.07)[3], 0, "outside the rim");
        assert_eq!(at(90.0, 1.0)[3], 0, "the bottom stays dark");
        assert_eq!(at(0.0, 1.0)[3], 0, "past 70 degrees from the top");
        // The angular fade: segment 0 is 0.015 of the colour.
        assert!(at(-159.0, 1.03)[3] <= 4);
    }

    #[test]
    fn the_flare_blinks_every_three_and_a_half_seconds() {
        for (t, intensity) in [
            (0.0, 0.5),
            (0.875, 1.0),
            (1.0, 0.9874639560909118),
            (1.75, 0.5000000000000001),
            (2.625, 0.0),
            (5.0, 0.7169418695587793),
        ] {
            assert_eq!(flare_intensity(t), intensity, "{t}");
        }
        assert_eq!(flare_intensity(f64::NAN), 0.5);
    }

    #[derive(Clone, Copy, Debug, PartialEq)]
    enum TestImage {
        Earth(EarthImage),
    }

    #[test]
    fn draw_stamps_the_globe_and_rim_and_returns_the_flare() {
        let mut builder = FrameBuilder::new(240.0, 240.0, 1.0);
        let flare = draw(&mut builder, 10.0, 2.0, TestImage::Earth);
        let basis = 240.0 * 0.40 / 0.792;
        let radius = basis * EARTH_RADIUS_FRACTION;
        let centre = Point { x: 120.0, y: 120.0 };
        assert_eq!(
            builder.finish().ops,
            [
                Op::Stamp {
                    image: TestImage::Earth(EarthImage::Globe {
                        longitude_step: 85,
                        side_px: 110,
                    }),
                    centre,
                    half_size: radius as f32,
                    alpha: 1.0,
                },
                Op::Stamp {
                    image: TestImage::Earth(EarthImage::Rim { side_px: 118 }),
                    centre,
                    half_size: (radius * EARTH_RIM_BAKE_HALF) as f32,
                    alpha: 1.0,
                },
            ]
        );
        assert_eq!(
            flare,
            EarthFlare {
                centre: (120.0, 120.0 - radius * 0.98),
                size: basis * 0.018,
                ray_length: basis * 0.075,
                intensity: flare_intensity(10.0),
                color: Rgb::new(255, 255, 255),
                alpha: 0.95,
            }
        );
        // A tiny frame keeps the basis floor and the smallest rasters.
        let mut tiny = FrameBuilder::new(4.0, 4.0, 1.0);
        let flare = draw(&mut tiny, 0.0, 1.0, TestImage::Earth);
        assert_eq!(flare.size, 10.0 * 0.018);
        assert_eq!(globe_side_px(0.0, 1.0), 2);
        assert_eq!(globe_side_px(1000.0, 1.0), 1024);
    }
}
