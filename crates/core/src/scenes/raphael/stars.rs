//! The seeded stars (`seededStar` / `stars`, `scene-data.js`) and how the
//! mini draws them (`drawStars`, `layers.js`): 750 particles flying out from
//! the centre, twinkling, the brightest with cyan/pink glint copies.

use super::TAU;
use super::clock::Clock;
use super::frame::{FrameBuilder, Rgb, ScenePoint};
use crate::scenes::kit::math::{Mulberry32, fract};

/// `rnd = mulberry32(0x4a77cafe)` (`math.js`): the shared stream the stars
/// consume first.
pub const RND_SEED: u32 = 0x4a77cafe;
/// Stars that always consume the shared stream.
pub const BASE_STAR_COUNT: usize = 1280;
/// Stars drawn (the first ones of the base stream).
pub const BACKGROUND_PARTICLE_COUNT: usize = 750;
pub const BACKGROUND_PARTICLE_SPEED_MULTIPLIER: f64 = 24.0;
pub const BACKGROUND_PARTICLE_SIZE_MULTIPLIER: f64 = 0.75;
/// Mini only: the bright stars' base radius is capped at this.
pub const MINI_STAR_MAX_BASE_RADIUS: f64 = 1.48;

pub const STAR_COOL_COLOR: Rgb = Rgb::new(238, 250, 255);
pub const STAR_WARM_COLOR: Rgb = Rgb::new(255, 246, 192);
pub const STAR_CYAN_GLINT_COLOR: Rgb = Rgb::new(58, 220, 255);
pub const STAR_PINK_GLINT_COLOR: Rgb = Rgb::new(255, 86, 158);

/// One seeded star, as `seededStar` builds it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Star {
    pub a: f64,
    pub z: f64,
    pub lane: f64,
    pub r: f64,
    pub twinkle: f64,
    pub speed: f64,
    pub warm: bool,
    pub glint: bool,
}

/// `seededStar`: one star from `random`, in the JS call order.
pub fn seeded_star(random: &mut Mulberry32) -> Star {
    // Field order is the JS object literal's evaluation order.
    let bright = random.next_f64() > 0.90;
    let a = random.next_f64() * TAU;
    let z = random.next_f64();
    let lane = 0.16 + random.next_f64() * 1.34;
    let r = if bright {
        1.15 + random.next_f64() * 1.85
    } else {
        0.28 + random.next_f64() * 1.20
    };
    let twinkle = random.next_f64() * TAU;
    let speed = 0.26 + random.next_f64() * 0.78;
    let warm = random.next_f64() > 0.78;
    // `bright && random() > 0.34`: only bright stars draw.
    let glint = bright && random.next_f64() > 0.34;
    Star {
        a,
        z,
        lane,
        r,
        twinkle,
        speed,
        warm,
        glint,
    }
}

/// `stars`: [`BASE_STAR_COUNT`] stars from the shared stream, the first
/// [`BACKGROUND_PARTICLE_COUNT`] of them kept.
pub fn seeded_stars() -> Vec<Star> {
    // BACKGROUND_PARTICLE_COUNT <= BASE_STAR_COUNT, so the JS slices the base
    // stars and its `extraStarRandom` stream is never read.
    let mut rnd = Mulberry32::new(RND_SEED);
    let mut stars: Vec<Star> = (0..BASE_STAR_COUNT)
        .map(|_| seeded_star(&mut rnd))
        .collect();
    stars.truncate(BACKGROUND_PARTICLE_COUNT);
    stars
}

/// Where a star is at a moment, in scene units (inside the zoom).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StarState {
    pub x: f64,
    pub y: f64,
    pub radius: f64,
    pub alpha: f64,
    /// The horizontal offset of the cyan (left) and pink (right) copies,
    /// when the star glints.
    pub glint_offset: Option<f64>,
}

/// One star's `drawStars` geometry for a `width x height` frame.
pub fn star_state(star: &Star, width: f64, height: f64, progress: f64, phase: f64) -> StarState {
    let (cx, cy) = (width / 2.0, height / 2.0);
    let z = fract(star.z + progress * star.speed * 0.24 * BACKGROUND_PARTICLE_SPEED_MULTIPLIER);
    let d = 0.018 + z.powf(1.82) * 1.18;
    let x = cx + star.a.cos() * width * 0.77 * d * star.lane;
    let y = cy + star.a.sin() * height * 0.91 * d;
    let tw = 0.32 + 0.68 * (phase * 1.5 + star.twinkle).sin().powi(2);
    let alpha = (0.08 + z * 0.78) * tw;
    let base_radius = star.r.min(MINI_STAR_MAX_BASE_RADIUS);
    let radius = base_radius * (0.42 + z * 1.38) * BACKGROUND_PARTICLE_SIZE_MULTIPLIER;
    let glint_offset =
        (star.glint && z > 0.52).then_some((0.8 + z * 1.5) * BACKGROUND_PARTICLE_SIZE_MULTIPLIER);
    StarState {
        x,
        y,
        radius,
        alpha,
        glint_offset,
    }
}

/// `drawStars`: the stars batched by colour (the JS `screen` blending is
/// order independent, so batching keeps the look).
pub fn draw_stars(builder: &mut FrameBuilder, stars: &[Star], clock: &Clock) {
    type Batch = Vec<(ScenePoint, f64, f64)>;
    let (mut cool, mut warm, mut cyan, mut pink): (Batch, Batch, Batch, Batch) = Default::default();
    let (width, height) = (builder.width(), builder.height());
    for star in stars {
        let s = star_state(star, width, height, clock.progress, clock.phase);
        let body = if star.warm { &mut warm } else { &mut cool };
        body.push(((s.x, s.y), s.radius, s.alpha));
        if let Some(offset) = s.glint_offset {
            cyan.push(((s.x - offset, s.y), s.radius, s.alpha * 0.48));
            pink.push(((s.x + offset, s.y), s.radius, s.alpha * 0.42));
        }
    }
    builder.circles(STAR_COOL_COLOR, &cool);
    builder.circles(STAR_WARM_COLOR, &warm);
    builder.circles(STAR_CYAN_GLINT_COLOR, &cyan);
    builder.circles(STAR_PINK_GLINT_COLOR, &pink);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scenes::raphael::clock::Clock;

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-9, "{a} != {b}");
    }

    #[test]
    fn stars_match_scene_data_js() {
        let stars = seeded_stars();
        assert_eq!(stars.len(), 750);
        assert_eq!(
            stars[0],
            Star {
                a: 2.116008326754553,
                z: 0.5032079198863357,
                lane: 0.8095934532256798,
                r: 0.8388086031377315,
                twinkle: 4.29044386218544,
                speed: 0.5492583764949814,
                warm: false,
                glint: false,
            }
        );
        assert_eq!(
            stars[6],
            Star {
                a: 1.3048425598387037,
                z: 0.4602577155455947,
                lane: 1.2779187811445445,
                r: 2.2893202923703937,
                twinkle: 1.6896674308478035,
                speed: 0.8125770903145895,
                warm: false,
                glint: true,
            }
        );
        assert_eq!(
            stars[749],
            Star {
                a: 0.28987366983044544,
                z: 0.623820916749537,
                lane: 0.9564359907107428,
                r: 1.377180815692991,
                twinkle: 3.8263692107448843,
                speed: 0.9353562281606719,
                warm: false,
                glint: false,
            }
        );
        assert_eq!(stars.iter().filter(|s| s.glint).count(), 60);
        assert_eq!(stars.iter().filter(|s| s.warm).count(), 143);
        assert_eq!(stars.iter().filter(|s| s.r > 1.48).count(), 70);
    }

    #[test]
    fn star_positions_match_draw_stars() {
        let stars = seeded_stars();
        let clock = Clock::at(12345.678);
        let s = star_state(&stars[1], 240.0, 240.0, clock.progress, clock.phase);
        close(s.x, 89.55657232024826);
        close(s.y, 90.15772181739743);
        close(s.radius, 0.6627744210183812);
        close(s.alpha, 0.3351839565021885);
        assert_eq!(s.glint_offset, None);

        let clock = Clock::at(5000.0);
        let s = star_state(&stars[492], 240.0, 240.0, clock.progress, clock.phase);
        close(s.x, 148.09723950154438);
        close(s.y, 159.6670832965333);
        close(s.radius, 1.3054978085389695);
        close(s.alpha, 0.5072102697278681);
        close(s.x - s.glint_offset.unwrap(), 146.8808339429817);
        close(s.x + s.glint_offset.unwrap(), 149.31364506010706);

        // A bright star is capped at MINI_STAR_MAX_BASE_RADIUS.
        let clock = Clock::at(5000.0);
        let s = star_state(&stars[183], 240.0, 240.0, clock.progress, clock.phase);
        close(s.radius, 1.3295554443399193);
    }

    #[test]
    fn glinting_stars_paint_cyan_and_pink_copies() {
        let stars = seeded_stars();
        let mut builder = FrameBuilder::new(240.0, 240.0, crate::scenes::raphael::MINI_SCENE_ZOOM);
        draw_stars(&mut builder, &stars, &Clock::at(5000.0));
        let frame = builder.finish();
        let find = |color: Rgb, x: f64| {
            frame.ops.iter().find_map(|op| match op {
                crate::scenes::raphael::frame::Op::Circles { color: c, circles } if *c == color => {
                    circles
                        .iter()
                        .find(|c| (f64::from(c.centre.x) - x).abs() < 1e-3)
                        .copied()
                }
                _ => None,
            })
        };
        let star = find(STAR_COOL_COLOR, 157.950941394736).expect("star 492");
        assert!((f64::from(star.centre.y) - 173.57832940862752).abs() < 1e-3);
        assert!((f64::from(star.radius) - 1.763335889993586).abs() < 1e-4);
        assert!((f64::from(star.alpha) - 0.5072102697278681).abs() < 1e-6);
        let cyan = find(STAR_CYAN_GLINT_COLOR, 156.30794240678537).expect("cyan copy");
        assert!((f64::from(cyan.alpha) - 0.24346092946937667).abs() < 1e-6);
        let pink = find(STAR_PINK_GLINT_COLOR, 159.5939403826866).expect("pink copy");
        assert!((f64::from(pink.alpha) - 0.2130283132857046).abs() < 1e-6);
    }
}
