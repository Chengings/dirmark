# dirmark benchmark — da6a9e3-dirty

- Date: 2026-11-18 19:57:43 GMT
- Machine: Darwin 27.2.0 arm64, Apple M4
- hyperfine 1.20.0, 200 runs, `-N`, warmup 10
- Memory: System-wide memory free percentage: 47%
- Release binary: 934768 bytes
- Not supported by this build: small/complete-names, large/complete-names

| Fixture | Command | Median (ms) | Mean ± σ (ms) | p95 (ms) | Min (ms) |
|---------|---------|------------:|--------------:|---------:|---------:|
| small | `version` | 1.4 | 1.42 ± 0.06 | 1.54 | 1.34 |
| small | `list` | 1.43 | 1.44 ± 0.04 | 1.51 | 1.34 |
| small | `lookup` | 1.43 | 1.44 ± 0.03 | 1.5 | 1.36 |
| large | `version` | 1.39 | 1.39 ± 0.04 | 1.49 | 1.32 |
| large | `list` | 2 | 2.01 ± 0.04 | 2.08 | 1.94 |
| large | `lookup` | 1.66 | 1.67 ± 0.03 | 1.74 | 1.59 |
