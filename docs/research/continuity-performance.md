# Continuity · 100,000 observations on Windows x64

## Comparison with v0.2.1

[Identity v0.2.1](https://github.com/styayur/compoto/releases/tag/v0.2.1) became the previous Stable release during the Windows endurance study. Its opener dependency, license resources and provenance checks are included in the integration. The table below uses fresh builds of the patch and the merged code. Earlier observations against v0.2.0 are retained below. Do not pool those samples with this comparison.

| Revision | Individual seconds | Median seconds | Median peak working set, bytes | Repeated p95, ms | First six reads, ms | Raw data |
|---|---|---|---|---|---|---|
| [d8a2ee6](https://github.com/styayur/compoto/commit/d8a2ee694c43f29f46ed70fee8a45a93717219aa) | 213.665, 270.608, 207.444 | 213.665 | 63,115,264 | 1.468 | 20, 21, 20, 22, 22, 21 | [Baseline](identity-0.2.1-d8a2ee694c.json) |
| [affb247](https://github.com/styayur/compoto/commit/affb247610a05b5c286bdef636e94e027e7f7048) | 172.799, 170.319, 196.679 | 172.799 | 63,426,560 | 0.275 | 21, 21, 22, 20, 27, 21 | [Within limits](continuity-affb247610.json) |

The most recent measured build returned 100,000 existing observations after every double import. The largest page payload was 55,764 bytes. The same 512 MiB job limit and frozen protocol apply to both sides. Timings include background load and do not isolate the effect of individual changes.

### 本次正式对照

长测期间发布了 v0.2.1。上表使用该补丁及合并后的源码重新构建，维持原有样例、资源限制和统计口径。末行耗时中位数 172.799 秒，峰值工作集中位数 63,426,560 字节，重复分页 p95 为 0.275 毫秒。首读单列。下方 v0.2.0 对照保留为历史记录，未混入新样本。

## Earlier comparison with v0.2.0

Compare with [Identity v0.2.0](https://github.com/styayur/compoto/releases/tag/v0.2.0) under the [pre-registered limits](../../RESEARCH_BACKLOG.md). On the same PC, use the [original Windows benchmark](../../scripts/benchmark-low-memory.py), unoptimized Rust test profile and the same synthetic 100,000-result file. Each fresh database receives two imports. Each difference contains exactly 100,000 Existing. The hard process cap is 512 MiB. The median wall time includes import, paging and comparison. Use nearest-rank p95 for 60 subsequent unfiltered 100-row reads over three trials. First reads are separate. Neither the UI nor external scanners are included.

| Revision | Individual seconds | Median seconds | Median peak working set, bytes | Repeated p95, ms | First six reads, ms | Raw data |
|---|---|---|---|---|---|---|
| v0.2.0 | [Previous values](identity-performance.md) | 472.551 | 64,028,672 | 3.564 | See previous study | Baseline |
| [7c8500a](https://github.com/styayur/compoto/commit/7c8500a5368b1cb509aeacd6dfd01e096af27a2f) | 522.621, 689.915, 718.228 | 689.915 | 63,406,080 | 6.697 | 33, 45, 38, 72, 36, 60 | [exceeded](continuity-7c8500a536.json) |
| [879a0e4](https://github.com/styayur/compoto/commit/879a0e4f4ddc35cdbfb41c82884f4c8659fdd17f) | 477.179, 352.296, 281.661 | 352.296 | 63,262,720 | 0.796 | 81, 37, 41, 50, 20, 41 | [within limits](continuity-879a0e4f4d.json) |

The final row's largest payload was 55,764 bytes. All attempts remain listed. The first read must query SQLite. A repeated request can reuse a single summary page after SQLite snapshot validation. Timing can vary with CPU and storage load, filters and concurrent writes. See the [cache and import boundaries](../architecture.md#query-and-ui-boundaries).

The initial build exceeded the elapsed and repeated-page latency limits. The revision below it shares consecutive file reads inside bounded batches, avoids duplicate candidate copies, prefilters text using the same redaction patterns and reuses validated note-free summaries. The previous release reused counts only. Repeated-read measurements include the new cache path. First-read latency still varies and reached 81 ms. The matrix times for the graph are a separate experiment.

## 中文摘要

连续性版本与 v0.2.0 使用相同的 10 万条合成数据、Windows 主机、Rust 未优化构建和 512 MiB 进程上限。每轮导入两次并对比，三轮均得到恰好 10 万条持续存在的发现。最终总耗时中位数为 352.296 秒，峰值工作集中位数为 60.33 MiB。重复分页 p95 为 0.796 毫秒，首次读取单列。重复读取可能复用经校验的单页摘要。用时受后台负载影响，不代表界面、任意查询或扫描器速度。
