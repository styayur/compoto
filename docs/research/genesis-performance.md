# Genesis · Windows import and page measurements

[Samples and counts](genesis-measurements.json) · [Frozen limits](../../RESEARCH_BACKLOG.md) · [DSW baseline](../../BASELINE.md)

| Source | Wall time in seconds, all three runs | Median peak working set in bytes | First page p95 in ms | Samples |
|---|---|---:|---:|---:|
| DSW v1.0.1 | 947.452, 541.436, 590.974 | 66,981,888 | 546.883 | 20 |
| Compoto Genesis | 514.037, 315.929, 583.753 | 63,705,088 | 31.680 | 60 |

Median wall time was 590.974 seconds for DSW and 514.037 seconds for Genesis. Every run imported two copies of a synthetic report and compared them, yielding 100,000 existing records. A 100-row page used at most 55,764 serialized bytes. The numeric limits held. Timing varied with background builds. An earlier development snapshot had a 492.295-second median, including one 1,229.849-second run. The results do not isolate the impact of individual changes.

## Reproduce

Use a Windows x64 full clone and a new output directory for each run. The machine ran Windows build 26300 on a Ryzen 7 H 255 with Rust 1.100.1 Windows GNU, MinGW GCC 16.2.0, Python 3.15.2 and Node 22.24.0. Each Rust debug test process was assigned to a 512 MiB Windows Job before execution. WebView2 and background applications were outside that limit.

The benchmark used [7beef2c](https://github.com/styayur/compoto/commit/7beef2ca892752401d3786b697dff4efdcd9aecc). The only subsequent pre-merge change concerned Windows installer verification. The main squash has the same source tree as the checked PR head. Generate the report and build the Rust test executable, then supply the printed test path to the harness.

```powershell
node scripts/generate-large-sarif.mjs 100000 work/100k.sarif
cargo test --manifest-path src-tauri/Cargo.toml --locked --lib --no-run --message-format=json
$env:COMPOTO_QUERY_SAMPLES = '1'
python scripts/benchmark-low-memory.py TEST_EXE work/100k.sarif work/trial-1 512
```

Verify the report SHA-256 against `957e705ede451b3411ea35473a4df3d4ec6c6dbfcab9120148fe1f9df2041175`. Repeat with new trial directories. Every Genesis timing includes ten repeated page reads after each import with identical results asserted. For DSW, run three uninstrumented imports on tag v1.0.1 and obtain an additional 20-sample query run using the [pinned sampling script](https://github.com/styayur/compoto/blob/8e0b2fe8ed37759751d19aa31ac4e59d513614d7/research/query-sampling.py). Select the nearest-rank 95th percentile across each set. Inputs are synthetic. No customer data, scanner rules or workspace contents are needed.

## 中文说明

本基准测量 Windows x64 上的 Rust 调试构建。每轮导入两份相同的 10 万条合成报告并比较。Genesis 总耗时中位数 514.037 秒，旧版 590.974 秒。Genesis 统计 60 次首页查询，旧版使用单独插桩的 20 次查询。三轮均在每进程 512 MiB 硬上限下完成。后台负载影响计时，结果不代表其他机器、整个桌面程序或真实扫描耗时。
