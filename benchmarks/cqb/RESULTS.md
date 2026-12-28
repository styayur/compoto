# CQB 1 · bounded authorization guards

[Protocol](PROTOCOL.md) · [Frozen cases](https://github.com/styayur/compoto/commit/4b97bb3c5c2d7a71323fd52bb6cd3c473b696343) · [Rust evaluator and independent scoring](https://github.com/styayur/compoto/commit/15c2b696609518663b0c27257598d481c7fc0f9c) · [Pre-score digest](https://github.com/styayur/compoto/commit/047c7fa26b3b798ee27fcd5df1d8eb7315dc27cf) · [Raw decisions](results/results.jsonl) · [Scores by group](results/summary.json) · [Solver decisions](results/solver.jsonl)

## Decision

For this small language, use an exhaustive, short-circuit evaluator with independently checked truth tables. The grammar and resource limits are in the protocol. Variable names sort in ASCII order, the first variable occupies bit zero of the assignment index and bit zero of the first output byte represents assignment zero. Compare only complete tables. The first counterexample is exported when the tables differ. Never infer equivalence from an incomplete search. Z3 5.5.0.0 was a separate research comparator, with no solver needed in the product. This study tests a projection supplied by its author. It does not prove equivalence of arbitrary source files, validate extraction or establish trust in evidence producers.

| Check | Result |
|---|---:|
| Submitted | 426 |
| Modeled pairs | 405 |
| Completely checked assignments | 10,550 |
| Identical modeled trees | 3 |
| Equivalent pairs | 168 |
| Non-equivalent pairs | 237 |
| Replayed distinguishing witnesses | 237 / 237 |
| False equivalences | 0 |
| Separate forbidden-environment checks | 73 |
| Replayed forbidden grants | 61 / 61 |
| Solver agreement | 405 / 405 |
| Unknown | 21 |

Python eagerly built bit planes, independently of Rust control flow. All truth bits agreed. The structural comparator recognizes only 3 of the 168 equivalent pairs. The 21 unknowns include unsupported syntax, effects and integer semantics (12), missing evidence (1), step, depth, node or variable budget exhaustion (6) and zero-deadline timeouts (2). The zero deadline is a deterministic boundary test. It does not measure timeout rates on user inputs. The optional solver was only asked to compare the 405 modeled pairs. A separate evaluator replayed the solver witnesses. Single Windows run time for the Rust batch, including process launch and JSON output, was 508,324,700 ns. Solver timings include term construction and checking for each pair. Their boundaries differ, so the experiment makes no solver speed claim.

## Measured policy changes

| Case | Forbidden grants before → after | Other changes | All assignments |
|---|---:|---:|---:|
| Synthetic targeted repair | 3 → 0 | 0 | 8 |
| Synthetic cosmetic rewrite | 3 → 3 | 0 | 8 |
| Synthetic deny-all | 3 → 0 | 3 | 8 |
| Historical gate projection | 15 → 0 | 0 | 16 |
| Cosmetic control | 15 → 15 | 0 | 16 |
| Incomplete control | 15 → 1 | 0 | 16 |
| Gate refactoring | 0 → 0 | 0 | 16 |

The historical policy projects the documented change from [the prior workflow](https://github.com/styayur/compoto/blob/6f3009c60b5ebc0062f068680317e5076934c89f/.github/workflows/release.yml) to [the trusted-source gate](https://github.com/styayur/compoto/blob/10376a9dee60d9843fdd7a62173bebbae4340705/.github/workflows/release.yml). Only a manual dispatch decision is represented. Four independent Boolean predicates produce 16 mathematical assignments. Some combinations may be impossible in the service. These numbers are not counts of real runs or incidents. The synthetic deny-all example eliminates the targeted grants and changes three other outcomes. A changed guard, or even zero target grants, does not establish a successful real-world fix.

## Replay

Use a full Git checkout with the two historical objects. The original execution used Rust 1.100.1 Windows GNU and Python 3.15.2. Keep the optional solver in a separate environment. Its pinned wheel digest in z3-optional.txt applies to the original platform. Do not import arbitrary workspace code. The scorer checks all frozen hashes and requires a fresh output directory. In an independent replay the executable digest, timing and metadata will vary.

```powershell
$env:CARGO_PROFILE_DEV_OPT_LEVEL = '2'
$env:CARGO_PROFILE_DEV_DEBUG = '0'
python -B benchmarks/cqb/freeze.py work/cqb-input
cargo test --locked --manifest-path src-tauri/Cargo.toml --example cqb
cargo clippy --locked --manifest-path src-tauri/Cargo.toml --example cqb -- -D warnings
cargo build --locked --manifest-path src-tauri/Cargo.toml --example cqb
python -B benchmarks/cqb/run.py work/cqb-input/inputs.jsonl src-tauri/target/debug/examples/cqb.exe work/cqb-run
Copy-Item work/cqb-run/sealed.json work/cqb-seal.json
python -B benchmarks/cqb/score.py work/cqb-input work/cqb-run work/cqb-seal.json work/cqb-run/summary.json
python -B benchmarks/cqb/solver.py work/cqb-input work/cqb-run/solver.jsonl
```

## Check the application interface

Use this checkout with the optional analyzer enabled. The [transport check](transport.py) sends all 426 frozen requests through a real read-only CLI session using MCP over standard input. It creates a fresh synthetic project registry in a temporary directory. It rejects changed database bytes, unknown responses carrying a proof, unexpected authority or deviations from the sealed decisions. For every reduced counterexample, every completion must reproduce the original direction of the difference. Record the checkout revision together with the output metadata. The CLI and MCP limit each input to 16 KiB. All submitted cases fit this smaller limit.

```powershell
git rev-parse HEAD
cargo build --locked --manifest-path src-tauri/Cargo.toml --bin compoto-cli
python -B benchmarks/cqb/transport.py work/cqb-input/inputs.jsonl src-tauri/target/debug/compoto-cli.exe work/cqb-transport
```

## 中文摘要

426 组输入中，405 组可以在受限布尔模型内完整验证。全部 10,550 个赋值的真值与独立计算一致，237 个差异反例全部重放。其余 21 组保留未知。历史发布策略按四个前提投影，记录只描述模型中的授权变化。演示中的全部拒绝也会损害正常授权，不能仅凭目标授权的消失判断真实修复成功。上方应用复验命令通过 MCP 向实际 CLI 发送全部冻结输入，检查只读边界，并逐项验证缩减后反例的所有补全赋值。
