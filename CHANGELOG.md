# Changelog

## Compoto 0.5.0 · Equivalence source changes

- Compare pure Boolean authorization conditions with a bounded optional evaluator. Review counterexamples, regression cases and differences outside the target. Preserve unknown results on timeout.
- See the [operator guide](docs/genesis.md#compare-local-authorization-conditions) and [study](benchmarks/cqb/RESULTS.md) for limits. The installation ID and database schema are unchanged.

## Compoto 0.4.0 · Evidentia

- Inspect a finding, preview evidence withdrawal and keep contradictory or missing support visible. Local supply-chain projections remain separate from verification.
- See the [operator guide](docs/genesis.md#inspect-evidence-for-one-finding) and [study](benchmarks/ceb/RESULTS.md) for limits. The installation ID and database schema are unchanged.

## Compoto 0.3.0 · Continuity

- Compare recorded evidence in two completed scans through one local read-only core. See the [operator guide](docs/genesis.md#compare-recorded-evidence) for limits and interpretation.
- Retain schema 2, explicit DSW migration and all existing scanner modes. The previous public installer is checked before upgrade.

## 0.2.1

Ship Windows notices with the opener backport, sign both products, and attest release subjects.

## Compoto 0.2.0 · Identity

- Added [read-only candidate history](docs/identity.md) on desktop, CLI and MCP, optimized repeated page queries and retained the [performance comparisons](docs/research/identity-performance.md).

## Compoto 0.1.0 · Genesis

- Restarted version numbering with a separate Windows application ID, an explicit transfer from DSW and a headless core. [Release history](https://github.com/styayur/compoto/releases) · [Architecture](docs/architecture.md)

## Developer Security Workspace

## 1.0.1 — 2026-10-01

- Serialized scanner runs per project so concurrent starts cannot corrupt identity occurrence counts, latest findings, lifecycle transitions, or triage state.
- Scoped progress and completion events to the active project and scan run, preventing another workspace or run from clearing the current scan state.
- Changed Files mode now passes the changed paths directly to Semgrep, Trivy, TruffleHog, and Bandit instead of scanning the full workspace and post-filtering results.
- SARIF export now contains one current, non-fixed finding per identity rather than every historical occurrence.
- ScannerRun history now persists the scanner version detected immediately before each real run.

## 1.0.0 — 2026-09-28

- Streaming SARIF import, bounded disk staging, global collision-safe matching, progress and transactional cancellation.
- Hard-memory benchmark harness, Gitleaks extension smoke, desktop walkthrough and release evidence.
- Hosted MSVC build with self-signed Authenticode application/installer signatures, public certificate and SHA-256 checksums.


### Security IR and investigation workflow

- Fixed Windows desktop test/app manifests: Common Controls v6 applies to library tests, with a build-local GNU resource override and MSVC manifest input.

- Versioned Security IR v1 with provenance, typed trace kinds, fingerprints and lifecycle.
- Native/exact/context/semantic matching with collision-safe identities and inherited triage.
- New/Existing/Fixed/Reopened/Changed comparisons, SQLite pagination and lazy raw references.
- Transactional schema 1 → 2 migration preserving Preview data and redacting legacy artifacts.
- Thread-aware Trace Debugger with keyboard stepping and cross-file source navigation.
- Reviewed declarative Gitleaks runtime, manifest/binary approval and explicit permission display.
- Bounded machine output/logs, cancellation fixes, GitHub/Slack redaction fix.
- Two-scan synthetic tutorial, normalization goldens, lifecycle/storage/UI regression tests and large-SARIF generator.
- Linux/Windows CI, desktop-feature checks, dependency audit and manual real-scanner workflow.


## v0.1.0-preview

Initial Preview MVP.

### Added

- Tauri 2 desktop shell with React, TypeScript, Vite, Tailwind, Radix, Monaco, TanStack Query, TanStack Virtual, Zustand, and React Router.
- Rust SARIF 2.1.0 parser, Security IR normalizer, workspace path mapper, secret redactor, and BLAKE3 fingerprint engine.
- SQLite persistence for projects, scan runs, scanner runs, findings, triage, fingerprints, settings, rules, and raw artifacts.
- Findings inbox with search, severity, scanner, category, status, file, CWE, and rule filters.
- Finding Debugger with Monaco source navigation and SARIF code-flow Trace Player.
- Raw redacted SARIF inspector and full-run viewer.
- Scan history, cancellation, scanner logs, New/Existing/Fixed diff, and workspace fingerprint comparison.
- Semgrep, Trivy, TruffleHog, and Bandit providers with structured process execution.
- Changed Files filtering from Git status.
- SARIF import/export and a real-parser Demo Workspace.
- CodeQL runtime selection and verification without engine redistribution.
- Extension manifest schema, loader, validator, and metadata-only permission model.
- Components and licenses UI.
- AGPL-3.0-only project and third-party documentation.
- GitHub CI and tag-driven NSIS Preview release automation.

### Verified locally

- Semgrep 1.178.0
- Trivy 0.74.0
- TruffleHog 3.97.9
- Bandit 1.9.4

Security scanners can produce false positives and false negatives. Findings should be reviewed in context before remediation or risk decisions.
