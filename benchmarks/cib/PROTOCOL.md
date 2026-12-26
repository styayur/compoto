# Compoto Identity Benchmark · evaluation set 1

Frozen on 2026-12-26 before the Identity implementation or scoring. The [original protocol](../../RESEARCH_BACKLOG.md) and the [development experiments](https://github.com/styayur/compoto/tree/8e0b2fe8ed37759751d19aa31ac4e59d513614d7/research) are separate. The original 14 pairs are excluded from this evaluation. The author knows the generation procedure. This is a reproducible held-out set, not a blind external competition.

## Reproduce

Use a full clone with Git, Python 3.15.2 and the Git objects in [history.jsonl](history.jsonl). From the root, run `python benchmarks/cib/freeze.py work/cib-1` against a new directory. Compare SHA-256 for each output to [freeze.json](freeze.json). Generate a second copy on a clean checkout and check hashes before scoring. No network requests, scanner installation or source execution are required.

Only inputs.jsonl may be supplied to the predictors. Keep labels.jsonl out of predictor arguments, source and working directory. Record the algorithm commit and prediction hash before joining by opaque case ID. Store every outcome including errors. Reusing any result to tune the predictor retires this split for future acceptance. An additional split is required if the implementation changes in response to labels.

## Strata

* The history stratum comes from nine fixed revisions of this public AGPL-3.0-only project. Both license blob IDs are checked at generation time. Only package identity, version, advisory identifier, manifest digest, path, line and commit identifiers are needed. Files are the product manifest and a scanner test fixture. The temporal oracle uses manifest coordinate, package and advisory. The same affected coordinate in adjacent revisions is a link. An updated coordinate outside the range is absent. A different advisory or package is a negative. These 28 attempts include repeated inventory entries, not 28 independent real vulnerabilities or proof of exploitability. Versions were projected into observations using advisory ranges, without running old packages or rescanning production code.
* The other 360 attempts were generated in new synthetic namespaces. Operation labels describe the known source lineage. A unique move, reformat, version change or rename preserves it. Changed guards, conflicts, missing syntax, multiple indistinguishable descendants and malformed data require abstention. An absent target is scored as no justified link. This does not imply resolution or safety. No user workspaces, scanner telemetry or provider outputs are included.

Advisory facts are adapted from GitHub Advisory Database, retrieved on 2026-12-26. Sources are [pnpm](https://github.com/advisories/GHSA-jg5c-8mvg-5wph), [lodash 1](https://github.com/advisories/GHSA-p6mc-m468-83gw) and [lodash 2](https://github.com/advisories/GHSA-35jh-r3h4-6jhm). See the [upstream license](https://github.com/github/advisory-database/blob/main/LICENSE.md) and [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). No upstream package code, advisory prose or rules are redistributed. The project license remains unchanged.

## Decision rule

Compare a unique native/exact baseline, the actual complete legacy matcher and the new identity proposal layer on identical candidates. The A–G development comparisons remain in the research branch. Publish counts, precision, recall, false proposals per proposed link, false verified merges, rejection rate and disposition writes separately. A unique candidate is a proposal. Only a verified identity can share a disposition. A refusal or ambiguous result is a rejection. A wrong link on a positive case is also a miss.

Use pooled micro counts for the predeclared strict recall improvement with no precision loss against both original baselines, and report both strata separately. Any false verified merge, inherited candidate disposition, missing case or empty required denominator blocks promotion. Time and memory include the actual evaluator on Windows. Report scaling separately using deterministic workload expansion, keeping the denominator at 388. Scientific independence, data integrity and all other release gates remain required after the review waiver.
