# R4 offscreen rendering feasibility

Measured on December 8, 2026 on Windows x64 with an AMD Ryzen 5 3600 and NVIDIA GeForce RTX 3060 (driver 32.0.16.1088). The renderer is CPU-only GDI+ on a reusable System.Drawing bitmap. The benchmark generates the scene afresh, including a frame number and presentation timestamp. Transfer includes locking the packed BGRA surface, copying it to a reusable BGRA buffer, and swizzling into RGBA. Runs were paced at 30 fps without a desktop capture or a receiver.

| Canvas | Raster p50 / p95 | Transfer p50 / p95 | Combined p50 / p95 | Wake delay p50 / p95 | Late / dropped | Sampled peak working set | Process CPU |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1280 × 720 | 6.12 / 7.72 ms | 3.31 / 3.66 ms | 9.43 / 11.30 ms | 6.34 / 13.51 ms | 0 / 0 | 101.8 MiB | 31.3% of one logical core |
| 1920 × 1080 | 8.70 / 10.08 ms | 7.46 / 7.81 ms | 16.20 / 17.85 ms | 6.31 / 13.47 ms | 3 / 0 | 122.5 MiB | 49.7% of one logical core |

Each size scheduled 1,800 frames over 60 seconds. At 1080p the longest miss streak was one frame. The 1080p p95 for generation plus transfer left 15.48 ms within the 33.33 ms frame interval, before wake delay and sender work. The buffers stayed at three full frames per size, using 10.55 MiB at 720p and 23.73 MiB at 1080p. The reported working set includes Windows PowerShell, its compiler, GDI+, image decoding and the test process. Row strides were 5,120 and 7,680 bytes.

The fixture passed checks for straight RGBA/BGRA channels, alpha zero and 255, overlapping source-over patches, partial edge coverage, and compositing over dark and light backgrounds. The test checked the lyric lines, Scripture wrap and reference against their expected order and bounds. It saves transparent and composited PNGs at both resolutions.

R6–R7 can prototype a CPU-rendered composition and retain a GPU staging and readback comparison if realistic concurrent workloads consume the measured headroom. The isolated CPU candidate met the 30 fps gate, so a GPU comparison was unnecessary for this experiment. The synthetic scene did not sample the Media Foundation child window or measure native decoding, simultaneous output contention or network send time.

The vendor's Standard SDK guide describes link and trademark attribution, DLL distribution terms and runtime discovery. Its sending guide documents the buffer lifetime when using asynchronous submission. The Windows package-specific EULA, runtime and ABI still need verification against the exact version selected for R8. The vendor download page places the SDK behind a download form. No SDK was installed and receiver acceptance is open. [Standard SDK licensing](https://docs.ndi.video/all/developing-with-ndi/sdk/licensing) · [SDK distribution](https://docs.ndi.video/all/developing-with-ndi/sdk/software-distribution) · [NDI sending](https://docs.ndi.video/all/developing-with-ndi/sdk/ndi-send) · [SDK download](https://ndi.video/for-developers/ndi-sdk/download/)

## Reproduce

Run this from the project folder with Windows PowerShell. The fixture images are written to target/offscreen.

```powershell
powershell.exe -NoProfile -File experiments/Measure-Offscreen.ps1
```
