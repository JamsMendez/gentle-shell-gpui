//! The scene clock: `animationProgress` (`main.js`), the phase derived from
//! it, and the hexadecagon pulse (`hexadecagonPulse`, `hexadecagon.js`),
//! which runs on raw milliseconds.

use super::TAU;
use crate::scenes::kit::math::pingpong01;

/// Seconds the animation runs forward before it plays back (ping-pong).
pub const ONE_WAY_DURATION: f64 = 60.0 * 5.0;
/// Seconds of one base cycle of the animation.
pub const ANIMATION_CYCLE_DURATION: f64 = 30.0;
/// Seconds between two hexadecagon pulses.
pub const HEXADECAGON_PULSE_INTERVAL: f64 = 2.0;
/// Seconds one hexadecagon pulse lasts.
pub const HEXADECAGON_PULSE_DURATION: f64 = 0.85;

/// `animationProgress`: base cycles elapsed at `ms`, ping-ponging every
/// [`ONE_WAY_DURATION`] seconds.
pub fn animation_progress(ms: f64) -> f64 {
    pingpong01((ms / 1000.0) / ONE_WAY_DURATION) * (ONE_WAY_DURATION / ANIMATION_CYCLE_DURATION)
}

/// `phase = p * TAU`.
pub fn phase(progress: f64) -> f64 {
    progress * TAU
}

/// `hexadecagonPulse`: a sine hump in `0..=1` lasting
/// [`HEXADECAGON_PULSE_DURATION`] every [`HEXADECAGON_PULSE_INTERVAL`].
pub fn hexadecagon_pulse(ms: f64) -> f64 {
    let duration = HEXADECAGON_PULSE_DURATION * 1000.0;
    let elapsed = ms % (HEXADECAGON_PULSE_INTERVAL * 1000.0);
    if elapsed <= 0.0 || elapsed >= duration {
        return 0.0;
    }
    (std::f64::consts::PI * elapsed / duration).sin()
}

/// The three clock values one frame needs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Clock {
    pub progress: f64,
    pub phase: f64,
    pub pulse: f64,
}

impl Clock {
    pub fn at(ms: f64) -> Self {
        let progress = animation_progress(ms);
        Self {
            progress,
            phase: phase(progress),
            pulse: hexadecagon_pulse(ms),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-12, "{a} != {b}");
    }

    #[test]
    fn progress_ping_pongs_like_main_js() {
        close(animation_progress(0.0), 0.0);
        close(animation_progress(12345.678), 0.41152259999999996);
        close(animation_progress(299_999.0), 9.999966666666667);
        close(animation_progress(301_000.0), 9.966666666666665);
        close(animation_progress(450_000.0), 5.0);
        close(animation_progress(600_000.0), 0.0);
        close(animation_progress(615_000.0), 0.4999999999999982);
    }

    #[test]
    fn pulse_matches_hexadecagon_js() {
        for (ms, pulse) in [
            (0.0, 0.0),
            (1.0, 0.003695982942412986),
            (425.0, 1.0),
            (849.0, 0.003695982942413009),
            (850.0, 0.0),
            (900.0, 0.0),
            (2000.0, 0.0),
            (4425.0, 1.0),
            (12345.678, 0.9573316036278081),
        ] {
            close(hexadecagon_pulse(ms), pulse);
        }
    }

    #[test]
    fn clock_derives_phase_from_progress() {
        let clock = Clock::at(12345.678);
        close(clock.progress, 0.41152259999999996);
        close(clock.phase, 2.5856727538923416);
        close(phase(clock.progress), clock.phase);
        close(clock.pulse, 0.9573316036278081);
    }
}
