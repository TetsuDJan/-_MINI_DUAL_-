//! ⑤ MC128 multiband compressor (spec §6). Sine window, size 32768 / hop 8192.

use crate::bands::{freq, index, js_max, js_min, mc_amp, mc_db, HI, LO};
use crate::calib::Calibration;
use crate::fft::Plan;
use std::f64::consts::PI;

#[derive(Clone, Copy, Debug)]
pub struct McParams {
    pub f: f64,
    pub threshold: f64,
    pub ratio: f64,
    pub attack: f64,
    pub release: f64,
    pub knee: f64,
    pub makeup: f64,
}

const fn p(f: f64, threshold: f64, ratio: f64, attack: f64, release: f64, knee: f64, makeup: f64) -> McParams {
    McParams { f, threshold, ratio, attack, release, knee, makeup }
}

pub const MC_ANCHORS: [McParams; 10] = [
    p(20., -24., 2.5, 40., 300., 6., 0.),
    p(80., -22., 3., 30., 250., 6., 0.),
    p(180., -20., 2.5, 25., 200., 5., 0.),
    p(350., -18., 2., 20., 160., 5., 0.),
    p(750., -18., 2., 15., 130., 4., 0.),
    p(1500., -20., 1.8, 12., 110., 4., 0.),
    p(3000., -22., 1.8, 8., 90., 4., 0.),
    p(6000., -24., 1.6, 5., 70., 3., 0.),
    p(10000., -26., 1.5, 3., 60., 3., 0.),
    p(20000., -28., 1.5, 2., 50., 3., 0.),
];

/// Anchor parameters log-interpolated at f. (`threshold` is carried along but
/// unused: the real thresholds come from calibration.)
pub fn mc_at(f: f64) -> McParams {
    let mut j = 0;
    while j < MC_ANCHORS.len() - 2 && f > MC_ANCHORS[j + 1].f {
        j += 1;
    }
    let (a, b) = (MC_ANCHORS[j], MC_ANCHORS[j + 1]);
    let t = js_max(0.0, js_min(1.0, (f / a.f).ln() / (b.f / a.f).ln()));
    let l = |x: f64, y: f64| x + (y - x) * t;
    McParams {
        f,
        threshold: l(a.threshold, b.threshold),
        ratio: l(a.ratio, b.ratio),
        attack: l(a.attack, b.attack),
        release: l(a.release, b.release),
        knee: l(a.knee, b.knee),
        makeup: l(a.makeup, b.makeup),
    }
}

pub fn mc_reduction(x: f64, t: f64, r: f64, k: f64) -> f64 {
    let o = x - t;
    let f = 1.0 - 1.0 / r;
    if k <= 0.0 {
        return if o > 0.0 { -f * o } else { 0.0 };
    }
    if o <= -k / 2.0 {
        return 0.0;
    }
    if o >= k / 2.0 {
        return -f * o;
    }
    -f * (o + k / 2.0).powi(2) / (2.0 * k)
}

pub struct McResult {
    pub channels: Vec<Vec<f32>>,
    /// Sample peak before the whole-track scale.
    pub peak: f64,
    pub scale: f64,
    pub frames: usize,
    pub gr_avg: Vec<f64>,
}

pub fn render_mc(channels: &[Vec<f32>], sr: f64, calibration: &Calibration) -> McResult {
    let size = 32768usize;
    let hop = size / 4;
    let mask = size - 1;
    const B: usize = 128;
    let len = channels[0].len() as i64;
    let nc = channels.len();
    let win: Vec<f64> = (0..size).map(|i| (PI * (i as f64 + 0.5) / size as f64).sin()).collect();
    let mut bins: Vec<Vec<usize>> = vec![Vec::new(); B];
    let mut bin_band = vec![-1i32; size / 2 + 1];
    for k in 1..=size / 2 {
        let f = k as f64 * sr / size as f64;
        if f < LO || f > js_min(HI, sr / 2.0) {
            continue;
        }
        let b = index(f);
        bin_band[k] = b as i32;
        bins[b].push(k);
    }
    let fixed: Vec<McParams> = (0..B).map(|b| mc_at(freq(b))).collect();
    let att: Vec<f64> = fixed.iter().map(|v| (-(hop as f64) / sr / (v.attack / 1000.0)).exp()).collect();
    let rel: Vec<f64> = fixed.iter().map(|v| (-(hop as f64) / sr / (v.release / 1000.0)).exp()).collect();

    let mut out: Vec<Vec<f32>> = channels.iter().map(|x| vec![0f32; x.len()]).collect();
    let mut acc = vec![vec![0f64; size]; nc];
    let mut norm = vec![0f64; size];
    let mut env = [-100f64; B];
    let mut gains = [0f64; B];
    let mut gr_sum = [0f64; B];
    let mut gr_count = [0u32; B];
    let mut re = vec![vec![0f64; size]; nc];
    let mut im = vec![vec![0f64; size]; nc];
    let plan = Plan::new(size);
    let frames = ((len as f64 + (size / 2) as f64) / hop as f64).ceil() as i64;
    let mut finished: i64 = 0;
    let mut peak = 0f64;

    for frame in 0..frames {
        let pos = frame * hop as i64 - (size / 2) as i64;
        for c in 0..nc {
            let (rr, ii, x) = (&mut re[c], &mut im[c], &channels[c]);
            for i in 0..size {
                let ix = pos + i as i64;
                let s = if ix >= 0 && ix < len { x[ix as usize] as f64 } else { 0.0 };
                rr[i] = s * win[i];
                ii[i] = 0.0;
            }
            plan.fft(rr, ii, false);
        }
        for b in 0..B {
            let ids = &bins[b];
            if ids.is_empty() {
                gains[b] = mc_amp(fixed[b].makeup);
                continue;
            }
            // Summation order matches the reference: bins outer, channels inner.
            let mut power = 0f64;
            for &k in ids {
                for c in 0..nc {
                    power += re[c][k] * re[c][k] + im[c][k] * im[c][k];
                }
            }
            let rms = (power / (ids.len() * nc) as f64).sqrt() * 2.0 / (size as f64 * 0.5);
            let level = mc_db(rms);
            let s = if level > env[b] { att[b] } else { rel[b] };
            env[b] = s * env[b] + (1.0 - s) * level;
            let reduction = mc_reduction(env[b], calibration.thresholds[b], fixed[b].ratio, fixed[b].knee);
            gr_sum[b] += reduction;
            gr_count[b] += 1;
            gains[b] = mc_amp(reduction + fixed[b].makeup);
        }
        for c in 0..nc {
            let (rr, ii) = (&mut re[c], &mut im[c]);
            for k in 1..size / 2 {
                let b = bin_band[k];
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
            let nv = norm[slot];
            for c in 0..nc {
                let v = (acc[c][slot] / js_max(nv, 1e-8)) as f32;
                out[c][f] = v;
                peak = js_max(peak, (v as f64).abs());
                acc[c][slot] = 0.0;
            }
            norm[slot] = 0.0;
            finished += 1;
        }
    }
    let scale = if peak > 0.999 { 0.999 / peak } else { 1.0 };
    if scale < 1.0 {
        for y in out.iter_mut() {
            for v in y.iter_mut() {
                *v = (*v as f64 * scale) as f32;
            }
        }
    }
    let gr_avg = (0..B)
        .map(|i| if gr_count[i] > 0 { gr_sum[i] / gr_count[i] as f64 } else { 0.0 })
        .collect();
    McResult { channels: out, peak, scale, frames: frames as usize, gr_avg }
}

#[cfg(test)]
mod tests {
    use super::mc_reduction;

    #[test]
    fn reduction_regions() {
        // threshold -20, ratio 2 (f = 0.5), knee 6
        assert_eq!(mc_reduction(-30.0, -20.0, 2.0, 6.0), 0.0);
        assert_eq!(mc_reduction(-23.0, -20.0, 2.0, 6.0), 0.0); // o = -k/2
        assert_eq!(mc_reduction(-17.0, -20.0, 2.0, 6.0), -1.5); // o = k/2
        assert_eq!(mc_reduction(-20.0, -20.0, 2.0, 6.0), -0.5 * 9.0 / 12.0); // centre of knee
        assert_eq!(mc_reduction(-10.0, -20.0, 2.0, 0.0), -5.0); // hard knee
        assert_eq!(mc_reduction(-30.0, f64::INFINITY, 2.0, 6.0), 0.0); // empty band
    }
}
