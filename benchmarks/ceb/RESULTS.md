# CEB 1 · withdrawal and provenance results

[Study plan](PROTOCOL.md) · [Input freeze](https://github.com/styayur/compoto/commit/f56b4e2d229142e80a612d5ba4e8de3d2f5a43bd) · [Rust graph and Python scorer](https://github.com/styayur/compoto/commit/c19e03fa568cf1036b3508870ad9a2b2d4f0ab6d) · [Output seal](https://github.com/styayur/compoto/commit/4ee3fcf1a6c6e8e6708f2cfdad0bbf718d21998f)

The 360 synthetic sequences include 1,404 decisions before and after individual withdrawals. The independent Python fixed point and deletion-aware Rust evaluator agreed on every state, fact count, support, refutation pair and transitive provenance set. There were 1,284 unknown results, 84 observations, 16 contradictions and 20 verified local negatives. All 120 non-unknown results traced to eligible records. Zero expected unknowns were lost. Zero incorrect local negatives occurred. The graph never closes a finding. No operational false-closure rate can be inferred.

Of 12,080 required submitted metadata fields, 12,044 were present (99.70%). Deliberate missing fields remain in the denominator. This measures supplied metadata completeness. A complete record can still be irrelevant, unauthenticated, stale or withdrawn. Producer names cannot establish genuine independence by themselves.

The optimized development executable reported 13,184 µs for processing the input and writing results in one Windows run. End-to-end elapsed time including process launch was 564,682,000 ns. These are single observations. No speed claim follows. Separate tests reject cycles, conflicting IDs and resource exhaustion, and preserve unrelated support after a deletion. The model uses bounded AND prerequisites and alternative evidence sources. It does not execute external verification, authenticate claims or model arbitrary program behavior.

[Raw decisions](results/predictions.jsonl) · [Counts](results/results.json) · [Compiler and executable](results/sealed.json) · [Program output](results/run.log)

## Reproduce

Use Rust 1.100.1 Windows GNU, Python 3.15.2 and fresh output directories. The evaluator reads only the input stream. Timings and executable hashes depend on the host. The frozen predictions themselves are deterministic.

```powershell
$env:CARGO_PROFILE_DEV_OPT_LEVEL = '2'
$env:CARGO_PROFILE_DEV_DEBUG = '0'
python benchmarks/ceb/freeze.py work/ceb-data
cargo test --manifest-path src-tauri/Cargo.toml --locked --example ceb
cargo build --manifest-path src-tauri/Cargo.toml --locked --example ceb
python benchmarks/ceb/run.py work/ceb-data/inputs.jsonl src-tauri/target/debug/examples/ceb.exe work/ceb-run
Copy-Item work/ceb-run/sealed.json work/ceb-replay.json
python benchmarks/ceb/score.py work/ceb-data work/ceb-run work/ceb-replay.json
```

## 中文摘要

在 360 组合成场景中，初始状态和逐条撤销一共产生 1,404 个判断，全部与独立全量重算一致。1,284 个预期未知全部保留，120 个非未知结论全部可追溯。完整性统计为 12,044 / 12,080。20 条局部阴性仅适用于对应版本和验证范围。系统不会据此自动关闭发现。
