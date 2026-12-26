# Component admission review · 2026-12-26

These are external candidates. No new runtime or ruleset is approved by this inventory. Links pin the observed repository HEAD. Version is the GitHub latest release except for egg, egglog and the two dataflow crates, whose crate manifests were read directly. A release and a HEAD can differ. Last push includes non-default branches. All 14 repositories reported archived=false.

| Upstream | Version | Last push UTC | Root evidence | SBOM rows / unresolved | Published advisories |
|---|---|---|---|---:|---:|
| [cargo-fuzz](https://github.com/rust-fuzz/cargo-fuzz/tree/987039d068af5c1ec2631fb1946e9ac834a2bf91) | 0.13.2 | 2026-12-16 | MIT OR Apache-2.0 | 108 / 7 | 0 |
| [cedar](https://github.com/cedar-policy/cedar/tree/48982583c04173b2e03230e752e2a65464dd6661) | v4.16.0 | 2026-12-23 | Apache-2.0 | 479 / 94 | 3 |
| [differential-dataflow](https://github.com/TimelyDataflow/differential-dataflow/tree/f9ccd506f45f0802bebee17c806bcbba19c221d5) | 0.26.1 | 2026-12-25 | MIT | 215 / 21 | 0 |
| [egg](https://github.com/egraphs-good/egg/tree/73975c9819efb4af2f3c6c1b44fa53f8c5742574) | 0.11.0 | 2026-09-28 | MIT | 21 / 20 | 0 |
| [egglog](https://github.com/egraphs-good/egglog/tree/04249aea16fe81575301e8e8efa48d879d757d1d) | 3.0.0 | 2026-12-20 | MIT | 228 / 11 | 0 |
| [guac](https://github.com/guacsec/guac/tree/7f9ce7e3857f2b9365f7656b7edea406e5c54ae1) | v1.1.0 | 2026-12-25 | Apache-2.0 | 519 / 26 | 0 |
| [gumtree](https://github.com/GumTreeDiff/gumtree/tree/98cec0e34f01ff3adbcc5516d7ee83cb8cf6eb2c) | v4.1.0 | 2026-12-26 | LGPL v3 text | 8 / 7 | 0 |
| [joern](https://github.com/joernio/joern/tree/5c3581102b127de67d1e10ee64a74fe466cdc17c) | v4.0.720 | 2026-12-26 | Apache-2.0 | 19 / 16 | 0 |
| [osv-scanner](https://github.com/google/osv-scanner/tree/39c075afd740cfff8a573a85e51547500e22147d) | v2.8.1 | 2026-12-23 | Apache-2.0 | 303 / 32 | 0 |
| [rust-landlock](https://github.com/landlock-lsm/rust-landlock/tree/a05c417578557827ddedabe130615bef1e9de376) | v0.4.8 | 2026-11-20 | MIT OR Apache-2.0 | 14 / 14 | 0 |
| [timely-dataflow](https://github.com/TimelyDataflow/timely-dataflow/tree/7e81cdeeb1588f15707e9b210b3c32c4c4fabcc1) | 0.32.0 | 2026-12-15 | MIT | 21 / 20 | 0 |
| [tree-sitter](https://github.com/tree-sitter/tree-sitter/tree/cf7dc73453f27ddff708429e1a39a7788124b040) | v0.27.3 | 2026-12-26 | MIT | 637 / 41 | 0 |
| [wasmtime](https://github.com/bytecodealliance/wasmtime/tree/2984ebe33cde25d67ea118063785fd101690c13b) | v52.0.1 | 2026-12-24 | Apache-2.0 WITH LLVM-exception | 571 / 51 | 118 |
| [z3](https://github.com/Z3Prover/z3/tree/61745f05166282c570c81a6b8a7adaa586d412c1) | z3-5.5.0 | 2026-12-26 | MIT (root) | 431 / 36 | 0 |

[Snapshot](docs/research/components.json) includes exact SHA, manifest hints, license histograms, flagged package rows and public GHSA IDs, dates and severities. To refresh, use authenticated GitHub REST GET under `repos/{owner}/{repo}` for the repository, commits/HEAD, contents at that SHA, releases/latest, tags, dependency-graph/sbom and all pages of security-advisories. Group the SPDX packages by licenseConcluded and licenseDeclared. Exclude empty and NOASSERTION from resolved licenses. Never count a failed API call as zero.

The graph includes development tools and version ranges, can lag HEAD and can omit transitive edges (especially Gradle and sbt). Published advisory counts cover history, including patched versions, and omit vulnerabilities filed elsewhere. Zero supplies no assurance of safety. Require a resolved target-specific lock, source checksum, binary provenance, advisory range check and review of each embedded asset before distribution.

| Candidate | Integration and platform decision | Specific risk and next check |
|---|---|---|
| Tree-sitter | Optional Windows parser worker | Audit each grammar, generated C and external scanner. Bound malformed input and parser lifetime. |
| GumTree | Compare offline via AST edit fixtures on JVM | Review COPYING.LESSER, THIRD-PARTY-NOTICES, language generators and runtime redistribution separately. |
| Differential, Timely | Isolated Windows Rust benchmark only | Budget retained arrangements, thread count, progress stalls and compaction. Pin mutually compatible crates. |
| egg, egglog | Compare expression rewriting behind a feature | Node growth, unsound rule assumptions and toolchain changes. No FFI in the baseline. |
| Joern | Import a bounded graph slice from a user-managed tool | JVM, frontends and build discovery need separate provenance. Never execute a project build on import. |
| OSV-Scanner, GUAC | Read exported records locally | Go module graph flags spdx/tools-golang v0.5.7 with multiple licenses. Establish which files actually ship. Avoid live lookups and graph services. |
| Wasmtime | Windows-capable evaluation only | Review [security model](https://docs.wasmtime.dev/security.html) and advisories including [GHSA-pjcp-54pf-p75p](https://github.com/bytecodealliance/wasmtime/security/advisories/GHSA-pjcp-54pf-p75p). Measure per-store memory, fuel, epoch interruption, trap containment and host calls. |
| Cedar | Policy evaluation only | Check NOTICE and THIRD_PARTY_LICENSES.txt, [GHSA-86ph-h37m-65gc](https://github.com/cedar-policy/cedar/security/advisories/GHSA-86ph-h37m-65gc) and policy schema compatibility. A permit cannot isolate a process. |
| Z3 | Optional out-of-process solver | Verify Windows DLL provenance, LICENSE.txt and embedded components. Timeout, unknown or inconsistent witness blocks a proof. |
| cargo-fuzz | Separate nightly instrumentation job where supported | Check compiler and libFuzzer compatibility. Replay corpora with stable Rust on Windows. |
| rust-landlock | Linux only, explicitly probe ABI | Header and kernel capability vary. Do not advertise equivalent Windows coverage. |

See [distribution constraints](LICENSE_AUDIT.md), [research decisions](ALGORITHM_RESEARCH.md) and [threats](THREAT_MODEL.md).
