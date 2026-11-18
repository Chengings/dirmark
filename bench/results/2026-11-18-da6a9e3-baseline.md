# dirmark benchmark — da6a9e3

- Date: 2026-11-18 19:52:57 GMT
- Machine: Darwin 27.2.0 arm64, Apple M4
- hyperfine 1.20.0, 200 runs, `-N`, warmup 10
- Memory: System-wide memory free percentage: 49%
- Release binary: 934736 bytes
- Not supported by this build: small/lookup, small/complete-names, large/lookup, large/complete-names

| Fixture | Command | Median (ms) | Mean ± σ (ms) | p95 (ms) | Min (ms) |
|---------|---------|------------:|--------------:|---------:|---------:|
| small | `version` | 1.4 | 1.41 ± 0.05 | 1.51 | 1.33 |
| small | `list` | 1.57 | 1.58 ± 0.14 | 1.82 | 1.38 |
| large | `version` | 1.4 | 1.42 ± 0.06 | 1.56 | 1.34 |
| large | `list` | 2.02 | 2.04 ± 0.07 | 2.22 | 1.94 |
