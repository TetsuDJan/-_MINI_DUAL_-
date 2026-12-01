//! Tetsu's Touch engine — Rust port of the MINI worker's offline chain.
//!
//! spectrum → buildGains → EQ128 → calibrate → MC128 → AG128
//! → integrated LUFS → soft knee at a fixed −11 LUFS.
//!
//! Spec: `Tetsus_Touch_Rust_Engine_사양서_v0.1.md`. The HRTF stage of the
//! original MINI is intentionally removed.
//!
//! MIT License, Copyright (c) 2026 Tetsu audio contributors.

pub mod ag;
pub mod bands;
pub mod calib;
pub mod eq;
pub mod fft;
pub mod gains;
pub mod lufs;
pub mod master;
pub mod mc;
pub mod spectrum;

pub use ag::render_ag128;
pub use calib::{calibrate, Calibration};
pub use eq::render_eq;
pub use gains::build_gains;
pub use lufs::measure_integrated_lufs;
pub use master::{normalize_and_soft_compress, Master, TARGET_LUFS};
pub use mc::{render_mc, McResult};
pub use spectrum::spectrum;

/// Every intermediate result of one run, for inspection and verification.
pub struct EngineOutput {
    pub spectrum_db: Vec<f64>,
    pub gains_db: Vec<f64>,
    pub eq: Vec<Vec<f32>>,
    pub calibration: Calibration,
    pub mc: McResult,
    pub ag: Vec<Vec<f32>>,
    pub master: Master,
}

/// Run the whole chain on one track. `channels` must be non-empty and all the
/// same length; `sr` is used as is (no resampling).
pub fn process(channels: &[Vec<f32>], sr: f64) -> EngineOutput {
    assert!(!channels.is_empty(), "at least one channel required");
    let len = channels[0].len();
    assert!(channels.iter().all(|c| c.len() == len), "channels must have equal length");
    let spectrum_db = spectrum(channels, sr);
    let gains_db = build_gains(&spectrum_db, sr);
    let eq = render_eq(channels, sr, &gains_db);
    let calibration = calibrate(&eq, sr);
    let mc = render_mc(&eq, sr, &calibration);
    let ag = render_ag128(&mc.channels, sr);
    let master = normalize_and_soft_compress(&ag, sr);
    EngineOutput { spectrum_db, gains_db, eq, calibration, mc, ag, master }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Mono, shorter than one 32768 FFT frame: no panic, finite output.
    #[test]
    fn mono_short_input() {
        let x: Vec<f32> = (0..10_000).map(|i| (i as f32 * 0.05).sin() * 0.3).collect();
        let o = process(&[x], 44100.0);
        assert_eq!(o.master.channels.len(), 1);
        assert_eq!(o.master.channels[0].len(), 10_000);
        assert!(o.master.channels[0].iter().all(|v| v.is_finite()));
        assert!(o.spectrum_db.iter().all(|&v| v == -140.0)); // spec §2 note
    }

    /// Digital silence: LUFS is -inf, so the master gain stays 0 dB.
    #[test]
    fn silence() {
        let o = process(&[vec![0.0f32; 50_000], vec![0.0f32; 50_000]], 48000.0);
        assert_eq!(o.master.lufs, f64::NEG_INFINITY);
        assert_eq!(o.master.gain_db, 0.0);
        assert!(o.master.channels.iter().flatten().all(|&v| v == 0.0));
    }
}
