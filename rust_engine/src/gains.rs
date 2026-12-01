//! ② EQ curve from the ISO 226 60-phon contour (spec §3).

use crate::bands::{freq, js_max, js_min, N};

const ISO_F: [f64; 29] = [20., 25., 31.5, 40., 50., 63., 80., 100., 125., 160., 200., 250., 315., 400., 500., 630., 800., 1000., 1250., 1600., 2000., 2500., 3150., 4000., 5000., 6300., 8000., 10000., 12500.];
const ISO_AF: [f64; 29] = [0.532, 0.506, 0.480, 0.455, 0.432, 0.409, 0.387, 0.367, 0.349, 0.330, 0.315, 0.301, 0.288, 0.276, 0.267, 0.259, 0.253, 0.250, 0.246, 0.244, 0.243, 0.243, 0.243, 0.242, 0.242, 0.245, 0.254, 0.271, 0.301];
const ISO_LU: [f64; 29] = [-31.6, -27.2, -23.0, -19.1, -15.9, -13.0, -10.3, -8.1, -6.2, -4.5, -3.1, -2.0, -1.1, -0.4, 0., 0.3, 0.5, 0., -2.7, -4.1, -1.0, 1.7, 2.5, 1.2, -2.1, -7.1, -11.2, -10.7, -3.1];
const ISO_TF: [f64; 29] = [78.5, 68.7, 59.5, 51.1, 44.0, 37.5, 31.5, 26.5, 22.1, 17.9, 14.4, 11.4, 8.6, 6.2, 4.4, 3.0, 2.2, 2.4, 3.5, 1.7, -1.3, -4.2, -6.0, -5.4, -1.5, 6.0, 12.6, 13.9, 12.3];

fn iso_spl(i: usize, phon: f64) -> f64 {
    let (a, u, t) = (ISO_AF[i], ISO_LU[i], ISO_TF[i]);
    let big_a = 4.47e-3 * (10f64.powf(0.025 * phon) - 1.15)
        + (0.4 * 10f64.powf((t + u) / 10.0 - 9.0)).powf(a);
    10.0 / a * big_a.log10() - u + 94.0
}

/// 60-phon contour relative to 1 kHz, log-interpolated.
pub fn iso_relative(f: f64) -> f64 {
    let f = js_max(ISO_F[0], js_min(ISO_F[28], f));
    let mut i = 0;
    while i < 27 && ISO_F[i + 1] < f {
        i += 1;
    }
    let t = (f / ISO_F[i]).ln() / (ISO_F[i + 1] / ISO_F[i]).ln();
    iso_spl(i, 60.0) * (1.0 - t) + iso_spl(i + 1, 60.0) * t - iso_spl(17, 60.0)
}

pub fn build_gains(db: &[f64], sr: f64) -> Vec<f64> {
    let mut offsets: Vec<f64> = (0..N)
        .filter(|&i| {
            let f = freq(i);
            f >= 55.0 && f <= js_min(12000.0, sr * 0.43)
        })
        .map(|i| db[i] - iso_relative(freq(i)))
        .collect();
    offsets.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let anchor = offsets.get(offsets.len() / 2).copied().unwrap_or(0.0);
    let active: Vec<bool> = (0..N)
        .map(|i| freq(i) >= 45.0 && freq(i) <= js_min(15500.0, sr * 0.46))
        .collect();
    let raw: Vec<f64> = (0..N)
        .map(|i| {
            let f = freq(i);
            if f < 45.0 || f > js_min(15500.0, sr * 0.46) {
                return 0.0;
            }
            let target = anchor + iso_relative(f);
            (target - db[i]) * 0.60
        })
        .collect();
    (0..N)
        .map(|i| {
            if !active[i] {
                return 0.0;
            }
            let (mut total, mut weight) = (0f64, 0f64);
            for j in i.saturating_sub(1)..=(i + 1).min(N - 1) {
                if !active[j] {
                    continue;
                }
                let w = if j == i { 2.0 } else { 1.0 };
                total += raw[j] * w;
                weight += w;
            }
            js_max(-36.0, js_min(36.0, total / js_max(weight, 1e-12)))
        })
        .collect()
}
