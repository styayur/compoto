# Offline supply-chain projections

The experiment reads caller-provided JSON values. It never downloads advisories, contacts registries, invokes a build, loads a plug-in or resolves an identifier to a file. Use a small authorized export. Synthetic records in the tests are invented. A document edge states only that a source made a claim. No edge can close a finding or confirm exploitability, reachability, deployment, a valid signature or a fix.

| Format key | Extracted relation | Deliberate limit |
|---|---|---|
| spdx23 | [SPDX 2.3 packages](https://spdx.github.io/spdx-spec/v2.3/package-information/) with a name, SPDXID and optional version | Package reference, no inference about the installed artifact or licenses |
| cyclonedx16 | [CycloneDX 1.6](https://cyclonedx.org/docs/1.6/json/) components with a bom-ref and [VEX](https://cyclonedx.org/capabilities/vex/) analysis scoped to a referenced component | Reject unresolved or duplicate component references. A vendor state remains an assertion. |
| osv | [OSV](https://ossf.github.io/osv-schema/) identifier, named ecosystem and package, explicit affected versions | Ranges are counted and left unevaluated. Missing versions do not establish absence. |
| epss | [FIRST EPSS](https://api.first.org/epss/) data array with CVE, date and score | Preserve the supplied decimal, source and date. No recalibration or interpretation as local confidence. Follow [FIRST attribution](https://www.first.org/epss/data). |
| slsa1 | [in-toto Statement v1](https://github.com/in-toto/attestation/blob/main/spec/v1/statement.md) with a [SLSA v1 predicate](https://slsa.dev/spec/v1.2/provenance) and SHA-256 subjects | No DSSE envelope, signature validation, verified build level or command execution |

The local graph uses typed relations as in [GUAC's ontology](https://docs.guac.sh/guac/guac-ontology/). It requires no GUAC service and does not implement the full ontology. Content digests identify JSON projections, not signatures, original file bytes, component identity across documents or an endorsement. The representation describes selected fields only. Unknown fields are ignored, full schema conformance is not claimed, and unsupported document types fail closed. Do not merge subjects solely because they have similar names. Preserve the source document and its applicable license separately.

Each request accepts at most eight tagged documents. Total encoded input is bounded by 16 KiB, with an outer CLI or MCP envelope reducing the available payload. The graph has at most 64 edges. IDs are local to a single document. A source label is caller-supplied. Output is a compact projection. Exact supplied claims, including contradictory ones, can coexist. Producer statements must be investigated independently. The study adds no runtime dependencies.

## 中文摘要

仅处理调用方授权提供的本地 JSON 片段。依赖清单的组件、公告列出的版本、EPSS 评分、VEX 声明和构建材料分别记录。所有关系保留来源，不能直接确认安装、可达性、漏洞存在、构建可信或修复成功。未解析的版本范围单独计数。项目不下载或重新分发第三方数据集。

## Reproduce the synthetic checks

Use Rust 1.100.1 Windows GNU, from the repository root. The two tests check the five supported projections, contradictory VEX claims, unresolved component references, malformed score and date inputs, budget handling, unknown formats and opaque command metadata. The executable emits one JSON value and does no work besides parsing and projecting the provided standard input.

```powershell
cargo test --locked --manifest-path src-tauri/Cargo.toml --example supply
cargo clippy --locked --manifest-path src-tauri/Cargo.toml --example supply -- -D warnings
'[{ "source":"demo", "format":"spdx23", "payload":{"spdxVersion":"SPDX-2.3","packages":[{"SPDXID":"SPDXRef-demo","name":"demo","versionInfo":"1.0"}]}}]' | cargo run --locked --manifest-path src-tauri/Cargo.toml --example supply
```
