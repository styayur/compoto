# Distribution decisions · 2026-12-26

Compoto continues the repository's [AGPL-3.0-only](LICENSE). Preserve existing copyright, contributor history, [notices](NOTICE.md), [third-party licenses](THIRD_PARTY_LICENSES.md), Monaco patch provenance and [vendored GLib backport](security/glib-backport.md). Release source must correspond to shipped binaries, including patches and build instructions. Review network source obligations if an optional hosted product ever exists. No new license grant is implied by a rename.

The [inventory](COMPONENT_AUDIT.md) separates code from associated content. Keep MIT notices and Apache license, attribution, modification and applicable NOTICE files. Check LLVM exceptions in the actual build. Do not redistribute LGPL components until library source, replacement and linking obligations have been resolved. A dual license requires a documented choice. GitHub's NOASSERTION on Z3 and Landlock led to reading LICENSE.txt and Cargo.toml. The third-party subtrees still require file-level review. No scanner binaries, grammars, solver, policy bundle, feed mirror or corpus from another repository are included by this review.

| Material | Evidence and boundary | Decision |
|---|---|---|
| [OSV](https://google.github.io/osv.dev/data/) | Aggregates multiple databases. Check each origin, record changes, attribution and terms on the snapshot date. | Accept authorized local inputs. No bulk redistribution. |
| [EPSS](https://www.first.org/epss/faq) | FIRST requests attribution. Record FIRST, score date, model and retrieval source. An accessible API does not establish all derivative dataset rights. | Keep scores separate from verification. No bundled dataset. |
| [NVD](https://nvd.nist.gov/developers/terms-of-use) | Review API terms, attribution notice, limits, linked third-party descriptions and CVE terms separately. | No network connector or copied records. |
| [SPDX](https://spdx.github.io/spdx-spec/), [CycloneDX/VEX](https://cyclonedx.org/capabilities/vex/), [in-toto](https://in-toto.io/), [SLSA](https://slsa.dev/spec/v1.2/provenance) | Specification, schema, implementation, SBOM payload and attached materials can have distinct owners. A provenance claim requires separate signature and subject verification. | Test with self-authored minimal records only. |
| Semgrep, CodeQL, Gitleaks | [Semgrep Rules License](https://semgrep.dev/legal/rules-license/), [CodeQL CLI terms](https://github.com/github/codeql-cli-binaries/blob/main/LICENSE.md), extension notices and binary terms are separate. | Retain user installation, report adapters and existing synthetic fixtures. Do not repackage vendor rules. |
| Identity history | Require exact public revisions, per-file licenses, provenance, attribution, no private source and independently labelled ground truth. | Keep self-authored generated examples distinct from real evolution. Unreviewed pairs cannot enter a frozen split. |

Before each release capture target-specific cargo-deny, RustSec and frontend results again. Resolve missing licenses with primary files. A dev dependency or a row in an upstream SBOM alone does not establish what an installer redistributes.
