# CCB · maintained counts on Windows x64

[Protocol](PROTOCOL.md) · [Source revision](https://github.com/styayur/compoto/commit/7eb10fc80ccd9b11a5cfd7e76cd7c751938902b1) · [Raw CSV](results/raw.csv) · [p50, p95 and p99](results/summary.json) · [Dependencies](dependency-metadata.json) · [RustSec results](audit.json)

Each of 1,200 changed snapshots and three initial loads matched the full recount in Rust. A separate Python scorer generated the same five counts for every snapshot. One Timely worker ran the Differential aggregation. The SQLite comparator updated materialized bucket counts in memory using indexed prepared statements, with one transaction and a read per revision. All operators consumed a common delta stream. The cost of determining which records changed is outside this experiment.

## Measured p95, microseconds per revision

| Size | Changed | Recount | Direct | SQLite | Differential |
|---:|---:|---:|---:|---:|---:|
| 1,000 | 1 | 1.3 | 0.1 | 15.9 | 46.4 |
| 1,000 | 1% | 1.3 | 0.1 | 15.6 | 30.4 |
| 1,000 | 25% | 2.2 | 0.5 | 188.4 | 79.0 |
| 1,000 | 100% | 4.1 | 1.8 | 925.8 | 626.9 |
| 10,000 | 1 | 13.4 | 0.2 | 31.6 | 80.1 |
| 10,000 | 1% | 14.6 | 0.4 | 223.1 | 126.9 |
| 10,000 | 25% | 27.3 | 4.8 | 2,566.6 | 563.7 |
| 10,000 | 100% | 96.6 | 23.7 | 11,675 | 3,696.8 |
| 100,000 | 1 | 316.4 | 0.4 | 83 | 408 |
| 100,000 | 1% | 256.8 | 2.4 | 2,013.6 | 511.5 |
| 100,000 | 25% | 549.3 | 69.4 | 29,333.7 | 11,459.1 |
| 100,000 | 100% | 2,169.8 | 358.4 | 153,992.2 | 33,114.9 |

Choose direct signed updates inside the already-tested graph. Their p95 was lowest in every edit cell. Some readings are near clock resolution. Timely/Differential did beat transactional SQLite for several wider cells. This simple aggregation study cannot rank these libraries on recursive joins or quantify the cost of a persistent database. Keep SQLite for durability and indexed queries. Time to discover an edit, compute a dependency result or validate an entire snapshot is measured separately in the graph study.

Windows 11 x64 build 26300, Rust 1.100.1 Windows GNU and Python 3.15.2. The combined executable was 6,751,944 bytes and the observed peak working set was 23,339,008 bytes. Each figure covers all operators. Total wall time including startup was 16.243 seconds on this shared machine. Raw times vary. No production performance or installed size follows from these figures.

The research-only lockfile has 37 dependencies for this target. The license inventory uses Cargo metadata. Package declarations alone do not grant redistribution rights for separate content. No binaries or third-party sources are redistributed here. Cargo audit 0.22.2 at database bc59f0e1 reported zero known vulnerabilities and flagged two unmaintained packages, [bincode 1.3.3](https://rustsec.org/advisories/RUSTSEC-2025-0141.html) and [paste 1.0.15](https://rustsec.org/advisories/RUSTSEC-2024-0436.html). Treat the operator study as disposable. Do not add its dependency graph to the product.

## Run in this folder with a new destination

```powershell
$env:CARGO_PROFILE_DEV_OPT_LEVEL = '2'
$env:CARGO_PROFILE_DEV_DEBUG = '0'
cargo fmt --check
cargo clippy --locked -- -D warnings
cargo build --locked
cargo audit --file Cargo.lock
python -B run.py target/debug/ccb-counts.exe target/new-samples
```

## 中文摘要

3 次加载和 1,200 次增量变更均与独立重算一致。直接增减计数的 p95 在全部 12 组中最低。保留简单计数器和 SQLite 持久化，暂不引入额外运行时。测试范围限于已知变更后的五个计数，不包括依赖发现和扫描。
