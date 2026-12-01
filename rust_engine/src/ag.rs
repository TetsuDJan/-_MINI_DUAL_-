//! ⑥ AG128 frequency-selective automatic gain (spec §7). Sine window,
//! size 8192 / hop 2048. Cuts spectral ridges only, at most 6 dB.

use crate::bands::{index, js_max, js_min, HI, LO};
use crate::fft::Plan;
use std::f64::consts::PI;

pub fn render_ag128(channels: &[Vec<f32>], sr: f64) -> Vec<Vec<f32>> {
    let size = 8192usize;
    let hop = 2048usize;
    let mask = size - 1;
    const B: usize = 128;
    let nc = channels.len();
    let len = channels[0].len() as i64;
    let win: Vec<f64> = (0..size).map(|i| (PI * (i as f64 + 0.5) / size as f64).sin()).collect();
    let mut band_of = vec![-1i32; size / 2 + 1];
    let mut counts = [0u32; B];
    for k in 1..size / 2 {
        let f = k as f64 * sr / size as f64;
        if f >= LO && f <= js_min(HI, sr / 2.0) {
            let b = index(f);
            band_of[k] = b as i32;
            counts[b] += 1;
        }
    }
    let mut out: Vec<Vec<f32>> = (0..nc).map(|_| vec![0f32; len as usize]).collect();
    let mut acc = vec![vec![0f64; size]; nc];
    let mut norm = vec![0f64; size];
    let mut re = vec![vec![0f64; size]; nc];
    let mut im = vec![vec![0f64; size]; nc];
    let mut power = [0f64; B];
    let mut db = [0f64; B];
    let mut target = [0f64; B];
    let mut smooth = [0f64; B];
    let mut gains = [0f64; B];
    let frames = ((len as f64 + (size / 2) as f64) / hop as f64).ceil() as i64;
    let (attack, release) = (0.52f64, 0.12f64);
    let plan = Plan::new(size);
    let mut finished: i64 = 0;

    for frame in 0..frames {
        let pos = frame * hop as i64 - (size / 2) as i64;
        power.iter_mut().for_each(|v| *v = 0.0);
        for c in 0..nc {
            let (rr, ii, x) = (&mut re[c], &mut im[c], &channels[c]);
            for i in 0..size {
                let ix = pos + i as i64;
                let s = if ix >= 0 && ix < len { x[ix as usize] as f64 } else { 0.0 };
                rr[i] = s * win[i];
                ii[i] = 0.0;
            }
            plan.fft(rr, ii, false);
            for k in 1..size / 2 {
                let b = band_of[k];
                if b >= 0 {
                    power[b as usize] += rr[k] * rr[k] + ii[k] * ii[k];
                }
            }
        }
        for b in 0..B {
            db[b] = if counts[b] > 0 {
                10.0 * js_max(1e-20, power[b] / (counts[b] as usize * nc) as f64).log10()
            } else {
                -160.0
            };
        }
        for b in 0..B {
            if counts[b] == 0 {
                target[b] = 0.0;
                continue;
            }
            let (mut sum, mut n) = (0f64, 0u32);
            for j in b.saturating_sub(7)..=(b + 7).min(B - 1) {
                if j.abs_diff(b) <= 1 || counts[j] == 0 {
                    continue;
                }
                sum += db[j];
                n += 1;
            }
            let local = if n > 0 { sum / n as f64 } else { db[b] };
            target[b] = -js_min(6.0, js_max(0.0, (db[b] - local - 3.0) * 0.65));
        }
        for b in 0..B {
            if counts[b] == 0 {
                gains[b] = 1.0;
                continue;
            }
            let (mut sum, mut weight) = (target[b] * 2.0, 2.0f64);
            if b > 0 && counts[b - 1] > 0 {
                sum += target[b - 1];
                weight += 1.0;
            }
            if b + 1 < B && counts[b + 1] > 0 {
                sum += target[b + 1];
                weight += 1.0;
            }
            let desired = sum / weight;
            let alpha = if desired < smooth[b] { attack } else { release };
            smooth[b] += alpha * (desired - smooth[b]);
            gains[b] = 10f64.powf(smooth[b] / 20.0);
        }
        for c in 0..nc {
            let (rr, ii) = (&mut re[c], &mut im[c]);
            for k in 1..size / 2 {
                let b = band_of[k];
                if b < 0 {
                    continue;
                }
                let g = gains[b as usize];
                rr[k] *= g;
                ii[k] *= g;
                rr[size - k] *= g;
                ii[size - k] *= g;
            }
            plan.fft(rr, ii, true);
            let yy = &mut acc[c];
            for i in 0..size {
                let ix = pos + i as i64;
                if ix >= 0 && ix < len {
                    yy[ix as usize & mask] += rr[i] * win[i];
                }
            }
        }
        for i in 0..size {
            let ix = pos + i as i64;
            if ix >= 0 && ix < len {
                norm[ix as usize & mask] += win[i] * win[i];
            }
        }
        let until = len.min(0.max(pos + hop as i64));
        while finished < until {
            let f = finished as usize;
            let slot = f & mask;
            let den = js_max(1e-8, norm[slot]);
            for c in 0..nc {
                out[c][f] = (acc[c][slot] / den) as f32;
                acc[c][slot] = 0.0;
            }
            norm[slot] = 0.0;
            finished += 1;
        }
    }
    out
}
