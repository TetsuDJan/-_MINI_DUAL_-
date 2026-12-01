# 검증 결과 — Rust 엔진 vs 정답 파일

- 날짜: 2026-12-01
- 정답 파일: `golden.mjs` (LALA 묶음 v0.1) + 원본 `테츠손길_MINI_최종본.html` (SHA-256 `32d273c1507ee153523cd2cf6786db3855a852f25e0ed9bd7f69123b793fe9fb`)
  - 다시 만든 정답 파일이 LALA 묶음 `reports/`와 단계별 SHA-256까지 모두 같은 것을 먼저 확인했음
- 실행 환경: Linux x86_64, rustc 1.97.0, `cargo build --release` (네이티브. WASM은 아직 검증 안 함)
- 합격선: 사양서 §10 그대로
- 명령: `cargo run --release --bin verify -- <golden out 폴더> --md VERIFY.md`

## 요약
- **78 / 78 합격** (음원 3종 × 26항목)
- 샘플 출력: 3종 × 각 단계 1,920,000 샘플 중 비트까지 다른 샘플은 **C 음원 MC128의 1개뿐** (차이 5.8e-11). 그 1개가 AG128·최종 단계로 이어져도 차이는 1e-13 수준
- ①②④ 배열, ⑦ LUFS, ⑧ gainDb·maxGR: 차이 0 (C 최종 LUFS만 2e-14)
- 처리 시간 (20초 스테레오 48 kHz, 체인 전체): Rust 약 1.6~2.3초 / 원본 JS(Node) 약 6~7초

## 미검증
- 이 PC(Linux x86_64) 네이티브 빌드만 확인. WASM 빌드, 폰 크롬에서 돌린 결과는 2단계에서 확인
- 실제 노래로는 확인 못 함 (합성 음원 3종만)
- C 음원 1샘플 차이의 정확한 원인 (수학 함수 마지막 자리 차이로 추정, 확인 못 함)

Mode A = whole Rust chain from S0. Mode B = each stage fed the golden previous stage.

### A_sweep  (2 ch, 48000 Hz, 960000 frames · Rust chain 1700 ms · 26/26 pass)

| mode | stage | item | result | limit | |
|---|---|---|---|---|---|
| A | ① spectrum | db[128] | max diff 0.00e0 dB | < 0.001 dB | PASS |
| A | ② buildGains | gains[128] | max diff 0.00e0 dB | < 0.001 dB | PASS |
| A | ③ EQ128 | samples | max 0.00e0, diff RMS −∞ dBFS, differing 0 / 1920000 samples | max < 1e-5, RMS < -100 dBFS | PASS |
| A | ④ calibrate | thresholds[128] | max diff 0.00e0 dB | < 0.001 dB | PASS |
| A | ④ calibrate | p95[128] | max diff 0.00e0 dB | < 0.001 dB | PASS |
| A | ⑤ MC128 | samples | max 0.00e0, diff RMS −∞ dBFS, differing 0 / 1920000 samples | max < 1e-5, RMS < -100 dBFS | PASS |
| A | ⑤ MC128 | peak (before scale) | rust 0.934573 / gold 0.934573 (diff 0.00e0) | < 0.00001  | PASS |
| A | ⑤ MC128 | scale | rust 1.000000 / gold 1.000000 (diff 0.00e0) | < 0.00001  | PASS |
| A | ⑤ MC128 | frames | rust 120.000000 / gold 120.000000 (diff 0.00e0) | < 0.5  | PASS |
| A | ⑤ MC128 | grAvg[128] | max diff 0.00e0 dB | < 0.001 dB | PASS |
| A | ⑥ AG128 | samples | max 0.00e0, diff RMS −∞ dBFS, differing 0 / 1920000 samples | max < 1e-5, RMS < -100 dBFS | PASS |
| A | ⑦ LUFS | before master | rust -11.579595 / gold -11.579595 (diff 0.00e0) | < 0.01 LU | PASS |
| A | ⑦ LUFS | after master (re-measured) | rust -11.000000 / gold -11.000000 (diff 0.00e0) | < 0.01 LU | PASS |
| A | ⑧ master | samples | max 0.00e0, diff RMS −∞ dBFS, differing 0 / 1920000 samples | max < 1e-5, RMS < -100 dBFS | PASS |
| A | ⑧ master | gainDb | rust 0.579595 / gold 0.579595 (diff 0.00e0) | < 0.01 dB | PASS |
| A | ⑧ master | maxGR | rust 0.000000 / gold 0.000000 (diff 0.00e0) | < 0.01 dB | PASS |
| A | ⑧ master | outputPeak | rust 0.527193 / gold 0.527193 (diff 0.00e0) | < 0.00001  | PASS |
| B | ④ calibrate | thresholds[128] (from gold S1) | max diff 0.00e0 dB | < 0.001 dB | PASS |
| B | ⑤ MC128 | samples | max 0.00e0, diff RMS −∞ dBFS, differing 0 / 1920000 samples | max < 1e-5, RMS < -100 dBFS | PASS |
| B | ⑤ MC128 | peak (before scale) | rust 0.934573 / gold 0.934573 (diff 0.00e0) | < 0.00001  | PASS |
| B | ⑥ AG128 | samples | max 0.00e0, diff RMS −∞ dBFS, differing 0 / 1920000 samples | max < 1e-5, RMS < -100 dBFS | PASS |
| B | ⑦ LUFS | on gold S3 | rust -11.579595 / gold -11.579595 (diff 0.00e0) | < 0.01 LU | PASS |
| B | ⑦ LUFS | on gold S4 | rust -11.000000 / gold -11.000000 (diff 0.00e0) | < 0.01 LU | PASS |
| B | ⑧ master | samples | max 0.00e0, diff RMS −∞ dBFS, differing 0 / 1920000 samples | max < 1e-5, RMS < -100 dBFS | PASS |
| B | ⑧ master | gainDb | rust 0.579595 / gold 0.579595 (diff 0.00e0) | < 0.01 dB | PASS |
| B | ⑧ master | maxGR | rust 0.000000 / gold 0.000000 (diff 0.00e0) | < 0.01 dB | PASS |

### B_pink  (2 ch, 48000 Hz, 960000 frames · Rust chain 1679 ms · 26/26 pass)

| mode | stage | item | result | limit | |
|---|---|---|---|---|---|
| A | ① spectrum | db[128] | max diff 0.00e0 dB | < 0.001 dB | PASS |
| A | ② buildGains | gains[128] | max diff 0.00e0 dB | < 0.001 dB | PASS |
| A | ③ EQ128 | samples | max 0.00e0, diff RMS −∞ dBFS, differing 0 / 1920000 samples | max < 1e-5, RMS < -100 dBFS | PASS |
| A | ④ calibrate | thresholds[128] | max diff 0.00e0 dB | < 0.001 dB | PASS |
| A | ④ calibrate | p95[128] | max diff 0.00e0 dB | < 0.001 dB | PASS |
| A | ⑤ MC128 | samples | max 0.00e0, diff RMS −∞ dBFS, differing 0 / 1920000 samples | max < 1e-5, RMS < -100 dBFS | PASS |
| A | ⑤ MC128 | peak (before scale) | rust 0.748250 / gold 0.748250 (diff 0.00e0) | < 0.00001  | PASS |
| A | ⑤ MC128 | scale | rust 1.000000 / gold 1.000000 (diff 0.00e0) | < 0.00001  | PASS |
| A | ⑤ MC128 | frames | rust 120.000000 / gold 120.000000 (diff 0.00e0) | < 0.5  | PASS |
| A | ⑤ MC128 | grAvg[128] | max diff 0.00e0 dB | < 0.001 dB | PASS |
| A | ⑥ AG128 | samples | max 0.00e0, diff RMS −∞ dBFS, differing 0 / 1920000 samples | max < 1e-5, RMS < -100 dBFS | PASS |
| A | ⑦ LUFS | before master | rust -10.462710 / gold -10.462710 (diff 0.00e0) | < 0.01 LU | PASS |
| A | ⑦ LUFS | after master (re-measured) | rust -11.000000 / gold -11.000000 (diff 0.00e0) | < 0.01 LU | PASS |
| A | ⑧ master | samples | max 0.00e0, diff RMS −∞ dBFS, differing 0 / 1920000 samples | max < 1e-5, RMS < -100 dBFS | PASS |
| A | ⑧ master | gainDb | rust -0.537290 / gold -0.537290 (diff 0.00e0) | < 0.01 dB | PASS |
| A | ⑧ master | maxGR | rust 0.000000 / gold 0.000000 (diff 0.00e0) | < 0.01 dB | PASS |
| A | ⑧ master | outputPeak | rust 0.686639 / gold 0.686639 (diff 0.00e0) | < 0.00001  | PASS |
| B | ④ calibrate | thresholds[128] (from gold S1) | max diff 0.00e0 dB | < 0.001 dB | PASS |
| B | ⑤ MC128 | samples | max 0.00e0, diff RMS −∞ dBFS, differing 0 / 1920000 samples | max < 1e-5, RMS < -100 dBFS | PASS |
| B | ⑤ MC128 | peak (before scale) | rust 0.748250 / gold 0.748250 (diff 0.00e0) | < 0.00001  | PASS |
| B | ⑥ AG128 | samples | max 0.00e0, diff RMS −∞ dBFS, differing 0 / 1920000 samples | max < 1e-5, RMS < -100 dBFS | PASS |
| B | ⑦ LUFS | on gold S3 | rust -10.462710 / gold -10.462710 (diff 0.00e0) | < 0.01 LU | PASS |
| B | ⑦ LUFS | on gold S4 | rust -11.000000 / gold -11.000000 (diff 0.00e0) | < 0.01 LU | PASS |
| B | ⑧ master | samples | max 0.00e0, diff RMS −∞ dBFS, differing 0 / 1920000 samples | max < 1e-5, RMS < -100 dBFS | PASS |
| B | ⑧ master | gainDb | rust -0.537290 / gold -0.537290 (diff 0.00e0) | < 0.01 dB | PASS |
| B | ⑧ master | maxGR | rust 0.000000 / gold 0.000000 (diff 0.00e0) | < 0.01 dB | PASS |

### C_music  (2 ch, 48000 Hz, 960000 frames · Rust chain 1567 ms · 26/26 pass)

| mode | stage | item | result | limit | |
|---|---|---|---|---|---|
| A | ① spectrum | db[128] | max diff 0.00e0 dB | < 0.001 dB | PASS |
| A | ② buildGains | gains[128] | max diff 0.00e0 dB | < 0.001 dB | PASS |
| A | ③ EQ128 | samples | max 0.00e0, diff RMS −∞ dBFS, differing 0 / 1920000 samples | max < 1e-5, RMS < -100 dBFS | PASS |
| A | ④ calibrate | thresholds[128] | max diff 0.00e0 dB | < 0.001 dB | PASS |
| A | ④ calibrate | p95[128] | max diff 0.00e0 dB | < 0.001 dB | PASS |
| A | ⑤ MC128 | samples | max 5.82e-11, diff RMS -267.5 dBFS, differing 1 / 1920000 samples | max < 1e-5, RMS < -100 dBFS | PASS |
| A | ⑤ MC128 | peak (before scale) | rust 0.705715 / gold 0.705715 (diff 0.00e0) | < 0.00001  | PASS |
| A | ⑤ MC128 | scale | rust 1.000000 / gold 1.000000 (diff 0.00e0) | < 0.00001  | PASS |
| A | ⑤ MC128 | frames | rust 120.000000 / gold 120.000000 (diff 0.00e0) | < 0.5  | PASS |
| A | ⑤ MC128 | grAvg[128] | max diff 0.00e0 dB | < 0.001 dB | PASS |
| A | ⑥ AG128 | samples | max 5.68e-14, diff RMS -327.7 dBFS, differing 1 / 1920000 samples | max < 1e-5, RMS < -100 dBFS | PASS |
| A | ⑦ LUFS | before master | rust -19.493402 / gold -19.493402 (diff 0.00e0) | < 0.01 LU | PASS |
| A | ⑦ LUFS | after master (re-measured) | rust -11.040933 / gold -11.040933 (diff 2.13e-14) | < 0.01 LU | PASS |
| A | ⑧ master | samples | max 1.14e-13, diff RMS -321.7 dBFS, differing 1 / 1920000 samples | max < 1e-5, RMS < -100 dBFS | PASS |
| A | ⑧ master | gainDb | rust 8.493402 / gold 8.493402 (diff 0.00e0) | < 0.01 dB | PASS |
| A | ⑧ master | maxGR | rust 3.000000 / gold 3.000000 (diff 0.00e0) | < 0.01 dB | PASS |
| A | ⑧ master | outputPeak | rust 1.185302 / gold 1.185302 (diff 0.00e0) | < 0.00001  | PASS |
| B | ④ calibrate | thresholds[128] (from gold S1) | max diff 0.00e0 dB | < 0.001 dB | PASS |
| B | ⑤ MC128 | samples | max 5.82e-11, diff RMS -267.5 dBFS, differing 1 / 1920000 samples | max < 1e-5, RMS < -100 dBFS | PASS |
| B | ⑤ MC128 | peak (before scale) | rust 0.705715 / gold 0.705715 (diff 0.00e0) | < 0.00001  | PASS |
| B | ⑥ AG128 | samples | max 0.00e0, diff RMS −∞ dBFS, differing 0 / 1920000 samples | max < 1e-5, RMS < -100 dBFS | PASS |
| B | ⑦ LUFS | on gold S3 | rust -19.493402 / gold -19.493402 (diff 0.00e0) | < 0.01 LU | PASS |
| B | ⑦ LUFS | on gold S4 | rust -11.040933 / gold -11.040933 (diff 0.00e0) | < 0.01 LU | PASS |
| B | ⑧ master | samples | max 0.00e0, diff RMS −∞ dBFS, differing 0 / 1920000 samples | max < 1e-5, RMS < -100 dBFS | PASS |
| B | ⑧ master | gainDb | rust 8.493402 / gold 8.493402 (diff 0.00e0) | < 0.01 dB | PASS |
| B | ⑧ master | maxGR | rust 3.000000 / gold 3.000000 (diff 0.00e0) | < 0.01 dB | PASS |

**Total: 78/78 pass**
