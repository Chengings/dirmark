# dirmark benchmark — da6a9e3-dirty

- Date: 2026-11-18 19:56:12 GMT
- Machine: Darwin 27.2.0 arm64, Apple M4
- hyperfine 1.20.0, 200 runs, `-N`, warmup 10
- Memory: System-wide memory free percentage: 46%
- Release binary: 934736 bytes
- Not supported by this build: small/lookup, small/complete-names, large/lookup, large/complete-names

| Fixture | Command | Median (ms) | Mean ± σ (ms) | p95 (ms) | Min (ms) |
|---------|---------|------------:|--------------:|---------:|---------:|
| small | `version` | 1.38 | 1.42 ± 0.14 | 1.64 | 1.3 |
| small | `list` | 1.43 | 1.44 ± 0.05 | 1.53 | 1.37 |
| large | `version` | 1.39 | 1.39 ± 0.04 | 1.47 | 1.3 |
| large | `list` | 2 | 2.01 ± 0.03 | 2.07 | 1.95 |
