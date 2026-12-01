//! ④ MC reference levels measured on the EQ output (spec §5). Analysis only.

use crate::bands::{index, js_min, mc_db, HI, LO, N};
use crate::fft::Plan;
use std::f64::consts::PI;

pub struct Calibration {
    /// P95 per band, `None` where no frame produced a level.
    pub p95: Vec<Option<f64>>,
    /// P95 with gaps interpolated (display values, as in the reference report).
    pub p95_filled: Vec<f64>,
    /// MC thresholds: P95, or +inf for empty bands (never compressed).
    pub thresholds: Vec<f64>,
    pub counts: Vec<usize>,
}

pub fn calibrate(channels: &[Vec<f32>], sr: f64) -> Calibration {
    let size = 32768usize;
    let hop = size / 4;
    let nc = channels.len();
    let len = channels[0].len() as i64;
    let win: Vec<f64> = (0..size).map(|i| (PI * (i as f64 + 0.5) / size as f64).sin()).collect();
    let mut ids: Vec<Vec<usize>> = vec![Vec::new(); N];
    for k in 1..size / 2 {
        let f = k as f64 * sr / size as f64;
        if f >= LO && f <= js_min(HI, sr / 2.0) {
            ids[index(f)].push(k);
        }
    }
    let mut levels: Vec<Vec<f64>> = vec![Vec::new(); N];
    let plan = Plan::new(size);
    let mut re = vec![0f64; size];
    let mut im = vec![0f64; size];
    let frames = ((len as f64 + (size / 2) as f64) / hop as f64).ceil() as i64;
    let mut powers = vec![0f64; size / 2];
    for frame in 0..frames {
        let pos = frame * hop as i64 - (size / 2) as i64;
        powers.iter_mut().for_each(|v| *v = 0.0);
        for x in channels {
            for i in 0..size {
                let ix = pos + i as i64;
                let s = if ix >= 0 && ix < len { x[ix as usize] as f64 } else { 0.0 };
                re[i] = s * win[i];
                im[i] = 0.0;
            }
            plan.fft(&mut re, &mut im, false);
            for k in 1..size / 2 {
                powers[k] += re[k] * re[k] + im[k] * im[k];
            }
        }
        for band in 0..N {
            let bins = &ids[band];
            if bins.is_empty() {
                continue;
            }
            let mut power = 0f64;
            for &k in bins {
                power += powers[k];
            }
            let level = mc_db((power / (bins.len() * nc) as f64).sqrt() * 2.0 / (size as f64 * 0.5));
            if level.is_finite() && level > -90.0 {
                levels[band].push(level);
            }
        }
    }
    let counts: Vec<usize> = levels.iter().map(|v| v.len()).collect();
    let p95: Vec<Option<f64>> = levels
        .iter_mut()
        .map(|v| {
            if v.is_empty() {
                return None;
            }
            v.sort_by(|a, b| a.partial_cmp(b).unwrap());
            let at = 0.95 * (v.len() - 1) as f64;
            let i = at.floor() as usize;
            let j = (i + 1).min(v.len() - 1);
            Some(v[i] + (v[j] - v[i]) * (at - i as f64))
        })
        .collect();
    let thresholds = p95.iter().map(|v| v.unwrap_or(f64::INFINITY)).collect();
    let p95_filled = fill_missing(&p95);
    Calibration { p95, p95_filled, thresholds, counts }
}

fn fill_missing(arr: &[Option<f64>]) -> Vec<f64> {
    let n = arr.len() as i64;
    (0..n)
        .map(|b| {
            if let Some(v) = arr[b as usize] {
                return v;
            }
            let mut l = b - 1;
            let mut r = b + 1;
            while l >= 0 && arr[l as usize].is_none() {
                l -= 1;
            }
            while r < n && arr[r as usize].is_none() {
                r += 1;
            }
            match (l >= 0, r < n) {
                (true, true) => {
                    let (lv, rv) = (arr[l as usize].unwrap(), arr[r as usize].unwrap());
                    lv + (rv - lv) * (b - l) as f64 / (r - l) as f64
                }
                (true, false) => arr[l as usize].unwrap(),
                (false, true) => arr[r as usize].unwrap(),
                _ => -90.0,
            }
        })
        .collect()
}
