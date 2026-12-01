//! ① Whole-track average spectrum (spec §2). Analysis only.

use crate::bands::{js_max, js_min, HI, LO, N};
use crate::fft::Plan;
use std::f64::consts::PI;

pub fn spectrum(channels: &[Vec<f32>], sr: f64) -> Vec<f64> {
    let size = 32768usize;
    let hop = size / 4;
    let half = size / 2;
    let bin_hz = sr / size as f64;
    let plan = Plan::new(size);
    let mut power = vec![0f64; half + 1];
    let mut frames = 0usize;
    let mut re = vec![0f64; size];
    let mut im = vec![0f64; size];
    let window: Vec<f64> = (0..size)
        .map(|k| 0.5 - 0.5 * (2.0 * PI * k as f64 / (size - 1) as f64).cos())
        .collect();
    for x in channels {
        let len = x.len();
        let total = js_max(1.0, ((len as f64 - size as f64) / hop as f64).floor() + 1.0);
        let skip = js_max(1.0, (total / 160.0).ceil()) as usize;
        let mut pos = 0usize;
        while pos + size <= len {
            for k in 0..size {
                re[k] = x[pos + k] as f64 * window[k];
                im[k] = 0.0;
            }
            plan.fft(&mut re, &mut im, false);
            for k in 1..half {
                power[k] += re[k] * re[k] + im[k] * im[k];
            }
            frames += 1;
            pos += hop * skip;
        }
    }
    let norm = frames.max(1) as f64;
    for k in 1..half {
        power[k] /= norm;
    }
    (0..N)
        .map(|i| {
            let left = LO * (HI / LO).powf(i as f64 / N as f64);
            let right = LO * (HI / LO).powf((i + 1) as f64 / N as f64);
            let a = left / bin_hz;
            let b = right / bin_hz;
            let (mut sum, mut weight) = (0f64, 0f64);
            let from = js_max(1.0, (a - 0.5).floor()) as i64;
            let to = js_min((half - 1) as f64, (b + 0.5).ceil()) as i64;
            let mut k = from;
            while k <= to {
                let kf = k as f64;
                let overlap = js_max(0.0, js_min(b, kf + 0.5) - js_max(a, kf - 0.5));
                if overlap > 0.0 {
                    sum += power[k as usize] * overlap;
                    weight += overlap;
                }
                k += 1;
            }
            if weight == 0.0 {
                let x = (a + b) / 2.0;
                let k = js_max(1.0, js_min((half - 2) as f64, x.floor()));
                let t = js_max(0.0, js_min(1.0, x - k));
                let k = k as usize;
                sum = power[k] * (1.0 - t) + power[k + 1] * t;
                weight = 1.0;
            }
            10.0 * js_max(1e-14, sum / weight).log10()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn short_input_gives_floor() {
        let x = vec![vec![0.5f32; 1000]];
        let db = super::spectrum(&x, 48000.0);
        assert!(db.iter().all(|&v| (v + 140.0).abs() < 1e-9));
    }
}
