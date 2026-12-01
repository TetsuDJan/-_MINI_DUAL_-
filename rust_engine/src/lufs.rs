//! ⑦ Integrated loudness (spec §8). K-weighting is approximated with RBJ
//! biquads (4 dB shelf at 1681.974 Hz, high-pass at 38.135 Hz), exactly as the
//! reference does; this is not the BS.1770 coefficient set.

use crate::bands::{js_max, js_round};
use std::f64::consts::{PI, SQRT_2};

fn make_biquad(shelf: bool, f: f64, q: f64, db: f64, sr: f64) -> [f64; 5] {
    let w = 2.0 * PI * f / sr;
    let cs = w.cos();
    let sn = w.sin();
    let a = 10f64.powf(db / 40.0);
    let (b0, b1, b2, a0, a1, a2);
    if shelf {
        // Reference text: beta=2*Math.sqrt(A)*sn/2*Math.SQRT2 (left to right).
        let beta = 2.0 * a.sqrt() * sn / 2.0 * SQRT_2;
        b0 = a * ((a + 1.0) + (a - 1.0) * cs + beta);
        b1 = -2.0 * a * ((a - 1.0) + (a + 1.0) * cs);
        b2 = a * ((a + 1.0) + (a - 1.0) * cs - beta);
        a0 = (a + 1.0) - (a - 1.0) * cs + beta;
        a1 = 2.0 * ((a - 1.0) - (a + 1.0) * cs);
        a2 = (a + 1.0) - (a - 1.0) * cs - beta;
    } else {
        let alpha = sn / (2.0 * q);
        b0 = (1.0 + cs) / 2.0;
        b1 = -(1.0 + cs);
        b2 = (1.0 + cs) / 2.0;
        a0 = 1.0 + alpha;
        a1 = -2.0 * cs;
        a2 = 1.0 - alpha;
    }
    [b0 / a0, b1 / a0, b2 / a0, a1 / a0, a2 / a0]
}

fn to_lu(e: f64) -> f64 {
    -0.691 + 10.0 * js_max(e, 1e-20).log10()
}

/// Returns -inf when no block passes the absolute gate.
pub fn measure_integrated_lufs(channels: &[Vec<f32>], sr: f64) -> f64 {
    let n = channels[0].len();
    let shelf = make_biquad(true, 1681.974, 0.707, 4.0, sr);
    let hp = make_biquad(false, 38.135, 0.5, 0.0, sr);
    let mut prefix: Vec<Vec<f64>> = Vec::with_capacity(channels.len());
    for x in channels {
        let (mut s1, mut s2, mut h1, mut h2) = (0f64, 0f64, 0f64, 0f64);
        let mut a = vec![0f64; n + 1];
        for i in 0..n {
            let xi = x[i] as f64;
            let v = shelf[0] * xi + s1;
            s1 = shelf[1] * xi - shelf[3] * v + s2;
            s2 = shelf[2] * xi - shelf[4] * v;
            let z = hp[0] * v + h1;
            h1 = hp[1] * v - hp[3] * z + h2;
            h2 = hp[2] * v - hp[4] * z;
            let y = (z as f32) as f64; // stored in Float32Array
            a[i + 1] = a[i] + y * y;
        }
        prefix.push(a);
    }
    let win = js_max(1.0, js_round(0.4 * sr)) as usize;
    let step = js_max(1.0, js_round(0.1 * sr)) as usize;
    let mut energies = Vec::new();
    let mut start = 0usize;
    while start + win <= n {
        let mut e = 0f64;
        for a in &prefix {
            e += (a[start + win] - a[start]) / win as f64;
        }
        energies.push(e);
        start += step;
    }
    if energies.is_empty() {
        let mut e = 0f64;
        for a in &prefix {
            e += a[n] / n.max(1) as f64;
        }
        energies.push(e);
    }
    let abs: Vec<f64> = energies.into_iter().filter(|&e| to_lu(e) > -70.0).collect();
    if abs.is_empty() {
        return f64::NEG_INFINITY;
    }
    let preliminary = abs.iter().fold(0.0, |a, b| a + b) / abs.len() as f64;
    let gate = to_lu(preliminary) - 10.0;
    let gated: Vec<f64> = abs.into_iter().filter(|&e| to_lu(e) > gate).collect();
    to_lu(gated.iter().fold(0.0, |a, b| a + b) / gated.len().max(1) as f64)
}
