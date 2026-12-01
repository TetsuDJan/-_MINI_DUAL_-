//! 128-band grid and dB helpers (spec §1.1, §1.3, §4 gainAt).

pub const N: usize = 128;
pub const LO: f64 = 20.0;
pub const HI: f64 = 20000.0;

/// Band centre: `20 * 1000^((i + .5) / 128)`.
pub fn freq(i: usize) -> f64 {
    20.0 * 1000f64.powf((i as f64 + 0.5) / 128.0)
}

/// Band of a frequency, clamped to 0..=127.
pub fn index(f: f64) -> usize {
    let x = ((f / 20.0).ln() / 1000f64.ln() * 128.0).floor();
    x.min(127.0).max(0.0) as usize
}

pub fn mc_db(x: f64) -> f64 {
    20.0 * js_max(x, 1e-12).log10()
}

pub fn mc_amp(x: f64) -> f64 {
    10f64.powf(x / 20.0)
}

/// EQ curve value (linear) at frequency f, interpolated between band centres.
pub fn gain_at(f: f64, gains: &[f64]) -> f64 {
    if f < 20.0 || f > 20000.0 {
        return 1.0;
    }
    let x = (f / 20.0).ln() / 1000f64.ln() * 128.0 - 0.5;
    let i = x.floor();
    let t = js_max(0.0, js_min(1.0, x - i));
    let i = i as i64;
    let a = gains[i.clamp(0, 127) as usize];
    let b = gains[(i + 1).clamp(0, 127) as usize];
    10f64.powf((a + (b - a) * t) / 20.0)
}

/// `Math.max` for two numbers (NaN-propagating, like JS).
#[inline]
pub fn js_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a > b {
        a
    } else {
        b
    }
}

/// `Math.min` for two numbers (NaN-propagating, like JS).
#[inline]
pub fn js_min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a < b {
        a
    } else {
        b
    }
}

/// `Math.round` for the non-negative values used here.
#[inline]
pub fn js_round(x: f64) -> f64 {
    (x + 0.5).floor()
}
