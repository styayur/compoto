# CCB 1 · Windows graph matrix

[Protocol](PROTOCOL.md) · [Pinned implementation](https://github.com/styayur/compoto/commit/5636831ac345a2f7fbe6c0916955f4aaf32a0392) · [Environment and executable digest](results/configuration.json) · [Summary](results/matrix-summary.json) · [1k](results/matrix-1000.jsonl) · [10k](results/matrix-10000.jsonl) · [100k](results/matrix-100000.jsonl)

Each cell below gives p95 in milliseconds for a local graph operation and for the independent full calculation. Each has 100 revisions. Both paths compute a recorded severity summary with dependency digests. The graph also maintains the reverse index. The oracle computes a fresh vector. Reopen validation, generation, disk writes and comparison are outside the measured intervals.

| Objects | Cold | One object | 1% | 25% | All | Rule |
|---|---|---|---|---|---|---|
| 1,000 | 1.6782 / 0.6368 | 0.0075 / 0.8940 | 0.0332 / 0.6438 | 0.6018 / 0.3937 | 0.6457 / 0.3378 | 0.6937 / 0.4193 |
| 10,000 | 11.6008 / 8.0010 | 0.0103 / 5.2145 | 0.4467 / 6.1796 | 9.0981 / 7.9275 | 23.6525 / 12.9741 | 13.5224 / 7.4792 |
| 100,000 | 135.6875 / 53.3641 | 0.0182 / 57.0703 | 6.9936 / 68.1966 | 103.4645 / 65.4661 | 169.7075 / 67.2814 | 101.7396 / 66.9230 |

All 1,800 result vectors and bucket counts agreed. The matrix includes 18 recorded reopen and corruption checks. Peak working set across sizes reached 104,292,352 bytes including oracle and validation. Summary files on disk occupy 33,024 / 330,024 / 3,300,024 bytes, excluding logs and source material. Reuse is the fraction of unchanged results skipped after dependency propagation. Nearest-rank p50/95/99, per-cell peak and reuse appear in the summary.

Small edits benefited from reverse traversal. Cold construction, 25% edits, 100% edits and rule changes were slower at p95 than calculating the full result vector at every size. A high-fanout parent can invalidate almost everything. Only a synthetic ordered forest was tested. No scanner speedup follows. The stored summary is fully recomputed against authoritative inputs on reopen, so the snapshot provides integrity checking without a warm-start speedup. This matrix alone cannot establish endurance or release readiness.

## Windows x64 endurance

[Configuration and exit](results/soak-configuration.json) · [Complete series](results/soak-10000.jsonl) · [Summary](results/soak-summary.json) · [Interrupted attempt](results/interrupted-10000.jsonl)

An initial process ended after 4,165 comparisons and 20,849,280 active milliseconds. Its measurements are retained separately and contribute nothing to the accepted run. The second process used the same executable and 10,000 synthetic nodes. From 2026-12-27T02:39:15.4211026Z to 2026-12-28T04:15:29.4718218Z it recorded 86,401,322 active milliseconds, 17,264 consecutive exact comparisons, 35 rule updates and 144 snapshot checks. The process returned zero. Windows unbiased interrupt time excludes suspends. Each snapshot was 330,024 bytes. Each latency cell lists nearest-rank p50 / p95 / p99 in milliseconds. Peak working set includes the reference calculation.

| Change | Samples | Graph, ms | Full, ms | Reuse | Peak bytes |
|---|---:|---|---|---:|---:|
| One object | 15,826 | 0.0073 / 0.0174 / 0.0393 | 2.8765 / 4.7889 / 16.4979 | 99.968% | 15,208,448 |
| 1% | 1,295 | 0.2659 / 0.6419 / 1.3622 | 2.8754 / 4.9832 / 21.5576 | 96.626% | 15,208,448 |
| 25% | 108 | 3.6879 / 9.4332 / 16.8731 | 2.8190 / 5.2120 / 6.3943 | 34.120% | 15,208,448 |
| Rule | 35 | 3.9485 / 6.1605 / 7.6564 | 2.8750 / 6.0355 / 10.2917 | 0.000% | 15,208,448 |

The measured graph matches the implementation in the application. The soak exercises the graph, full comparison and snapshot recovery in a separate executable. The desktop, SQLite imports and external scanner processes were outside this particular measurement. See [Windows import and query costs](../../docs/research/continuity-performance.md) for a separate comparison.

## Reproduce on Windows x64

Check out the pinned implementation. Use Rust 1.100.1 Windows GNU, Python 3.15.2 and empty destinations. The optimized development profile retains debug assertions. The separate quick run has two iterations per cell.

```powershell
$env:CARGO_PROFILE_DEV_OPT_LEVEL = '2'
$env:CARGO_PROFILE_DEV_DEBUG = '0'
cargo test --locked --manifest-path src-tauri/Cargo.toml --example ccb
cargo build --locked --manifest-path src-tauri/Cargo.toml --example ccb
$exe = 'src-tauri/target/debug/examples/ccb.exe'
& $exe matrix work/ccb-matrix
python benchmarks/ccb/summarize.py work/ccb-matrix matrix
& $exe soak work/ccb-soak
python benchmarks/ccb/summarize.py work/ccb-soak soak
```

## 中文摘要

在 1 千、1 万、10 万个对象上，6 组各 100 次，共 1,800 次比较，结果向量与统计全部一致。单对象与 1% 变更的增量计算较快。冷启动、25% 和全量变更及规则更新均由全量计算占优。该实验只评测合成的有序依赖关系，不代表外部扫描器的增量能力。首次长测在 4,165 次后中断，数据单独保留，未计入验收。第二次由同一进程连续完成 17,264 次逐项比较和 144 次快照核验，有效时间 86,401,322 毫秒。单对象更新 p95 为 0.0174 毫秒，全量重算为 4.7889 毫秒。该长测仅覆盖图计算及快照恢复。
