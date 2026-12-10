//! Numeric helpers and the seeded PRNG, ported from the Raphael scene's
//! `math.js`.

/// `clamp01`: `v` limited to `0..=1`.
pub fn clamp01(v: f64) -> f64 {
    v.clamp(0.0, 1.0)
}

/// `mix`: linear interpolation from `a` to `b`.
pub fn mix(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

/// `fract`: `x - floor(x)`, so negative inputs land in `0..1` too.
pub fn fract(x: f64) -> f64 {
    x - x.floor()
}

/// `smoothstep`: the cubic Hermite ramp from `a` to `b`.
pub fn smoothstep(a: f64, b: f64, x: f64) -> f64 {
    let t = clamp01((x - a) / (b - a));
    t * t * (3.0 - 2.0 * t)
}

/// `pingpong01`: `0 -> 1 -> 0` every 2 units of `x` (JS `%` semantics).
pub fn pingpong01(x: f64) -> f64 {
    // Rust's `%` on floats is the JS remainder (sign of the dividend).
    let cycle = x % 2.0;
    if cycle <= 1.0 { cycle } else { 2.0 - cycle }
}

/// Native only: the standard normal distribution function `P(X <= x)`,
/// within 1.5e-7 (Abramowitz and Stegun 7.1.26), for the Gaussian canvas
/// shadow's cross-section.
pub fn normal_cdf(x: f64) -> f64 {
    let z = x.abs() / std::f64::consts::SQRT_2;
    let t = 1.0 / (1.0 + 0.327_591_1 * z);
    let poly = t
        * (0.254_829_592
            + t * (-0.284_496_736
                + t * (1.421_413_741 + t * (-1.453_152_027 + t * 1.061_405_429))));
    let erf = 1.0 - poly * (-z * z).exp();
    if x >= 0.0 {
        0.5 * (1.0 + erf)
    } else {
        0.5 * (1.0 - erf)
    }
}

/// `mulberry32`: the scene's seeded generator, bit-exact with the JS
/// closure (`Math.imul`, `>>> 0`).
#[derive(Clone, Debug)]
pub struct Mulberry32 {
    state: u32,
}

impl Mulberry32 {
    pub fn new(seed: u32) -> Self {
        Self { state: seed }
    }

    /// The next value in `0..1`.
    pub fn next_f64(&mut self) -> f64 {
        // The JS state is a float that grows without wrapping, but every use
        // goes through ToInt32 / ToUint32, which is this u32 wrapping.
        self.state = self.state.wrapping_add(0x6d2b_79f5);
        let mut t = self.state;
        t = (t ^ (t >> 15)).wrapping_mul(t | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        f64::from(t ^ (t >> 14)) / 4_294_967_296.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-12, "{a} != {b}");
    }

    #[test]
    fn mulberry32_matches_the_js_stream() {
        let mut rnd = Mulberry32::new(0x4a77cafe);
        let values: Vec<f64> = (0..4).map(|_| rnd.next_f64()).collect();
        assert_eq!(
            values,
            [
                0.37967377179302275,
                0.33677318482659757,
                0.5032079198863357,
                0.48477123375050724
            ]
        );
        let mut zero = Mulberry32::new(0);
        assert_eq!(zero.next_f64(), 0.26642920868471265);
        assert_eq!(zero.next_f64(), 0.0003297457005828619);
        let mut max = Mulberry32::new(0xffff_ffff);
        assert_eq!(max.next_f64(), 0.8964226141106337);
        assert_eq!(max.next_f64(), 0.189478256739676);
    }

    #[test]
    fn helpers_match_math_js() {
        close(clamp01(-2.0), 0.0);
        close(clamp01(0.3), 0.3);
        close(clamp01(7.0), 1.0);
        close(mix(2.0, 6.0, 0.25), 3.0);
        close(fract(-1.25), 0.75);
        close(smoothstep(0.025, 0.18, 0.1), 0.4758148434090834);
        close(smoothstep(0.025, 0.18, 0.0), 0.0);
        close(pingpong01(0.75), 0.75);
        close(pingpong01(1.5), 0.5);
        close(pingpong01(2.25), 0.25);
    }

    #[test]
    fn the_normal_distribution_function_matches_its_table() {
        for (x, p) in [
            (0.0, 0.5),
            (1.0, 0.841_344_746_068_543),
            (-1.96, 0.024_997_895_148_220_4),
            (3.0, 0.998_650_101_968_37),
        ] {
            assert!((normal_cdf(x) - p).abs() < 2e-7, "{x}: {}", normal_cdf(x));
        }
    }
}
