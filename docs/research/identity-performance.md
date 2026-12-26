# Compoto Identity · Windows measurements

[Previous protocol](../../RESEARCH_BACKLOG.md) · [Genesis baseline](genesis-performance.md) · [CIB accuracy](../../benchmarks/cib/RESULTS.md) · [Signed download](https://github.com/styayur/compoto/releases/tag/v0.2.0) · [Public installer verification](https://github.com/styayur/compoto/actions/runs/51984830943/job/160729397184)

Each run imports the same synthetic 100,000 observations twice, checks that the comparison has 100,000 existing findings and retrieves two 100-row pages followed by ten identical reads per scan. The page column uses nearest rank across those 60 subsequent reads. First-page times are separate. The test harness runs in an unoptimized Rust build under a 512 MiB Windows process limit. This is a shared Windows x64 host, so total times can vary substantially. The timings exclude WebView2. To reproduce, follow the [Genesis procedure](genesis-performance.md) with the selected revision and COMPOTO_QUERY_SAMPLES=1. Use fresh temporary directories.

| Revision | Three runs (s) | Median (s) | Median peak working set (bytes) | Repeated page p95 (ms) | First pages (ms) | Raw values |
|---|---|---:|---:|---:|---|---|
| [27b6d34](https://github.com/styayur/compoto/commit/27b6d34d3a1e6b7c11eebe44a7ec7701f822f2ce) | 499.543, 529.66, 552.721 | 529.660 | 64,458,752 | 41.754 | 37, 35, 31, 56, 43, 40 | [exceeded](identity-27b6d34d3a.json) |
| [95f6c0b](https://github.com/styayur/compoto/commit/95f6c0b219ca8aa8c7a0c1438873bae29b11cbc2) | 726.303, 330.758, 645.562 | 645.562 | 64,020,480 | 4.740 | 30, 25, 24, 46, 55, 33 | [exceeded](identity-95f6c0b219.json) |
| [4d5c99a](https://github.com/styayur/compoto/commit/4d5c99a80c0d60825712bbf326c9b46ba5d2995f) | 555.0, 472.551, 392.393 | 472.551 | 64,028,672 | 3.564 | 59, 32, 286, 21, 51, 26 | [within limits](identity-4d5c99a80c.json) |

The first build exceeded the Genesis repeated-page threshold of 38.016 ms. Total counts for repeated unfiltered scans now use the same read snapshot as the page and are reused only for the same project, scan and local and external change counters. Returned rows remain fresh. The next build exceeded the wall limit of 616.8444 seconds despite faster repeated pages. The streaming path now reuses the redacted artifact, serializes the typed candidate once for storage and groups the symbols with each unique match. Application, installer and test sources match [v0.2.0](https://github.com/styayur/compoto/commit/6ae76cc48d5cdc2c3c380b36646795a48e654031). One first read took 286 ms. The largest final payload was 55,764 bytes. Every run and earlier missed threshold is retained. The CIB accuracy experiment is independent of these timings.

## 中文说明

在同一台 Windows x64 主机上每次导入两份各 10 万条的合成报告，确认现有发现恰为 10 万条。测试使用 Rust 未优化构建，进程上限 512 MiB。表内保留了各轮导入和比较的总时长，其中一次首次查询耗时 286 毫秒。分页 p95 来自 60 次重复查询，首次查询另列。第一次因分页延迟超限，第二次因总时间超限。最终版本总耗时中位数 472.551 秒，峰值工作集中位数 61.06 MiB，重复分页 p95 为 3.564 毫秒。后台负载会影响计时。不能据此推断任意工作区或完整桌面应用的性能。
