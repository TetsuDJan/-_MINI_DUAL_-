//! Compare the Rust engine against the golden files made by `golden.mjs`.
//!
//! usage: verify <golden out dir> [--md <report.md>]
//!
//! For each signal (A_sweep, B_pink, C_music) the golden dir holds
//! S0_input … S4_final (32-bit float WAV) and report.json.
//!
//! Mode A: run the whole chain from S0 and compare every stage.
//! Mode B: feed each stage the golden output of the previous stage, so an
//!         error in one stage cannot leak into the next (spec §10).

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::time::Instant;
use tetsus_touch_engine as eng;

// ---------------------------------------------------------------- WAV

struct Wav {
    sr: f64,
    channels: Vec<Vec<f32>>,
}

fn read_wav_f32(path: &str) -> Wav {
    let b = std::fs::read(path).unwrap_or_else(|e| panic!("{path}: {e}"));
    assert!(&b[0..4] == b"RIFF" && &b[8..12] == b"WAVE", "{path}: not RIFF/WAVE");
    let u16le = |o: usize| u16::from_le_bytes([b[o], b[o + 1]]);
    let u32le = |o: usize| u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]);
    let (mut fmt, mut nc, mut sr, mut bits) = (0u16, 0usize, 0u32, 0u16);
    let mut o = 12;
    while o + 8 <= b.len() {
        let id = &b[o..o + 4];
        let size = u32le(o + 4) as usize;
        let body = o + 8;
        if id == b"fmt " {
            fmt = u16le(body);
            nc = u16le(body + 2) as usize;
            sr = u32le(body + 4);
            bits = u16le(body + 14);
        } else if id == b"data" {
            assert!(fmt == 3 && bits == 32, "{path}: expected 32-bit float WAV");
            let frames = size / (4 * nc);
            let mut ch = vec![vec![0f32; frames]; nc];
            for i in 0..frames {
                for c in 0..nc {
                    let p = body + (i * nc + c) * 4;
                    ch[c][i] = f32::from_le_bytes([b[p], b[p + 1], b[p + 2], b[p + 3]]);
                }
            }
            return Wav { sr: sr as f64, channels: ch };
        }
        o = body + size + (size & 1);
    }
    panic!("{path}: no data chunk");
}

// ---------------------------------------------------------------- JSON (minimal)

#[derive(Debug, Clone)]
enum J {
    Null,
    Bool(#[allow(dead_code)] bool),
    Num(f64),
    Str(String),
    Arr(Vec<J>),
    Obj(BTreeMap<String, J>),
}

impl J {
    fn get(&self, k: &str) -> &J {
        match self {
            J::Obj(m) => m.get(k).unwrap_or_else(|| panic!("missing key {k}")),
            _ => panic!("not an object at {k}"),
        }
    }
    /// Numbers, plus the strings "Infinity"/"-Infinity"/"NaN" that golden.mjs
    /// writes for non-finite values.
    fn num(&self) -> f64 {
        match self {
            J::Num(v) => *v,
            J::Str(s) if s == "Infinity" => f64::INFINITY,
            J::Str(s) if s == "-Infinity" => f64::NEG_INFINITY,
            J::Str(s) if s == "NaN" => f64::NAN,
            J::Null => f64::NAN,
            other => panic!("not a number: {other:?}"),
        }
    }
    fn nums(&self) -> Vec<f64> {
        match self {
            J::Arr(a) => a.iter().map(J::num).collect(),
            _ => panic!("not an array"),
        }
    }
}

struct P<'a> {
    s: &'a [u8],
    i: usize,
}

impl<'a> P<'a> {
    fn ws(&mut self) {
        while self.i < self.s.len() && (self.s[self.i] as char).is_ascii_whitespace() {
            self.i += 1;
        }
    }
    fn val(&mut self) -> J {
        self.ws();
        match self.s[self.i] {
            b'{' => {
                self.i += 1;
                let mut m = BTreeMap::new();
                loop {
                    self.ws();
                    if self.s[self.i] == b'}' {
                        self.i += 1;
                        break;
                    }
                    let k = match self.val() {
                        J::Str(s) => s,
                        _ => panic!("bad key"),
                    };
                    self.ws();
                    assert_eq!(self.s[self.i], b':');
                    self.i += 1;
                    let v = self.val();
                    m.insert(k, v);
                    self.ws();
                    if self.s[self.i] == b',' {
                        self.i += 1;
                    }
                }
                J::Obj(m)
            }
            b'[' => {
                self.i += 1;
                let mut a = Vec::new();
                loop {
                    self.ws();
                    if self.s[self.i] == b']' {
                        self.i += 1;
                        break;
                    }
                    a.push(self.val());
                    self.ws();
                    if self.s[self.i] == b',' {
                        self.i += 1;
                    }
                }
                J::Arr(a)
            }
            b'"' => {
                self.i += 1;
                let mut out = String::new();
                while self.s[self.i] != b'"' {
                    if self.s[self.i] == b'\\' {
                        self.i += 1;
                        match self.s[self.i] {
                            b'n' => out.push('\n'),
                            b't' => out.push('\t'),
                            b'u' => {
                                let h = std::str::from_utf8(&self.s[self.i + 1..self.i + 5]).unwrap();
                                out.push(char::from_u32(u32::from_str_radix(h, 16).unwrap()).unwrap_or('?'));
                                self.i += 4;
                            }
                            c => out.push(c as char),
                        }
                        self.i += 1;
                    } else {
                        let start = self.i;
                        while self.s[self.i] != b'"' && self.s[self.i] != b'\\' {
                            self.i += 1;
                        }
                        out.push_str(std::str::from_utf8(&self.s[start..self.i]).unwrap());
                    }
                }
                self.i += 1;
                J::Str(out)
            }
            b't' => {
                self.i += 4;
                J::Bool(true)
            }
            b'f' => {
                self.i += 5;
                J::Bool(false)
            }
            b'n' => {
                self.i += 4;
                J::Null
            }
            _ => {
                let start = self.i;
                while self.i < self.s.len() && b"+-0123456789.eE".contains(&self.s[self.i]) {
                    self.i += 1;
                }
                J::Num(std::str::from_utf8(&self.s[start..self.i]).unwrap().parse().unwrap())
            }
        }
    }
}

fn read_json(path: &str) -> J {
    let s = std::fs::read(path).unwrap_or_else(|e| panic!("{path}: {e}"));
    P { s: &s, i: 0 }.val()
}

// ---------------------------------------------------------------- comparisons

/// One row of the result table.
struct Row {
    mode: &'static str,
    stage: &'static str,
    item: String,
    value: String,
    limit: String,
    pass: bool,
}

/// Largest absolute difference; equal infinities count as 0.
fn max_abs_diff(a: &[f64], b: &[f64]) -> f64 {
    assert_eq!(a.len(), b.len());
    a.iter()
        .zip(b)
        .map(|(x, y)| if x == y { 0.0 } else { (x - y).abs() })
        .fold(0.0, |m, d| if d.is_nan() || d > m { d } else { m })
}

struct SampleDiff {
    max: f64,
    rms_db: f64,
    identical: usize,
    total: usize,
}

fn sample_diff(a: &[Vec<f32>], b: &[Vec<f32>]) -> SampleDiff {
    assert_eq!(a.len(), b.len(), "channel count");
    let (mut max, mut sum, mut identical, mut total) = (0f64, 0f64, 0usize, 0usize);
    for (x, y) in a.iter().zip(b) {
        assert_eq!(x.len(), y.len(), "length");
        for (&p, &q) in x.iter().zip(y) {
            let d = (p as f64 - q as f64).abs();
            if d > max {
                max = d;
            }
            if p.to_bits() == q.to_bits() {
                identical += 1;
            }
            sum += d * d;
            total += 1;
        }
    }
    let rms_db = if sum == 0.0 { f64::NEG_INFINITY } else { 10.0 * (sum / total as f64).log10() };
    SampleDiff { max, rms_db, identical, total }
}

const SAMPLE_MAX: f64 = 1e-5;
const SAMPLE_RMS_DB: f64 = -100.0;
const ARRAY_DB: f64 = 0.001;
const LUFS_LU: f64 = 0.01;
const SCALAR_DB: f64 = 0.01;

fn fmt_db(v: f64) -> String {
    if v == f64::NEG_INFINITY {
        "−∞".into()
    } else {
        format!("{v:.1}")
    }
}

fn row_samples(rows: &mut Vec<Row>, mode: &'static str, stage: &'static str, ours: &[Vec<f32>], gold: &[Vec<f32>]) {
    let d = sample_diff(ours, gold);
    rows.push(Row {
        mode,
        stage,
        item: "samples".into(),
        value: format!(
            "max {:.2e}, diff RMS {} dBFS, differing {} / {} samples",
            d.max,
            fmt_db(d.rms_db),
            d.total - d.identical,
            d.total
        ),
        limit: format!("max < {SAMPLE_MAX:.0e}, RMS < {SAMPLE_RMS_DB} dBFS"),
        pass: d.max < SAMPLE_MAX && d.rms_db < SAMPLE_RMS_DB,
    });
}

fn row_array(rows: &mut Vec<Row>, mode: &'static str, stage: &'static str, item: &str, ours: &[f64], gold: &[f64], limit: f64, unit: &str) {
    let d = max_abs_diff(ours, gold);
    rows.push(Row {
        mode,
        stage,
        item: item.into(),
        value: format!("max diff {d:.2e} {unit}"),
        limit: format!("< {limit} {unit}"),
        pass: d < limit,
    });
}

fn row_scalar(rows: &mut Vec<Row>, mode: &'static str, stage: &'static str, item: &str, ours: f64, gold: f64, limit: f64, unit: &str) {
    let d = if ours == gold { 0.0 } else { (ours - gold).abs() };
    rows.push(Row {
        mode,
        stage,
        item: item.into(),
        value: format!("rust {ours:.6} / gold {gold:.6} (diff {d:.2e})"),
        limit: format!("< {limit} {unit}"),
        pass: d < limit,
    });
}

/// golden.mjs rounds arrays to 6 decimals; round ours the same way so the
/// comparison is not dominated by that rounding.
fn r6(v: &[f64]) -> Vec<f64> {
    v.iter().map(|&x| if x.is_finite() { (x * 1e6).round() / 1e6 } else { x }).collect()
}

fn verify_signal(dir: &str, name: &str, out: &mut String) -> (usize, usize) {
    let base = format!("{dir}/{name}");
    let s: Vec<Wav> = ["S0_input", "S1_eq128", "S2_mc128", "S3_ag128", "S4_final"]
        .iter()
        .map(|f| read_wav_f32(&format!("{base}/{f}.wav")))
        .collect();
    let rep = read_json(&format!("{base}/report.json"));
    let sr = s[0].sr;
    let st5 = rep.get("stage5_mc");
    let st8 = rep.get("stage8_master");
    let mut rows = Vec::new();

    // ---- Mode A: whole chain from S0
    let t0 = Instant::now();
    let o = eng::process(&s[0].channels, sr);
    let chain_ms = t0.elapsed().as_millis();
    let final_lufs = eng::measure_integrated_lufs(&o.master.channels, sr);
    let a = "A";
    row_array(&mut rows, a, "① spectrum", "db[128]", &r6(&o.spectrum_db), &rep.get("stage1_spectrum_db").nums(), ARRAY_DB, "dB");
    row_array(&mut rows, a, "② buildGains", "gains[128]", &r6(&o.gains_db), &rep.get("stage2_gains_db").nums(), ARRAY_DB, "dB");
    row_samples(&mut rows, a, "③ EQ128", &o.eq, &s[1].channels);
    row_array(&mut rows, a, "④ calibrate", "thresholds[128]", &r6(&o.calibration.thresholds), &rep.get("stage4_thresholds_db").nums(), ARRAY_DB, "dB");
    row_array(&mut rows, a, "④ calibrate", "p95[128]", &r6(&o.calibration.p95_filled), &rep.get("stage4_p95_db").nums(), ARRAY_DB, "dB");
    row_samples(&mut rows, a, "⑤ MC128", &o.mc.channels, &s[2].channels);
    row_scalar(&mut rows, a, "⑤ MC128", "peak (before scale)", o.mc.peak, st5.get("peakBeforeScale").num(), SAMPLE_MAX, "");
    row_scalar(&mut rows, a, "⑤ MC128", "scale", o.mc.scale, st5.get("scale").num(), SAMPLE_MAX, "");
    row_scalar(&mut rows, a, "⑤ MC128", "frames", o.mc.frames as f64, st5.get("frames").num(), 0.5, "");
    row_array(&mut rows, a, "⑤ MC128", "grAvg[128]", &r6(&o.mc.gr_avg), &st5.get("grAvg_db").nums(), ARRAY_DB, "dB");
    row_samples(&mut rows, a, "⑥ AG128", &o.ag, &s[3].channels);
    row_scalar(&mut rows, a, "⑦ LUFS", "before master", o.master.lufs, st8.get("lufsBefore").num(), LUFS_LU, "LU");
    row_scalar(&mut rows, a, "⑦ LUFS", "after master (re-measured)", final_lufs, st8.get("lufsAfter_remeasured").num(), LUFS_LU, "LU");
    row_samples(&mut rows, a, "⑧ master", &o.master.channels, &s[4].channels);
    row_scalar(&mut rows, a, "⑧ master", "gainDb", o.master.gain_db, st8.get("gainDb").num(), SCALAR_DB, "dB");
    row_scalar(&mut rows, a, "⑧ master", "maxGR", o.master.max_gr, st8.get("maxGR_db").num(), SCALAR_DB, "dB");
    row_scalar(&mut rows, a, "⑧ master", "outputPeak", o.master.output_peak, st8.get("outputPeak").num(), SAMPLE_MAX, "");

    // ---- Mode B: every stage from the golden previous stage
    let b = "B";
    let cal = eng::calibrate(&s[1].channels, sr);
    row_array(&mut rows, b, "④ calibrate", "thresholds[128] (from gold S1)", &r6(&cal.thresholds), &rep.get("stage4_thresholds_db").nums(), ARRAY_DB, "dB");
    let mc = eng::render_mc(&s[1].channels, sr, &cal);
    row_samples(&mut rows, b, "⑤ MC128", &mc.channels, &s[2].channels);
    row_scalar(&mut rows, b, "⑤ MC128", "peak (before scale)", mc.peak, st5.get("peakBeforeScale").num(), SAMPLE_MAX, "");
    let ag = eng::render_ag128(&s[2].channels, sr);
    row_samples(&mut rows, b, "⑥ AG128", &ag, &s[3].channels);
    let l3 = eng::measure_integrated_lufs(&s[3].channels, sr);
    row_scalar(&mut rows, b, "⑦ LUFS", "on gold S3", l3, st8.get("lufsBefore").num(), LUFS_LU, "LU");
    let l4 = eng::measure_integrated_lufs(&s[4].channels, sr);
    row_scalar(&mut rows, b, "⑦ LUFS", "on gold S4", l4, st8.get("lufsAfter_remeasured").num(), LUFS_LU, "LU");
    let m = eng::normalize_and_soft_compress(&s[3].channels, sr);
    row_samples(&mut rows, b, "⑧ master", &m.channels, &s[4].channels);
    row_scalar(&mut rows, b, "⑧ master", "gainDb", m.gain_db, st8.get("gainDb").num(), SCALAR_DB, "dB");
    row_scalar(&mut rows, b, "⑧ master", "maxGR", m.max_gr, st8.get("maxGR_db").num(), SCALAR_DB, "dB");

    let pass = rows.iter().filter(|r| r.pass).count();
    let _ = writeln!(
        out,
        "\n### {name}  ({} ch, {} Hz, {} frames · Rust chain {} ms · {}/{} pass)\n",
        s[0].channels.len(),
        sr,
        s[0].channels[0].len(),
        chain_ms,
        pass,
        rows.len()
    );
    let _ = writeln!(out, "| mode | stage | item | result | limit | |\n|---|---|---|---|---|---|");
    for r in &rows {
        let _ = writeln!(
            out,
            "| {} | {} | {} | {} | {} | {} |",
            r.mode,
            r.stage,
            r.item,
            r.value,
            r.limit,
            if r.pass { "PASS" } else { "**FAIL**" }
        );
    }
    (pass, rows.len())
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!("usage: verify <golden out dir> [--md <report.md>]");
        std::process::exit(2);
    }
    let dir = &args[1];
    let md = args.iter().position(|a| a == "--md").map(|i| args[i + 1].clone());
    let mut out = String::new();
    let _ = writeln!(out, "## Rust engine vs golden (golden.mjs)");
    let _ = writeln!(out, "\nMode A = whole Rust chain from S0. Mode B = each stage fed the golden previous stage.");
    let (mut pass, mut total) = (0, 0);
    for name in ["A_sweep", "B_pink", "C_music"] {
        let (p, t) = verify_signal(dir, name, &mut out);
        pass += p;
        total += t;
    }
    let _ = writeln!(out, "\n**Total: {pass}/{total} pass**");
    print!("{out}");
    if let Some(path) = md {
        std::fs::write(&path, &out).unwrap();
    }
    std::process::exit(if pass == total { 0 } else { 1 });
}
