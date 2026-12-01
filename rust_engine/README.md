# Tetsu's Touch Rust 엔진 (1단계: 네이티브)

`테츠손길_MINI_최종본.html`의 Worker 오프라인 체인을 Rust로 옮긴 엔진.
기준 문서: `Tetsus_Touch_Rust_Engine_사양서_v0.1.md` (LALA)

```
원본 PCM → ① spectrum → ② buildGains → ③ EQ128 → ④ calibrate
        → ⑤ MC128 → ⑥ AG128 → ⑦ 통합 LUFS → ⑧ 소프트 니 (−11 LUFS 고정) → 처리본
```
- HRTF 단계는 없음 (테츠 결정)
- 외부 크레이트 0개. FFT·WAV·JSON 모두 직접 구현

## 사용
```rust
let out = tetsus_touch_engine::process(&channels, sr); // channels: Vec<Vec<f32>>, 1개 이상, 길이 같음
let final_pcm = out.master.channels;                    // 중간 결과도 out에 모두 들어 있음
```

## 검증
```
node golden.mjs 테츠손길_MINI_최종본.html out      # LALA 묶음의 정답 생성기
cargo test --release                               # 단위 테스트 7개
cargo run --release --bin verify -- out --md VERIFY.md
```
결과는 [VERIFY.md](VERIFY.md)에 있음 (78/78 합격).

## 원본과 맞추려고 지킨 것
- **Float32 저장 방식:** JS는 f64로 계산하고 Float32Array에 넣을 때 한 번만 반올림한다.
  그래서 `(y as f64 + term) as f32`로 썼다. 사양서 §4의 "f32 누산"을 문자 그대로 `f32 += f32`로 하면 결과가 달라진다.
- **덧셈 순서:** calibrate는 빈마다 채널을 먼저 더하고, MC 검출기는 빈 바깥·채널 안쪽 순서로 더한다. 둘이 다르므로 원본 순서를 그대로 따랐다.
- **식 순서:** 셸프 `beta = 2*sqrt(A)*sn/2*SQRT2`(왼쪽부터 계산) 같은 식을 원본 글자 순서대로 옮겼다.
- **창·트위들:** 원본과 같이 미리 계산한다. FFT 트위들은 점화식으로 만든다.
- **0 dBFS 초과:** ⑧은 리미터가 아니라서 C 음원처럼 0 dBFS를 넘는 샘플이 그대로 나간다. 처리 방법은 테츠가 결정할 사항이라 원본 그대로 두었다.

## 파일
| 파일 | 내용 |
|---|---|
| `src/fft.rs` | radix-2 FFT (사양서 §1.2) |
| `src/bands.rs` | 128밴드, dB 도우미, gainAt, JS Math.max/min/round |
| `src/spectrum.rs` | ① |
| `src/gains.rs` | ② ISO 226 + 곡선 |
| `src/eq.rs` | ③ |
| `src/calib.rs` | ④ |
| `src/mc.rs` | ⑤ |
| `src/ag.rs` | ⑥ |
| `src/lufs.rs` | ⑦ |
| `src/master.rs` | ⑧ |
| `src/bin/verify.rs` | 정답 대조 도구 |

## 다음 (2단계, 별도 프프)
- wasm32 빌드 → 단일 HTML 안에 base64로 넣어 Worker에서 실행
- 진행률 콜백
- WASM에서 쓰는 수학 함수가 달라도 정답과 맞는지 다시 대조

## 라이선스
MIT, Copyright (c) 2026 Tetsu audio contributors — [LICENSE](LICENSE)
