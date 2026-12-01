//! Iterative radix-2 FFT, identical in operation order to the MINI worker's
//! `makePlan` / `fft` (spec §1.2). Twiddles come from the recurrence, not from
//! per-bin cos/sin calls, so rounding matches the reference as closely as
//! possible.

pub struct Plan {
    n: usize,
    bit: Vec<u32>,
    steps: Vec<Step>,
}

struct Step {
    len: usize,
    re: Vec<f64>,
    im: Vec<f64>,
}

impl Plan {
    pub fn new(n: usize) -> Plan {
        assert!(n >= 2 && n.is_power_of_two(), "FFT size must be a power of two");
        let mut bit = vec![0u32; n];
        let mut j = 0usize;
        for i in 1..n {
            let mut k = n >> 1;
            while j & k != 0 {
                j ^= k;
                k >>= 1;
            }
            j ^= k;
            bit[i] = j as u32;
        }
        let mut steps = Vec::new();
        let mut len = 2usize;
        while len <= n {
            let angle = -2.0 * std::f64::consts::PI / len as f64;
            let wr = angle.cos();
            let wi = angle.sin();
            let half = len / 2;
            let mut tr = vec![0f64; half];
            let mut ti = vec![0f64; half];
            let (mut cr, mut ci) = (1.0f64, 0.0f64);
            for j in 0..half {
                tr[j] = cr;
                ti[j] = ci;
                let nr = cr * wr - ci * wi;
                ci = cr * wi + ci * wr;
                cr = nr;
            }
            steps.push(Step { len, re: tr, im: ti });
            len <<= 1;
        }
        Plan { n, bit, steps }
    }

    pub fn len(&self) -> usize {
        self.n
    }

    /// In-place transform. `inverse` flips the twiddle sign and divides by n.
    pub fn fft(&self, re: &mut [f64], im: &mut [f64], inverse: bool) {
        let n = self.n;
        assert!(re.len() == n && im.len() == n);
        for i in 1..n {
            let j = self.bit[i] as usize;
            if i < j {
                re.swap(i, j);
                im.swap(i, j);
            }
        }
        for s in &self.steps {
            let len = s.len;
            let half = len / 2;
            let mut i = 0;
            while i < n {
                for j in 0..half {
                    let u = i + j;
                    let v = u + half;
                    let cr = s.re[j];
                    let ci = if inverse { -s.im[j] } else { s.im[j] };
                    let tr = re[v] * cr - im[v] * ci;
                    let ti = re[v] * ci + im[v] * cr;
                    re[v] = re[u] - tr;
                    im[v] = im[u] - ti;
                    re[u] += tr;
                    im[u] += ti;
                }
                i += len;
            }
        }
        if inverse {
            let nf = n as f64;
            for i in 0..n {
                re[i] /= nf;
                im[i] /= nf;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_naive_dft() {
        let n = 64;
        let plan = Plan::new(n);
        let x: Vec<f64> = (0..n).map(|i| ((i * 7 % 13) as f64 - 6.0) / 6.0).collect();
        let mut re = x.clone();
        let mut im = vec![0.0; n];
        plan.fft(&mut re, &mut im, false);
        for k in 0..n {
            let (mut sr, mut si) = (0.0, 0.0);
            for (t, v) in x.iter().enumerate() {
                let a = -2.0 * std::f64::consts::PI * (k * t) as f64 / n as f64;
                sr += v * a.cos();
                si += v * a.sin();
            }
            assert!((re[k] - sr).abs() < 1e-9 && (im[k] - si).abs() < 1e-9, "bin {k}");
        }
    }

    #[test]
    fn round_trip() {
        let n = 32768;
        let plan = Plan::new(n);
        let x: Vec<f64> = (0..n).map(|i| ((i as f64) * 0.37).sin() * 0.5).collect();
        let mut re = x.clone();
        let mut im = vec![0.0; n];
        plan.fft(&mut re, &mut im, false);
        plan.fft(&mut re, &mut im, true);
        let err = re.iter().zip(&x).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max);
        assert!(err < 1e-12, "round trip error {err}");
    }
}
