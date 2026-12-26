# DSW migration baseline · 2026-12-26

## Original repository

GitHub repository 1388710049, originally styayur/developer-security-workspace. Restored full history (54 commits on main). Main 7be1959b4c700208dbd8abea9955cdbf9a27039e is 43 commits beyond DSW v1.0.1 d440d861ba6a4500667776f8971378c9760cdb15. The working branch starts at that main commit. No open PRs or issues at inventory. The 73 returned records were closed pull requests. No Pages site. Five additional unprotected heads were left alone.

| Branch | HEAD |
|---|---|
| assurance/recovery-1218 | ccd7a46 |
| codex/docs-portfolio | fbe4814 |
| codex/phase-1-5-source-security | 723f762 |
| codex/tauri-compat-1217 | 66ef346 |
| dependabot/npm_and_yarn/frontend-minor-patch-b364d4c184 | 0e6038c |

Published tags v0.1.0-preview (871312b), v1.0.0 (cb692fd) and [v1.0.1](https://github.com/styayur/compoto/releases/tag/v1.0.1) remain historical. The API also returned a separate draft preview. Latest was v1.0.1. Official download hashes matched SHA256SUMS.txt. The repository verifier accepted the downloaded NSIS and 7-Zip extracted application against the pinned self-signed certificate. Windows reported an untrusted root. No root trust was added.

| File | SHA-256 |
|---|---|
| Developer.Security.Workspace_1.0.1_x64-setup.exe | E003763E3E596747342CF0D917247CA8B8D301F93C603316B8041A81FE2F5FC9 |
| DSW-self-signed.cer | 7FA0B415B533DD41F5460EF1E834C2237D2112ACDBB606B40834E9D216FFB9D8 |
| SHA256SUMS.txt | D393A75D5B8CF129F674111458ADF83FFB62C98878B4972489067A8E31C84CED |

## Behavioral contracts

* React 19 and Monaco display Rust-normalized Security IR v1 over Tauri 2 IPC. Default Rust features exclude desktop commands but tauri-build was an unconditional build dependency and the default binary did nothing. The original per-user NSIS uses dev.styayur.developer-security-workspace and the app-data workspace.db. Preserve SQLite history and local UI layout keys. Isolate the new product from numeric downgrade detection.
* In [storage](src-tauri/src/storage), SQLite uses WAL, foreign keys, a connection mutex and transactional schema 1 → 2 migration. A future version is rejected. A failed migration must roll back, never reset. Preserve original files including WAL on interruption. Recovery from a killed process and an actual installer downgrade were not established by the old release checks.
* [Streaming input](src-tauri/src/sarif/streaming.rs) uses disk staging, 1 GiB total, 2 MiB value, 8 MiB metadata and 1M results. Normalization and matching use staged SQLite and cancellation checks including the commit progress handler. Detail references load one redacted artifact result. 100-row UI, 500 maximum, 8 MiB raw inspection. Export still batches current non-fixed findings.
* [Matcher](src-tauri/src/matching.rs) and SQL implement unique Native → Exact → Context → Relocated with incompatible supplied symbols excluded. The legacy decision path can copy triage for weak relocated matches. Preserve historical observations and treat new candidate-only results separately. New, Existing, Changed, Fixed and Reopened depend on prior identity and completed scanner coverage. Partial, changed-files, failed or cancelled runs cannot prove absence.
* [Providers](docs/scanner-providers.md) handle Semgrep, Trivy, TruffleHog and Bandit, plus approved Gitleaks manifests. Executable + argv, deadlines, cancellation and redaction are distinct from OS containment. Logs have 2 MiB/2,000-line limits and machine output 128 MiB. Source uses canonical containment and 2 MiB inline checks. Review race windows and post-open bounds. No installed provider is part of the baseline unit run.

## CI inventory

Main rulesets 24222238 and 26763218 protect against deletion and non-fast-forward updates, require squash PRs, resolved conversations and both frontend-core (ubuntu-latest, windows-latest). Required approving review count is zero in the API. Keep independent release review separate. [Main CI 50289248778](https://github.com/styayur/compoto/actions/runs/50289248778), [dependency checks 50795657455](https://github.com/styayur/compoto/actions/runs/50795657455) and [GLib 50289272650](https://github.com/styayur/compoto/actions/runs/50289272650) succeeded on main. They do not validate Compoto.

Six tracked workflows cover both CI runners, dependency checks, optimized vendored GLib regression and full Rust CodeQL, native eligible PR auto-merge, manual pinned real scanners and main-CI-gated signing/publication. Hosted inventory also lists tauri-pair (absent from this tree), disabled agentic-actions-security and dynamic GitHub services. CodeQL default setup is weekly with Actions, JS/TS, Python and Rust. Zero open CodeQL and Dependabot alerts at query time. Dependabot schedules npm, cargo and GitHub Actions twice monthly. Release uses a separate publish job and rejects existing releases. Signing secret names exist, contents and current validity untested.

## Measurements

Windows 10.0.26300 x64, Ryzen 7 H 255, stable Rust 1.100.1 windows-gnu, MinGW GCC 16.2.0, Python 3.15.2. MSVC link.exe absent. Test the original tag in a detached worktree using the [Windows GNU environment](scripts/build-windows-gnu.ps1). Record job metrics and stdout separately. The 512 MiB budget covers the Rust process only. Concurrent builds make elapsed times descriptive.

```powershell
cargo test --locked --manifest-path src-tauri/Cargo.toml --lib
node scripts/generate-large-sarif.mjs 100000 work/100k.sarif
python scripts/benchmark-low-memory.py TEST_EXECUTABLE work/100k.sarif work/v1-100k 512
```

d440d86 passed 59 Rust library tests, 4 ignored. Report 29,292,291 bytes, SHA-256 957e705ede451b3411ea35473a4df3d4ec6c6dbfcab9120148fe1f9df2041175. See [original comparison](docs/performance.md) and [frozen gates](RESEARCH_BACKLOG.md).

On a Git archive of 7be1959, Node 22.24.0, pnpm 12.4.2, npm 10.9.9, frozen install, scanner fixture npm ci, typecheck, 18 frontend tests, build and Playwright 1.63 synthetic IPC checks passed. A large lazy bundle warning remains. cargo audit scanned 484 dependencies with warnings. Production pnpm audit found one critical advisory against the pinned package manager [GHSA-jg5c-8mvg-5wph](https://github.com/advisories/GHSA-jg5c-8mvg-5wph). A separate test installation of 12.10.0 passed frozen install and reported no known vulnerabilities. Retest on the actual branch.

[Job metrics](docs/research/dsw-metrics.json) and [stdout](docs/research/dsw-benchmark.txt) record 947.452 s wall time, 66,809,856 bytes peak working set, 54,689,792 bytes peak committed. Both passes returned 100,000 with 100,000 Existing. Pages took 453 and 1,044 ms and serialized to 54,764 and 55,764 bytes. On main, Rust core passed 65 and desktop 68 tests with 4 ignored in each suite. This single old-tag run establishes a repeatable input and memory baseline, with no percentile or regression claim.
