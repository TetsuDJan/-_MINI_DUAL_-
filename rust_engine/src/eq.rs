//! ③ EQ128 (spec §4). sqrt-Hann WOLA, size 32768 / hop 8192.
//!
//! Precision note: the reference keeps `y` and `norm` in Float32Array. JS does
//! each addition in f64 and rounds once when storing, so this port does
//! `(y as f64 + term) as f32` rather than adding in f32.

use crate::bands::{gain_at, js_max};
use crate::fft::Plan;
use std::f64::consts::PI;

pub fn render_eq(channels: &[Vec<f32>], sr: f64, gains: &[f64]) -> Vec<Vec<f32>> {
    let size = 32768usize;
    let hop = size / 4;
    let mask = size - 1;
    let win: Vec<f64> = (0..size)
        .map(|i| (0.5 - 0.5 * (2.0 * PI * i as f64 / size as f64).cos()).sqrt())
        .collect();
    let bin_gains: Vec<f64> = (0..size)
        .map(|k| gain_at(k.min(size - k) as f64 * sr / size as f64, gains))
        .collect();
    let plan = Plan::new(size);
    let mut re = vec![0f64; size];
    let mut im = vec![0f64; size];
    let mut norm = vec![0f32; size];
    let mut out = Vec::with_capacity(channels.len());
    for x in channels {
        let len = x.len() as i64;
        let mut y = vec![0f32; x.len()];
        norm.iter_mut().for_each(|v| *v = 0.0);
        let mut finished: i64 = 0;
        let mut pos: i64 = -(size as i64) + hop as i64;
        while pos < len {
            for i in 0..size {
                let p = pos + i as i64;
                re[i] = if p >= 0 && p < len { x[p as usize] as f64 * win[i] } else { 0.0 };
                im[i] = 0.0;
            }
            plan.fft(&mut re, &mut im, false);
            for k in 0..size {
                let g = bin_gains[k];
                re[k] *= g;
                im[k] *= g;
            }
            plan.fft(&mut re, &mut im, true);
            for i in 0..size {
                let p = pos + i as i64;
                if p >= 0 && p < len {
                    let w = win[i];
                    let p = p as usize;
                    y[p] = (y[p] as f64 + re[i] * w) as f32;
                    let s = p & mask;
                    norm[s] = (norm[s] as f64 + w * w) as f32;
                }
            }
            let until = len.min(0.max(pos + hop as i64));
            while finished < until {
                let f = finished as usize;
                let slot = f & mask;
                y[f] = (y[f] as f64 / js_max(0.000001, norm[slot] as f64)) as f32;
                norm[slot] = 0.0;
                finished += 1;
            }
            pos += hop as i64;
        }
        out.push(y);
    }
    out
}
