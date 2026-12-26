# Frozen acceptance protocol · before production changes

Freeze date 2026-12-26, main 7be1959, DSW d440d86. Every stage inherits all previous gates. No release from a benchmark alone. On an incomplete run retain all failed or unmeasured rows and mark the release blocked. Changes to the protocol require a dated explanation and a new independent test split.

| Target | Comparison, data and precommitted gates |
|---|---|
| Genesis | Two 100,000-result imports and diff under the existing 512 MiB hard process cap. Exactly 100,000 Existing, 100-row payload < 128 KiB, zero partial commits on cancel, zero lost projects, history, notes or accepted triage after a validated migration. Compare medians of three same-machine runs versus DSW v1.0.1, elapsed time and peak working set each ≤ 1.20×, p95 page time ≤ 1.20× with at least 20 samples. |
| CIB · Identity | Freeze hidden labels and hashes before evaluation, separate repository lineages, independently review real evolution and synthetic strata. Compare Native/Exact and current full matcher to A–G [candidates](ALGORITHM_RESEARCH.md). Precision = correct links / links, recall = correct links / true links, false merges / links and rejections / attempts. Require nonempty denominators, higher recall with no lower precision on held-out data, zero false verified merges and zero inherited candidate dispositions. Include version changes, duplicate code, moves, renames and malformed inputs. |
| CCB · Continuity | Cold rebuild oracle for each revision. 1k, 10k and 100k objects, 1 object, 1%, 25%, 100% edits and rule changes. At least 100 observations per cell plus 24h Windows x64 soak. Nearest-rank p50/95/99, peak working set, disk bytes, hit rate, corrupt object recovery. Zero stale hits and exact canonical equality at every revision, p95 one-object faster than rebuild. |
| CEB · Evidentia | Compare uncached recomputation to retracted graph. Cover contradictory, missing, expired, historical, partial, unreachable, repeated, invalid fix and withdrawn support. Require zero incorrect closures, every derived conclusion traceable to current inputs, every expected unknown preserved. Report completeness against explicitly required evidence fields. |
| CQB · Equivalence | Compare exact AST and truth table with optional solvers on the same generated and handwritten cases. Require agreement with an independent oracle on all modeled assignments, replay every counterexample, zero unsound equivalences, zero positive proofs on timeout, unsupported or effectful input. Include short-circuit, integer boundaries, invalid rewrites, expensive expressions and changed versus cosmetic fixes. |

For each experiment record hypothesis, paper/version, source license, immutable inputs and split, OS/CPU, toolchain, commit, command, resource limits, raw output, negative results, selected and rejected variants. Do not promote a prototype on its development fixtures.

## Stable checklist for each tag

1. Zero failed fmt, clippy with warnings denied, Rust unit/integration, frontend typecheck, lint, tests, build and browser checks. Run CLI and stdio protocol tests including adversarial budgets, permissions, pagination and error cases.
2. Windows native desktop, actual installer install, migration/upgrade, launch, uninstall, retained data and restore. Kill the migrator between snapshot and publication. Test incomplete WAL, bad and future schemas.
3. Dependency, license, scanner and CodeQL evidence, no unreviewed high-severity findings, matching app/installer signatures against the published certificate and exact SHA-256 manifest. Preserve all warnings and signer trust limits.
4. Verify preceding Stable comparison, bilingual documentation and site, independent review, required pull request checks, main CI and successful manual signed build of the same commit. Use a fresh tag only after approval.
5. Verify published tag target, assets and Latest via the API. Download again, verify checksums, signatures and install/launch on Windows. Retain evidence before advancing.

## Review decision · 2026-12-26

The project owner waived the independent release review for this task. The original checklist above remains as the audit record. No review is counted as performed through this waiver. Existing repository rules, test independence, frozen data and numerical thresholds remain in effect.
