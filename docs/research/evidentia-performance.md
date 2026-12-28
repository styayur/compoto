# Evidentia · 100,000 observations on Windows x64

Compare with [Continuity v0.3.0](https://github.com/styayur/compoto/releases/tag/v0.3.0) under the [pre-registered limits](../../RESEARCH_BACKLOG.md). On the same PC, use the [original Windows benchmark](../../scripts/benchmark-low-memory.py), unoptimized Rust test profile and the same synthetic 100,000-result file. Each fresh database receives two imports. Each difference contains exactly 100,000 Existing. The hard process cap is 512 MiB. The median wall time includes import, paging and comparison. Use nearest-rank p95 for 60 subsequent unfiltered 100-row reads over three trials. First reads are separate. Neither the UI nor external scanners are included.

| Revision | Individual seconds | Median seconds | Median peak working set, bytes | Repeated p95, ms | First six reads, ms | Raw data |
|---|---|---|---|---|---|---|
| v0.3.0 | [Previous values](continuity-performance.md) | 172.799 | 63,426,560 | 0.275 | See previous study | Baseline |
| [025f105](https://github.com/styayur/compoto/commit/025f105a39a41c610d057a7e65be4e71e6924c80) | 159.790, 156.827, 155.011 | 156.827 | 63,873,024 | 0.272 | 21, 20, 22, 20, 22, 20 | [within limits](evidentia-025f105a39.json) |

The final row's largest payload was 55,764 bytes. All attempts remain listed. The first read must query SQLite. A repeated request can reuse a single summary page after SQLite snapshot validation. Timing can vary with CPU and storage load, filters and concurrent writes. See the [cache and import boundaries](../architecture.md#query-and-ui-boundaries).

## 中文摘要

证据版本与 v0.3.0 使用相同的 10 万条合成数据、Windows 主机、Rust 未优化构建和 512 MiB 进程上限。每轮导入两次并对比，三轮均得到恰好 10 万条持续存在的发现。最终总耗时中位数为 156.827 秒，峰值工作集中位数为 60.91 MiB。重复分页 p95 为 0.272 毫秒，首次读取单列。重复读取可能复用经校验的单页摘要。用时受后台负载影响，不代表界面、任意查询或扫描器速度。
