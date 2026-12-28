# Compoto

**Local-first security computation and evidence reasoning.** · [Website](https://styayur.github.io/compoto/) · [简体中文](README.zh-CN.md)

Investigate SARIF findings locally. Trace a code path, compare scans and see which conclusions still hold when you withdraw evidence. The desktop app, CLI and MCP share a Rust core. No account or cloud service is required.

**[Compoto v0.5.0 · Equivalence](https://github.com/styayur/compoto/releases/tag/v0.5.0)** · [Windows x64 and CLI](https://github.com/styayur/compoto/releases/latest) · [Verify a download](docs/release.md) · [Third-party notices](THIRD_PARTY_NOTICES.txt)

Open a finding, expand **Remediation verification**, load the synthetic example and compare conditions. Adding approval to a membership check changes one decision. An unapproved member loses access. [Try all four cases](https://styayur.github.io/compoto/#rules). The comparison applies only to the supplied Boolean model. A deployed repair needs separate evidence.

[Migration, CLI and MCP](docs/genesis.md) · [Architecture](docs/architecture.md) · [Demo](docs/demo-workspace.md) · [Release history](https://github.com/styayur/compoto/releases) · [Discussions](https://github.com/styayur/compoto/discussions)

| Task | Scope | Measurements and verification |
|---|---|---|
| [Check permissions](docs/genesis.md#compare-local-authorization-conditions) | Up to 12 Boolean variables. Timeouts stay unknown. | [CQB](benchmarks/cqb/RESULTS.md) · [Windows](docs/research/equivalence-performance.md) · [Checks](https://github.com/styayur/compoto/issues/92) |
| [Inspect evidence](docs/genesis.md#inspect-evidence-for-one-finding) | Trace sources and preview the effect of withdrawing a fact. | [CEB](benchmarks/ceb/RESULTS.md) · [Windows](docs/research/evidentia-performance.md) · [Checks](https://github.com/styayur/compoto/issues/89) |
| [Compare scans](docs/genesis.md#compare-recorded-evidence) | Review recorded changes. A missing observation still needs investigation. | [CCB](benchmarks/ccb/RESULTS.md) · [Windows](docs/research/continuity-performance.md) · [Checks](https://github.com/styayur/compoto/issues/81) |
| [Trace identity](docs/identity.md) | Read-only candidates never inherit accepted risk. | [CIB](benchmarks/cib/RESULTS.md) · [Windows](docs/research/identity-performance.md) · [Checks](https://github.com/styayur/compoto/issues/77) |

**Moving from DSW**　Compoto restarts version numbering with [Genesis](https://github.com/styayur/compoto/releases/tag/v0.1.0) and installs separately from [Developer Security Workspace v1.0.1](https://github.com/styayur/compoto/releases/tag/v1.0.1). Back up DSW and [transfer the database](docs/genesis.md#explicit-windows-transfer) before the first Compoto launch. Back up existing Compoto data before upgrading.

[Historical Windows UI](docs/assets/desktop-trace-v1.png) · [Screenshot provenance](docs/assets/README.md) · [Alpha maturity assessment](https://github.com/styayur/styayur/blob/main/portfolio/maturity.json). The screenshot shows DSW's bundled demo. The GitHub stable release passed controlled install, upgrade and recovery tests. Long-term field validation remains open.

[![build](https://github.com/styayur/compoto/actions/workflows/ci.yml/badge.svg)](https://github.com/styayur/compoto/actions/workflows/ci.yml)
[![license: AGPL-3.0-only](https://img.shields.io/badge/license-AGPL--3.0--only-blue)](LICENSE)

<details>
<summary>Earlier releases and studies</summary>

[Identity](https://github.com/styayur/compoto/releases/tag/v0.2.0) · [v0.2.1](https://github.com/styayur/compoto/releases/tag/v0.2.1) · [Continuity](https://github.com/styayur/compoto/releases/tag/v0.3.0) · [Evidentia](https://github.com/styayur/compoto/releases/tag/v0.4.0) · [Baseline](BASELINE.md) · [Research](ALGORITHM_RESEARCH.md) · [Genesis measurements](docs/research/genesis-performance.md) · [Checks](https://github.com/styayur/compoto/issues/74)

v0.2.1 includes the opener patch, license texts and build attestations.

</details>

## Install

Download the Windows x64 NSIS installer and `SHA256SUMS.txt` from [GitHub Releases](https://github.com/styayur/compoto/releases). Windows 10/11 and WebView2 are required. Compoto uses a self-signed Authenticode certificate. It carries no public CA trust, trusted timestamp or SmartScreen exemption. The public certificate and checksums accompany the release. Do not automatically trust the certificate as a root. See [signature verification](docs/release.md).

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
- Packaging is limited to Windows x64. Full CodeQL database analysis requires a separate installation.
- On one Windows x64 PC, two 100,000-result imports and a comparison took 154.386 seconds at the median. The median peak working set was 61.01 MiB. [Three v0.5.0 trials](docs/research/equivalence-performance.md) used a 512 MiB limit on the Rust debug test process, excluding WebView2 and scanners. The [earlier 1.32 GiB result](docs/performance.md) measured a whole-document importer.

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
