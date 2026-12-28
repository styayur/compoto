# Compoto v0.5.0 · Equivalence

Use **Remediation verification** on a finding or the read-only `equivalence` tool through the CLI or MCP. Compare two pure Boolean permission checks. Inspect a distinguishing assignment, changes outside the target, regression results and the recorded scan context. The headless CLI can omit this module with `--no-default-features`.

Only Boolean constants, immutable variables, negation and short-circuit conjunction and disjunction are supported. The limits include 12 variables, 512 nodes, depth 32, one million node visits and a 250 ms cooperative deadline. A timeout, an unsupported operation or incomplete evidence cannot prove equivalence. Results describe a user-supplied model. They cannot prove that the deployed code is safe or that a finding may be closed.

[Operator guide](https://github.com/styayur/compoto/blob/v0.5.0/docs/genesis.md#compare-local-authorization-conditions) · [CQB benchmark](https://github.com/styayur/compoto/blob/v0.5.0/benchmarks/cqb/RESULTS.md) · [Architecture](https://github.com/styayur/compoto/blob/v0.5.0/docs/architecture.md)

Back up the database before upgrading Evidentia v0.4.0. Compoto keeps the installation ID and schema 2. DSW requires explicit migration. Verify the checksums, GitHub provenance and pinned self-signed Authenticode certificate. The certificate has no public CA trust or timestamp. Keep LICENSE and THIRD_PARTY_NOTICES.txt with the CLI. [Corresponding source](https://github.com/styayur/compoto/tree/v0.5.0) · [Release verification](https://github.com/styayur/compoto/blob/v0.5.0/docs/release.md)

## 中文

在发现详情打开“修复验证”，或用 CLI 和 MCP 的只读 `equivalence` 工具比较两个布尔权限条件。可核对反例、目标外的行为变化、回归检查及历史扫描。仅支持布尔常量、不可变变量、非、短路与和短路或。最多 12 个变量。资源不足、超时或语义不支持时保留未知。结论仅适用于输入的模型，不能证明运行中的代码已修复。 升级前请备份数据库，核验校验和、构建来源和自签名证书。该证书无公开 CA 信任和时间戳。请随独立 CLI 保留许可证与第三方声明。

# Compoto v0.4.0 · Evidentia

Open **Evidence explorer** on a finding or use the read-only `evidence` tool through the CLI and MCP. Inspect recorded origins and call steps. Withdraw a fact in the preview to check which conclusions lose support. The saved investigation stays unchanged.

Expired or incomplete facts cannot support a conclusion. Conflicts remain visible. A local negative only concerns the supplied claim. The tool cannot authenticate the producer, independently confirm a repair or close a finding. Optional supply-chain documents are local projections.

[Operator guide](https://github.com/styayur/compoto/blob/v0.4.0/docs/genesis.md#inspect-evidence-for-one-finding) · [CEB benchmark](https://github.com/styayur/compoto/blob/v0.4.0/benchmarks/ceb/RESULTS.md) · [Architecture](https://github.com/styayur/compoto/blob/v0.4.0/docs/architecture.md)

Back up the database before upgrading Continuity v0.3.0. Compoto keeps the installation ID and schema 2. DSW requires explicit migration. Verify the checksums, GitHub provenance and pinned self-signed Authenticode certificate. The certificate has no public CA trust or timestamp. Keep LICENSE and THIRD_PARTY_NOTICES.txt with the CLI. [Corresponding source](https://github.com/styayur/compoto/tree/v0.4.0) · [Release verification](https://github.com/styayur/compoto/blob/v0.4.0/docs/release.md)

## 中文

在发现详情打开“证据浏览”，或用 CLI 和 MCP 的只读 `evidence` 工具查看来源和调用步骤。可预览撤销事实后的结论，不改动历史。过期或缺失的证据不能证明安全。供应链材料仅按本机输入解析，来源和独立性仍需核实。 升级前请备份数据库，核验校验和、构建来源和自签名证书。该证书无公开 CA 信任和时间戳。请随独立 CLI 保留许可证与第三方声明。

# Compoto v0.3.0 · Continuity

In **Scan comparison**, choose **Check recorded evidence**. The read-only `continuity` tool exposes the same comparison through the CLI and MCP. It compares recorded rule, file, symbol and evidence changes for shared findings and counts new and missing observations. A separate full computation must match before it returns a result.

Use completed runs with matching scanner IDs. Imported report coverage and origin remain unverified. Git revisions refer to the workspace at open time. A missing observation cannot close a finding. This computation neither starts nor accelerates external scanners. Limits include 4,096 findings per run, 8 MiB of input fields and cooperative time and SQL budgets.

[Operator guide](https://github.com/styayur/compoto/blob/v0.3.0/docs/genesis.md#compare-recorded-evidence) · [Continuity Benchmark](https://github.com/styayur/compoto/blob/v0.3.0/benchmarks/ccb/RESULTS.md) · [Architecture](https://github.com/styayur/compoto/blob/v0.3.0/docs/architecture.md)

Back up the database before upgrading Identity v0.2.1. The installation ID and schema 2 are unchanged. DSW still requires explicit migration. Verify SHA-256 and the pinned self-signed Authenticode certificate. There is no public CA trust. Keep LICENSE and THIRD_PARTY_NOTICES.txt with the CLI. [Corresponding source](https://github.com/styayur/compoto/tree/v0.3.0) · [Release provenance](https://github.com/styayur/compoto/blob/v0.3.0/docs/release.md)

## 中文

在“扫描对比”中点“核对已有证据”，或使用 CLI 和 MCP 的只读 `continuity` 工具。两次扫描须已完成且扫描器集合一致。每次最多 4,096 条发现，读取字段合计不超过 8 MiB。仅返回通过全量重算核对的结果。工作区提交号不能证明报告来源，未再检出不能证明问题已修复。此功能不会启动外部扫描器。升级前请备份数据库，核对 SHA-256 与自签名证书。该证书不具备公开 CA 信任。请核验构建来源并随独立 CLI 保留许可证及第三方声明。

# Compoto v0.2.1

This patch updates the desktop opener dependency path for RUSTSEC-2026-0724 and includes license texts, attribution and change notices under `licenses/`. Windows users should back up their existing workspaces before upgrading from v0.2.0. No schema change. The publisher remains self-signed with no public CA trust or timestamp.

[Corresponding source, patches and build configuration](https://github.com/styayur/compoto/tree/v0.2.1) · [Build and signature checks](https://github.com/styayur/compoto/blob/v0.2.1/docs/release.md) · [Notices](https://github.com/styayur/compoto/blob/v0.2.1/THIRD_PARTY_NOTICES.txt). Keep LICENSE and THIRD_PARTY_NOTICES.txt with the standalone CLI. Verify SHA256SUMS.txt and GitHub provenance before use.

此补丁更新桌面 opener 依赖链，安装目录下的 licenses 包含原始许可、署名和补丁说明。请先备份，再从 v0.2.0 升级。数据库结构不变。签名沿用自签名证书，无公开 CA 信任和时间戳。单独使用 CLI 时请保留随附的许可和第三方声明。

## Previous releases

# Compoto v0.2.0 · Identity

Open **Identity history** in a finding overview or call the new read-only CLI and MCP tool `identity` with a recorded finding and scan run in the selected workspace. A candidate can explain a move, a rename or simple formatting changes. Comparing observations cannot transfer notes, accepted risk or closure. Only an identical stored occurrence is verified.

[Operator guide](https://github.com/styayur/compoto/blob/v0.2.0/docs/identity.md) · [CIB protocol and results](https://github.com/styayur/compoto/blob/v0.2.0/benchmarks/cib/RESULTS.md)

The frozen study recovered 151 of 171 justified links with zero false proposals in 388 comparisons. The 20 missed links lost both the path and symbol. All measured improvement came from synthetic cases. No improvement was observed on the 28 project-history comparisons. The study cannot establish accuracy on arbitrary repositories.

Back up the existing database before upgrading Genesis. Identity retains the Compoto installation ID and schema 2. Earlier observations may lack source evidence. DSW remains separate and requires the explicit [migration path](https://github.com/styayur/compoto/blob/v0.2.0/docs/genesis.md). Verify the checksum list and pinned self-signed publisher. The certificate carries no public CA trust.

## 中文说明

可从发现详情中的“身份历史”或只读 CLI 和 MCP 工具比较记录。跨扫描只提出候选，不自动转移风险接受状态或备注。冻结样例中命中 151 条有效关联，漏报 20 条。全部提升来自合成样例，历史依赖样例未显示提升。请先备份现有数据。旧版 DSW 仍须显式迁移。发行文件使用自签名证书，不具备公开 CA 信任。

# Compoto v0.1.0 · Genesis

Compoto begins a new product series. DSW v1.0.1 and all earlier tags remain available. Windows installs Compoto separately under dev.styayur.compoto. Follow the [explicit backup and migration instructions](https://github.com/styayur/compoto/blob/main/docs/genesis.md) before the first launch. Never point DSW at a migrated database.

The desktop retains Security IR v1 and SARIF investigation. The standalone CLI provides a scoped IR v2 observation page over local JSON and MCP stdio. Access defaults to read-only. A recorded observation does not prove reachability or a successful repair.

Verify Windows files against the checksum manifest and pinned DSW publisher certificate. The certificate is self-signed and carries no public CA trust. No additional scanner or hosted service is required.

## Historical DSW notes

# Developer Security Workspace v1.0.1

This release hardens scan lifecycle correctness. A project can now have only one active scanner run, progress and completion events are scoped to the active project and run, Changed Files mode passes explicit changed paths to each scanner, and SARIF export emits only current non-fixed findings. ScannerRun history records the real detected scanner version for each run.

The database schema is unchanged from v1.0.0, so this is a drop-in upgrade. Existing findings, triage notes, and scan history remain in place. The Windows installer and SHA256SUMS are produced by the same signed Windows release workflow.

## v1.0.0 baseline

This update introduces Security IR v1, identity-based triage, explainable layered matching, Changed/Reopened comparisons and thread-aware trace navigation. Findings are queried in bounded SQLite pages and raw results load by artifact reference. The synthetic tutorial includes two scans, fixes, cross-file traces, secrets, dependencies and IaC.

Existing Preview databases migrate transactionally to schema 2; projects, occurrences and notes are preserved. Ambiguous legacy collisions are kept separate. Keep a backup before upgrading important local databases; do not downgrade a migrated database to an older Preview.

Declarative runtime v1 executes only the reviewed Gitleaks profile after the user approves the manifest and installed binary. It is not a sandbox for malicious native executables. Other manifests remain metadata. No scanner, CodeQL engine, account system or telemetry is bundled.

SARIF import now streams through bounded disk-backed staging with progress and cancellation. A 100,000-result double import/diff passes a hard 512 MiB process-memory limit.

Windows MSVC installers use a self-signed Authenticode certificate. This verifies integrity against the included public certificate, but does not provide public-CA publisher trust or remove SmartScreen. The certificate is not automatically trusted and signatures are not timestamped. Release artifacts include the public certificate and SHA256SUMS. See [release operations](docs/release.md) and [known limits](docs/performance.md).
