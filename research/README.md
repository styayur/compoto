# Compoto development experiments

These pilots are outside the Genesis delivery branch. None is a release, a production gate or an independently labelled benchmark. The [frozen protocol](../RESEARCH_BACKLOG.md), [research references](../ALGORITHM_RESEARCH.md), [component audit](../COMPONENT_AUDIT.md) and [license boundaries](../LICENSE_AUDIT.md) apply. All examples here are original synthetic inputs under the repository license. No source from a customer project, scanner ruleset, solver binary or external label set is included.

## Reproduction on Windows x64

Research code and fixtures at `46b5268d299094a817e9833e7040a32a122309a0` on Genesis `169e7c257bd660874b837cb02440c78f31bcf7b6`. The optional solver comparison was added at `5ad37eb5fa41e0bce2058145efe366e9ecc1aef2`. Run from the repository root with Python 3.15.2 and Rust 1.100.1 x86_64-pc-windows-gnu, GCC 16.2.0. The measured host ran Windows build 26300 on a Ryzen 7 H 255, 16 logical processors. The measurements from 2026-12-26 include concurrent builds. Timing data may vary. Preserve original results in [raw](raw) and replay to a new directory.

```powershell
$env:RUSTUP_TOOLCHAIN = 'stable-x86_64-pc-windows-gnu'
$env:CARGO_TARGET_DIR = Join-Path $PWD 'work/pilot-target'
New-Item -ItemType Directory -Path work/replay
cargo test --manifest-path src-tauri/Cargo.toml --locked --lib identity_development_cases -- --nocapture | Select-String '^CIB ' | ForEach-Object { $_.Line.Substring(4) } | Set-Content -Encoding utf8 work/replay/cib.jsonl
python research/continuity.py work/replay/ccb.jsonl > work/replay/ccb-summary.txt
python research/evidence.py work/replay/ceb.jsonl
cargo test --manifest-path src-tauri/Cargo.toml --locked --example equivalence
cargo build --manifest-path src-tauri/Cargo.toml --locked --example equivalence
python research/cqb.py "$env:CARGO_TARGET_DIR/debug/examples/equivalence.exe" work/replay/cqb.jsonl
```

Optional solver cross-check on Windows x64 with the audited wheel hash. [PyPI](https://pypi.org/project/z3-solver/5.5.0.0/) and the [upstream release](https://github.com/Z3Prover/z3/releases/tag/z3-5.5.0) identify the solver. Wheel version 5.5.0.0 reports build a73b5d76aeb833b3e5a7cc4be0d5d4a300994b6c. It includes separate Microsoft runtime DLLs. The [file hashes](raw/z3-windows-x64.json) document the experiment only. No redistribution approval is inferred from the solver's MIT license.

```powershell
uv venv work/solver --python 3.15
uv pip install --python work/solver/Scripts/python.exe --require-hashes --only-binary :all: -r research/z3-optional.txt
work/solver/Scripts/python.exe -B research/compare_z3.py work/replay/cqb.jsonl work/replay/z3.jsonl
```

Separately, [query-sampling.py](query-sampling.py) inserts identical timing code into two clean Git archives of DSW and early Genesis, checks all 20 page results and reports nearest-rank p95. It is independent of the four pilots. Obtain both pinned revisions in the local Git history first.

```powershell
node scripts/generate-large-sarif.mjs 100000 work/replay/100k.sarif
python research/query-sampling.py work/replay/100k.sarif work/replay/pages
```

## CIB

Hypothesis. Comparing operands and operators before recommending a link may reject code changes masked by message normalization. Run the original matcher directly and count its emitted pairs as proposals. Compare exact with symbol agreement and a narrow three-token Boolean guard that additionally needs common path or symbol. The [14 pairs](cib.json) have six positive labels. [All predictions](raw/cib.jsonl) include skips, collisions and timing.

| Method | True / false proposals | Precision | Recall | Rejected / total |
|---|---|---|---|---|
| Exact | 3 / 4 | 3/7 | 3/6 | 7/14 |
| Existing matcher | 4 / 4 | 4/8 | 4/6 | 6/14 |
| Token proposal | 5 / 1 | 5/6 | 5/6 | 8/14 |

Median time was 6,550 ns for token proposals and 29,600 ns for both baselines together, excluding construction. Reusing a local guard in an unrelated scope fooled the proposal. A simultaneous symbol and path change was missed. No identity, risk or note writes occur. False proposals are observable, a production false-merge rate is unmeasured. Keep this experiment isolated. Real changes with reviewed licenses, independent labels, broader A–G comparisons, process memory and scale tests are outstanding.

### Other CIB candidates

[Optional comparison](identity_variants.py) at `e3e866f51c737f25f696ec4e2c75a20104056c18` uses the same fixed 14 pairs. The pinned [Python binding](https://pypi.org/project/tree-sitter/0.27.0/) and [JavaScript grammar](https://pypi.org/project/tree-sitter-javascript/0.25.0/) wheels both contain MIT license files. Only synthetic two-identifier JavaScript expressions are parsed. Do not feed external files to this development harness. The packages remain outside the application.

```powershell
uv venv work/trees --python 3.15
uv pip install --python work/trees/Scripts/python.exe --require-hashes --only-binary :all: -r research/tree-optional.txt
work/trees/Scripts/python.exe -B research/identity_variants.py work/replay/variants.json
```

[Raw results](raw/variants.json) compare ordered Merkle trees (C), unique leaf anchors with a bottom-up parent map inspired by GumTree (D), 32 MinHash permutations with eight bands of four (E), two rounds of directed neighbourhood refinement (F), and optional unmatched vertices in maximum-weight assignment (G). D covers a tiny grammar. E retrieves candidates. F uses syntax neighbours only. G uses subset dynamic programming with a ten-vertex cap on each side and intersects all optimal solutions. Separate checks cover greedy failure, ties, partial forced assignments and over-budget inputs.

Each of C–F returned six true and one false proposal, rejecting seven. G returned five true and one false, rejecting eight. All variants missed the unrelated scope. Python allocations peaked at 47,237 bytes, excluding native parser allocations. These tiny inputs provide no justification for adding parser dependencies, indexing or global optimization to production.

## CCB

Hypothesis. SQLite updates of content-addressed records might beat rebuilding all hashes after small edits. Compare to an independent full vector after every transaction. Verify revisions and cache corruption against source, including rule changes. [Raw updates](raw/ccb.jsonl) and [nearest-rank quantiles](raw/ccb-summary.txt) cover one item, 1%, 25%, all items and rule invalidation.

| Objects | Trials per cell | One-item p50 / p95 / p99 ms | Compute-only rebuild p95 ms | Max disk bytes |
|---|---|---|---|---|
| 1,000 | 100 | 4.129 / 15.057 / 28.370 | 4.877 | 9,186,192 |
| 10,000 | 12 | 7.577 / 34.991 / 34.991 | 148.045 | 6,221,816 |
| 100,000 | 2 | 1.484 / 5.031 / 5.031 | 574.629 | 15,060,328 |

All 570 comparisons agreed. Corrupt objects invalidated 8, 73 and 730 references. Python allocation peak was 38,668,115 bytes. This excludes native SQLite allocations. Reuse counts refer to untouched rows. The full baseline omits disk writes and wins at 1,000 items. The two larger cells are undersampled. Do not infer a speedup, a process memory bound or scanner incrementality. Commit-level propagation, graph alternatives and a 24-hour soak remain open.

## CEB

Hypothesis. Separate support from refutation, require a negative test and independent coverage of the correct revision, and recompute after withdrawal. Compare with [15 explicit expected states](evidence.py) in both input orders. [Results](raw/ceb.jsonl) include 10 unknown, two observed, one conflict and two verified local negatives. Zero disagreements. Five of five determinate results cite support or refutation. Neither local negative implies application safety. Scanner silence, stale evidence and insufficient coverage remain unknown. This is a flat recomputation oracle. It does not measure graph cache invalidation, supply-chain proof completeness or operational closure rates.

## CQB

Hypothesis. Exhaustive evaluation can detect equivalent rewrites and show the first differing assignment for small authorization guards. The [Rust example](../src-tauri/examples/equivalence.rs) accepts only JSON booleans and arrays with operators var, not, and, or. Variables are immutable, independent, total and two-valued. Evaluation short-circuits after validation of the entire input. No implicit values, numeric conversions, overflow semantics, side effects or user-defined functions. Bounds are 65,536 bytes, 12 variables, 512 nodes, depth 32, 1,000,000 evaluations and a cooperative 250 ms evaluation deadline. Unsupported, malformed, incomplete or exhausted input cannot yield a positive proof. BLAKE3 covers the input and each canonical JSON expression.

[64 observations](raw/cqb.jsonl) comprise 14 handwritten cases and 50 operator flips. Exact AST equality identified zero identical pairs. Enumeration returned 15 equivalent, 43 different with replayable witnesses and six unknown. A separate eager Python truth table agreed on the 58 in scope. The [Z3 comparison](raw/z3.jsonl) checks whether the XOR of the same two guards is satisfiable. Z3 agreed on 58/58 and all 43 new witnesses replayed. The other six rows remain explicitly excluded from the solver comparison. A synthetic guard rejecting suspended accounts removed six violating assignments. A cosmetic operand swap left all six. This tests one policy, not real remediation.

Median standalone Rust process time was 60.021 ms. Median in-process Python Z3 expression construction and solving time was 0.796 ms. Different startup costs prevent a speed comparison. Retain enumeration as a reference only. Evidence is limited to the supplied expressions and model. No cross-language proof, real repair corpus, plugin sandbox or solver dependency ships in Genesis.
