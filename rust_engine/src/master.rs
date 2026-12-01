//! ⑧ Loudness normalisation to a fixed −11 LUFS plus a static soft knee
//! (spec §9). Not a limiter: at most 3 dB of reduction, so peaks that are
//! still above +3 dBFS after the gain leave above 0 dBFS (left for Tetsu to
//! decide; kept exactly as the reference does).

use crate::bands::js_max;
use crate::lufs::measure_integrated_lufs;

pub const TARGET_LUFS: f64 = -11.0;

pub struct Master {
    pub channels: Vec<Vec<f32>>,
    pub lufs: f64,
    pub gain_db: f64,
    pub max_gr: f64,
    pub input_peak: f64,
    pub output_peak: f64,
}

pub fn reduction(db: f64) -> f64 {
    let knee = 2.0;
    let x = db + knee / 2.0;
    if x <= 0.0 {
        return 0.0;
    }
    if x < knee {
        return (x * x / (2.0 * knee)).min(3.0);
    }
    (x - knee / 2.0).min(3.0)
}

pub fn normalize_and_soft_compress(channels: &[Vec<f32>], sr: f64) -> Master {
    let lufs = measure_integrated_lufs(channels, sr);
    let gain_db = if lufs.is_finite() { TARGET_LUFS - lufs } else { 0.0 };
    let gain = 10f64.powf(gain_db / 20.0);
    let n = channels[0].len();
    let mut output: Vec<Vec<f32>> = channels.iter().map(|_| vec![0f32; n]).collect();
    let (mut input_peak, mut output_peak, mut max_gr) = (0f64, 0f64, 0f64);
    for i in 0..n {
        let mut peak = 0f64;
        for x in channels {
            peak = js_max(peak, (x[i] as f64 * gain).abs());
        }
        input_peak = js_max(input_peak, peak);
        let db = 20.0 * js_max(peak, 1e-12).log10();
        let gr = reduction(db);
        let g = 10f64.powf(-gr / 20.0);
        max_gr = js_max(max_gr, gr);
        for (c, x) in channels.iter().enumerate() {
            let v = x[i] as f64 * gain * g;
            output[c][i] = v as f32;
            output_peak = js_max(output_peak, v.abs());
        }
    }
    Master { channels: output, lufs, gain_db, max_gr, input_peak, output_peak }
}

#[cfg(test)]
mod tests {
    use super::reduction;

    #[test]
    fn soft_knee_regions() {
        assert_eq!(reduction(-1.0), 0.0); // knee start
        assert_eq!(reduction(-10.0), 0.0);
        assert_eq!(reduction(0.0), 0.25); // x = 1 -> 1/4
        assert_eq!(reduction(1.0), 1.0); // knee end, both branches agree
        assert_eq!(reduction(3.0), 3.0);
        assert_eq!(reduction(5.0), 3.0); // capped: not a limiter
    }
}
