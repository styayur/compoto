# Compoto Equivalence Benchmark · CQB 1

[Initial frozen gates](../../RESEARCH_BACKLOG.md) · [64-case development pilot](https://github.com/styayur/compoto/tree/8e0b2fe8ed37759751d19aa31ac4e59d513614d7/research)

## Question

Does bounded evaluation of pure Boolean authorization guards identify additional model-equivalent pairs beyond exact syntax without any unsound proof? Does it distinguish a target policy repair from a cosmetic edit? Prefer a portable exhaustive evaluator if it meets these gates. Z3 is an offline research comparator and never supplied to the app. No executable program, host expression, plug-in, shell or file access is part of this language.

## Contract

The source is a JSON syntax tree. Literals are the two Booleans. Arrays may contain `["var",name]`, `["not",expr]`, `["and",expr,expr]` or `["or",expr,expr]`. Identifiers consist of 1–48 ASCII letters, digits and underscores. Values are independent immutable total Booleans. Conjunction and disjunction short-circuit, but the full syntax must be validated first. No coercion, arithmetic, overflow, function calls, program text, exceptions, side effects, nullable data or unknown operations. Reject unsupported syntax even in unvisited arms. This model makes no claim about arbitrary programs, scanners or the authenticity of supplied expressions.

Use at most 65,536 input bytes, 512 expression nodes across all terms, depth 32 with roots at depth zero, 12 distinct names, one million evaluated nodes and 250 ms per analysis. The caller can only lower the step and time limits. Visit every assignment using ascending variable names in low-to-high bit order. Return unknown for every incomplete analysis, with a reason. Report source and input digests, analyzer and rule versions, assumptions, budgets, actual work and assignment truth bits. An optional third expression describes a forbidden environment. Count and replay witnesses to grants in those environments on each side. Removing all such grants is a scoped model assertion only. It cannot validate availability, policy completeness, scanner coverage or a real deployed fix.

## Corpus and comparisons

Freeze the generator, historical source hashes, inputs and expected result digests before evaluation. Use handwritten boundary cases, a deterministically generated set of pure guards and mutants, and a projection of an already documented permission hardening in this AGPL-3.0-only repository. Do not execute historical workflows. The independent oracle uses Python integer bit planes and eager evaluation. Compare only the supported semantic cases with a second offline Z3 process, using a 250 ms solver timeout and one million resource units per query. Exact AST equality is a structural baseline, with type-sensitive comparisons. Preserve all failures and timeouts. Compare all assignment bits and replay every returned witness in another evaluator. Exclude incomplete/unsupported inputs from semantic accuracy and include them in rejection statistics.

The historical case models manual dispatch only. The prior build had no trusted-source predecessor. Its subsequent gate requires the checked-out revision to match the event revision, the main ref and its tip, and a successful main push CI for that revision. Keep checkout success, event type, policy construction and all other job conditions fixed. A cosmetic control retains an unrestricted manual guard and an incomplete control omits a necessary condition. Independent source checks bind both projections to their original public workflow blobs. No execution permissions are granted or exercised. The projection does not evaluate GitHub Actions syntax, trust infrastructure, code behavior or the workflow as a whole.

Require exact agreement on all modeled assignments, replayed counterexamples, strictly more equivalent valid pairs than structural equality, zero unsound equivalences, and no proof on timeout, over-budget, malformed or effectful cases. Report disagreements by stratum, tool versions and negative findings. Any unresolved mismatch blocks promotion. No tuning on the measured corpus. Never close a finding or transfer a disposition from this result.
