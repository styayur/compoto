# CIB 1 · independent evaluation

[Study plan](PROTOCOL.md) · [Input freeze](https://github.com/styayur/compoto/commit/d2d5bb4472ad2798d22112b566f4140d6c4305dc) · [Predictors](https://github.com/styayur/compoto/commit/00ac650e84ea0fd453c46bc66788e977abf1d5fa) · [Sealed predictions](https://github.com/styayur/compoto/commit/4e97f64324d0aa9d240a4796ef910d15374837fe)

**Hypothesis.** A normalized source line plus an independent location, symbol or native anchor can recover moves and simple refactors. Requiring compatible origins and refusing ambiguous matches should reduce the risk of linking unrelated findings. This is a comparison of proposed links. None of the predictors can verify an identity across separate database observations.

| Method | Correct / proposed | Correct / 171 justified links | Wrong / proposed | Refused / 388 |
| --- | --- | --- | --- | --- |
| Native or exact | 51 / 171 | 29.82% | 120 / 171 | 217 / 388 |
| Full existing matcher | 131 / 251 | 76.61% | 120 / 251 | 137 / 388 |
| Source and anchor | 151 / 151 | 88.30% | 0 / 151 | 237 / 388 |

All three methods found the same 11 justified links in the 28 observations derived from the nine public revisions, with no false links. All net improvement came from the synthetic stratum. Of 160 justified synthetic links, the proposed approach recovered 140. All 20 failures occurred when both the file and symbol changed without a stable native identifier. The evaluator returned 151 candidates, 40 ambiguous results, 114 conflicts and 83 unknowns. No result was verified or carried disposition authority. The rate of error *among verified links* is undefined with zero such links. These results meet the pooled proposal criterion. They provide no estimate of accuracy on unrelated real repositories or evidence of automatic merges in the old product.

The current implementation uses a domain-separated digest of an exact trimmed line or a complete two-identifier Boolean guard with optional outer parentheses. It does not reorder operands or assume language semantics. It can still propose a wrong link for repeated code in different scopes or incorrectly supplied origins. Empty, oversized and missing evidence can cause abstention. Data availability and repeated expression structures matter. Broader real code lineages and larger competing candidate sets are still needed. [A–G development study](https://github.com/styayur/compoto/tree/8e0b2fe8ed37759751d19aa31ac4e59d513614d7/research) informed the choice of restricted normalization without a production parser, graph library or solver.

## Performance and replay

[All 388 outcomes](results/predictions-1.jsonl) · [Timings, platform, digests and counts](results/predictions.json) · [Strata and percentiles](results/results.json)

Windows 11 x64 build 26300, Windows GNU Rust 1.100.1 debug test profile. With both baselines, construction, I/O and JSON output included, 388 / 3,880 / 38,800 comparisons took 0.121 / 0.669 / 12.540 s with peak working sets of 8,265,728 / 8,421,376 / 8,482,816 bytes. Every expanded run repeated the same decisions. For 38,800 comparisons the proposal step p95 was 12.1 µs, preparation 75.6 µs, legacy matching 77.2 µs, legacy preparation 354.8 µs and exact lookup 2.1 µs. These are separate percentiles and must not be added. Timing was sensitive to concurrent activity. Repetition measures throughput only. No claim about large candidate sets follows.

Use Python 3.15.2 and a full clone. Check out the predictor commit to reproduce the original test binary source. Use empty output directories. Keep the prediction manifest immutable before scoring. A rerun will produce new binary and timing hashes. Compare the predictions by ID with timeNs omitted.

```powershell
python benchmarks/cib/freeze.py work/cib-input
python benchmarks/cib/measure.py work/cib-input/inputs.jsonl work/cib-run
Copy-Item work/cib-run/predictions.json work/cib-replay-record.json
Get-FileHash -Algorithm SHA256 work/cib-replay-record.json
python benchmarks/cib/score.py work/cib-input work/cib-run work/cib-replay-record.json
```

## Integration replay

The [integration build](https://github.com/styayur/compoto/commit/334993c88fa4f3160b35cc3ad2d3a2da40b7b6d9) moves the frozen algorithm into the library unchanged. [Replay records](results/integrated.json) correspond to a second, independently generated copy of the frozen inputs. Every ID, exact baseline, full legacy decision, proposal state, reason and disposition flag was identical across all three workloads after excluding timing fields. This is a reproduction on a previously scored split. A fresh holdout is required for any prediction tuning. Permission and migration behavior have separate integration tests.

## 中文摘要

在冻结的 388 次比较中，新算法给出 151 条候选，其中 151 条符合真值。召回率由现有完整匹配器的 76.61% 提高到 88.30%。提升全部来自合成样例。历史依赖清单的 28 次比较中，三种算法均命中相同的 11 条关联。文件与符号同时改名且缺少稳定标识时，20 条有效关联均被拒绝。评测没有产生跨记录的已验证合并，也没有授予风险状态写入权限。结果不可直接推广到其他真实代码库。
