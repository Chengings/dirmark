# dirmark benchmark — da6a9e3-dirty

- Date: 2026-11-18 20:45:41 GMT
- Machine: Darwin 27.2.0 arm64, Apple M4
- hyperfine 1.20.0, 200 runs, `-N`, warmup 10
- Memory: System-wide memory free percentage: 45%
- Release binary: 951360 bytes
- Not supported by this build: none

| Fixture | Command | Median (ms) | Mean ± σ (ms) | p95 (ms) | Min (ms) |
|---------|---------|------------:|--------------:|---------:|---------:|
| small | `version` | 1.41 | 1.48 ± 0.22 | 2.06 | 1.33 |
| small | `list` | 1.55 | 1.69 ± 0.45 | 2.38 | 1.36 |
| small | `lookup` | 1.49 | 1.6 ± 0.27 | 2.2 | 1.41 |
| small | `complete-names` | 1.52 | 1.59 ± 0.27 | 2.04 | 1.42 |
| small | `fish-true` | 3.43 | 3.65 ± 0.77 | 5.21 | 3.08 |
| small | `fish-tab` | 5.66 | 5.87 ± 1.15 | 6.88 | 5.05 |
| large | `version` | 1.5 | 1.55 ± 0.15 | 1.88 | 1.38 |
| large | `list` | 1.82 | 1.84 ± 0.13 | 2.03 | 1.68 |
| large | `lookup` | 1.77 | 1.82 ± 0.15 | 2.18 | 1.65 |
| large | `complete-names` | 1.91 | 1.95 ± 0.17 | 2.35 | 1.79 |
| large | `fish-true` | 3.52 | 3.67 ± 0.69 | 4.57 | 2.97 |
| large | `fish-tab` | 6.82 | 7.02 ± 1.3 | 8.24 | 6.21 |
