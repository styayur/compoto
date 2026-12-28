# Compoto

**Local-first security computation and evidence reasoning.** · [Compoto](https://styayur.github.io/compoto/)

[Windows x64 and CLI](https://github.com/styayur/compoto/releases/latest) · [Third-party notices](THIRD_PARTY_NOTICES.txt)

**Source builds for v0.5.0** add an optional [Boolean permission check](docs/genesis.md#compare-local-authorization-conditions) in Remediation verification, CLI and MCP. A counterexample describes the supplied model only. [CQB results](benchmarks/cqb/RESULTS.md)

**[Compoto v0.4.0 · Evidentia](https://github.com/styayur/compoto/releases/tag/v0.4.0)** adds a [read-only evidence explorer](docs/genesis.md#inspect-evidence-for-one-finding) to findings, CLI and MCP. Preview how withdrawing a fact changes support. [CEB results](benchmarks/ceb/RESULTS.md) · [Windows measurements](docs/research/evidentia-performance.md) · [Release verification](https://github.com/styayur/compoto/issues/89)

**[Compoto v0.3.0 · Continuity](https://github.com/styayur/compoto/releases/tag/v0.3.0)** adds [read-only evidence changes](docs/genesis.md#compare-recorded-evidence) in Scan comparison, CLI and MCP. [CCB results](benchmarks/ccb/RESULTS.md) · [Release history](https://github.com/styayur/compoto/releases) · [Windows measurements](docs/research/continuity-performance.md) · [Release verification](https://github.com/styayur/compoto/issues/81)

[v0.2.1](https://github.com/styayur/compoto/releases/tag/v0.2.1) includes the opener patch, license texts and build attestations.

**[Compoto v0.2.0 · Identity](https://github.com/styayur/compoto/releases/tag/v0.2.0)** adds [read-only comparisons](docs/identity.md) in the finding overview, CLI and MCP. Back up your workspace before upgrading. [388 CIB comparisons and limitations](benchmarks/cib/RESULTS.md) · [Release verification](https://github.com/styayur/compoto/issues/77)

**[Compoto v0.1.0 · Genesis](https://github.com/styayur/compoto/releases/tag/v0.1.0)** starts a new product series after Developer Security Workspace (DSW) v1.0.1. Compoto installs separately. Back up DSW and transfer data before the first Compoto launch. The screenshot below shows DSW. [Migration and agent tools](docs/genesis.md) · [Baseline](BASELINE.md) · [Research](ALGORITHM_RESEARCH.md) · [Genesis verification](https://github.com/styayur/compoto/issues/74)

Investigate SARIF findings on Windows. Follow a trace across source files, compare two scans and keep triage notes when a finding reappears.

[简体中文](README.zh-CN.md) · [DSW v1.0.1](https://github.com/styayur/compoto/releases/tag/v1.0.1) · [Architecture](docs/architecture.md) · [Demo](docs/demo-workspace.md) · [Discussions](https://github.com/styayur/compoto/discussions)

[Genesis measurements](docs/research/genesis-performance.md) · [Identity measurements](docs/research/identity-performance.md)
[![build](https://github.com/styayur/compoto/actions/workflows/ci.yml/badge.svg)](https://github.com/styayur/compoto/actions/workflows/ci.yml)
[![license: AGPL-3.0-only](https://img.shields.io/badge/license-AGPL--3.0--only-blue)](LICENSE)

![Finding Debugger: native Monaco source and SARIF trace](docs/assets/desktop-trace-v1.png)

[Windows demo capture and provenance](docs/assets/README.md) · [Alpha assessment](https://github.com/styayur/styayur/blob/main/portfolio/maturity.json). Long-term operation and upgrades between Compoto versions still need field validation.

## Install

Download the Windows x64 NSIS installer and `SHA256SUMS.txt` from [GitHub Releases](https://github.com/styayur/compoto/releases). Windows 10/11 and WebView2 are required. Compoto uses a self-signed Authenticode certificate. It provides no public CA trust or SmartScreen exemption. The public certificate and checksums accompany the release. Do not automatically trust the certificate as a root. See [signature verification](docs/release.md).

## First investigation

Choose **Try Demo Workspace** to open two synthetic scans without installing scanners. Select **SQL data flow**, step through **Trace** and inspect **Fix**. Compare both runs in **Scan history**. [Demo guide](docs/demo-workspace.md)

1. Open a repository or import SARIF 2.1.0.
2. Filter SQLite-backed finding pages and open a finding in Monaco.
3. Choose a trace path, step through source/propagation/sink, and inspect rule, fix and raw evidence.
4. Compare scans with explained Native/Exact/Context/Relocated matches.
5. Save triage on a stable identity so decisions survive rescanning.

## Scanner matrix

Scanner binaries are installed separately and never silently downloaded by Compoto.

| Producer | Input to Compoto | Notes |
| --- | --- | --- |
| Semgrep | Native SARIF | Metrics disabled; user-selected rules/config |
| Trivy | Native SARIF | SCA, secrets, configuration, containers and licenses |
| TruffleHog | Trusted JSON adapter | Raw candidate values removed; verification follows scanner settings |
| Bandit | SARIF / trusted JSON adapter | Formatter fallback retains rule, severity, confidence and CWE |
| Gitleaks extension | Native SARIF file | Explicit approval; reviewed offline/read-only profile |
| CodeQL and other tools | Imported SARIF | CodeQL runtime remains user-provided; no engine bundled |

[Provider details and historical verified versions](docs/scanner-providers.md) · [Extension security boundary](docs/extension-model.md)

[Architecture and Security IR](docs/architecture.md) · [Database compatibility](docs/sqlite-integer-compatibility.md)

## Security and privacy

Source reads stay within the canonical workspace. Scanner processes use executable + argv, with bounded logs, deadlines and cancellation. SARIF/log redaction runs before persistence and UI log events. Context fingerprint metadata contains only hashes.

Compoto has no account, telemetry, analytics or cloud storage. External scanners may have their own network/database/credential-verification behavior. Extension permission declarations are not an OS sandbox for a malicious native binary. [Security model](docs/security-model.md) · [Private vulnerability reporting](SECURITY.md).

## Known limits

- SARIF import streams through disk-backed staging with cancellation: 1 GiB input, 2 MiB per result/value, 8 MiB metadata. Scanner machine output remains capped at 128 MiB; full Raw inspection at 8 MiB.
- Duplicate ambiguous findings remain unmatched; v1 does not match across different rules or conflicting symbols.
- Extension execution currently supports the reviewed Gitleaks profile only; arbitrary native commands/custom converters are disabled.
- Full CodeQL database analysis is not bundled. Self-signed Authenticode is available for v1.x releases; public-CA trust and timestamping are not provided.
- 100k synthetic imports pass locally (about 1.32 GiB peak in a debug test); low-memory and independent machine validation remain separate from that synthetic measurement.

## Development

Use Node.js 22 (the CI version), pnpm 12.10.0 and stable Rust; native Windows development also needs C++ Build Tools and WebView2. From a full checkout:

```powershell
git clone https://github.com/styayur/compoto.git
cd compoto
pnpm install --frozen-lockfile
pnpm typecheck
pnpm test
pnpm build
cargo fmt --manifest-path src-tauri/Cargo.toml --all -- --check
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml
pnpm tauri dev
```

Windows desktop validation additionally uses `--features desktop`. Build an installer with `pnpm tauri build` (MSVC C++ Build Tools required), or use the existing [GNU fallback](scripts/build-windows-gnu.ps1) with an installed GNU/MinGW toolchain. [CI and release operations](docs/release.md).

Generate performance inputs with `node scripts/generate-large-sarif.mjs 50000 work/large-50000.sarif`. [Benchmarks and limits](docs/performance.md).

## Contributing

Read [CONTRIBUTING.md](CONTRIBUTING.md), run the applicable checks above, and include a redacted reproduction plus version/platform and untested boundaries. Never commit real findings, source snapshots or credentials.

Use [Issues](https://github.com/styayur/compoto/issues) for bugs and Discussions for usage questions. Report vulnerabilities privately through [SECURITY.md](SECURITY.md).

## Licensing

Application source: **AGPL-3.0-only** ([LICENSE](LICENSE)). Optional scanners retain their own terms and are not bundled. See [NOTICE](NOTICE.md), [third-party licenses](THIRD_PARTY_LICENSES.md), and [licensing](docs/licensing.md).

This project is not affiliated with or endorsed by any scanner vendor.
