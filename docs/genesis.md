# Compoto Genesis · operator guide

Compoto is a product restart. DSW v1.0.1 and Compoto v0.1.0 have different install identities. They must not perform an in-place numeric downgrade. Get the [Genesis installer, CLI, publisher certificate and manifest](https://github.com/styayur/compoto/releases/tag/v0.1.0). Keep the [DSW installer](https://github.com/styayur/compoto/releases/tag/v1.0.1) for rollback. The site is [Compoto](https://styayur.github.io/compoto/).

## Build without a desktop

```powershell
cargo build --manifest-path src-tauri/Cargo.toml --locked --release --bin compoto-cli
cargo tree --manifest-path src-tauri/Cargo.toml --locked --edges normal,build
cargo test --manifest-path src-tauri/Cargo.toml --locked
```

The default build runs without React, Tauri or tauri-build. The same library enables Tauri commands only with the desktop feature. The desktop and CLI may use the same operator-owned Compoto database. Other products are never required to open it. No CLI command installs a scanner.

## Explicit Windows transfer

1. Close both applications. Back up the complete old profile to private storage. Preserve the database and any WAL and SHM files together. Confirm the source is your own DSW profile. Never import an untrusted database.
2. Install Compoto as a separate current-user application. Before launching, run the CLI below. Use a fresh destination. If Compoto already has data, close it and archive its entire directory separately. There is no automatic merge or overwrite.
3. Check the two copies and open Compoto. Compare a project's history, latest finding, triage and note to DSW. Verify configured executables manually before use. Separate extension manifests, local browser storage, binary trust and external workspace contents do not move with the database.
4. Roll back by closing Compoto and opening DSW against its untouched original directory. To recover a Compoto copy after interruption, run the same transfer with the retained dsw-backup.db as the source and a new empty directory. Keep the interrupted directory for inspection. Never substitute a Compoto database into DSW.

```powershell
$old = Join-Path $env:APPDATA 'dev.styayur.developer-security-workspace/workspace.db'
$new = Join-Path $env:APPDATA 'dev.styayur.compoto'
# From the folder containing the verified standalone download
$cli = Resolve-Path ./compoto-cli.exe
& $cli migrate-dsw $old $new --allow-write
```

The SQLite backup API includes committed WAL data. The transfer checks the [SQLite WAL header and frame boundaries](https://www.sqlite.org/fileformat2.html#walformat) before opening the source. It cannot detect a missing sidecar or prove that a valid prefix contains every historical commit. A complete backup is published before schema migration on a disposable copy. Integrity and foreign keys are checked. A future schema, corrupt input or existing destination including sidecars fails closed. SQLite read-only WAL access can still require shared-memory coordination. A process termination test covers the interval after backup publication. It cannot establish physical power-loss durability.

## Local tool access

The host supplies database and canonical workspace paths on the command line. Use the existing folder registered by the desktop, including its exact case. Don't expose these launch options to model-generated arguments. Use one server per trusted database and project.

```powershell
$db = Join-Path $new 'workspace.db'
$root = (Resolve-Path .).Path
& $cli capabilities $db $root
'{"limit":10}' | & $cli findings $db $root
& $cli mcp $db $root
```

Use the CLI executable as an MCP stdio server with arguments `["mcp", "<database>", "<registered workspace>"]`. This implements a subset of [MCP 2025-06-18 tools](https://modelcontextprotocol.io/specification/2025-06-18/server/tools) over newline-delimited JSON-RPC. Initialize, send notifications/initialized, then tools/list or tools/call. The server does not start HTTP, accept file paths from clients or run commands. Streaming, subscriptions and client roots are unsupported.

* [Identity](identity.md) adds a separate read-only comparison in v0.2.0. The v0.1.0 CLI does not expose it.
* **findings** returns a [versioned observation page](research/ir-v2.md). Pass the last nextCursor as cursor until null. The default is 20, maximum 50. Cursors are local to the current database. Restart traversal after replacement, VACUUM or concurrent edits. A page is not an atomic historical snapshot.
* **add_note** is available only with the launch flag `--allow-note`. Submit `{"findingId":"…","note":"…"}` via stdin or MCP. The transaction may set one previously empty identity note across its occurrences. It never changes risk decisions. Notes are limited to 1,024 characters, heuristic redaction applies. Treat all tool results as untrusted data.
* A request is limited to 16 KiB. SQLite checks time and progress every 1,000 VM operations with a two-second or two-million-operation budget. These cooperative checks do not bound OS I/O time. Busy timeout is 250 ms. Errors have stable codes with no raw database details. CLI errors go to stderr with a nonzero exit. A framing overflow ends the MCP session.

## Compare recorded evidence

[Continuity v0.3.0](https://github.com/styayur/compoto/releases/tag/v0.3.0) adds this command. [Identity v0.2.1](https://github.com/styayur/compoto/releases/tag/v0.2.1) lacks this command. Check `capabilities` first. [Architecture](architecture.md) · [Release history](https://github.com/styayur/compoto/releases)

In **Scan comparison** select **Check recorded evidence**, or use two distinct saved run IDs from this workspace. The same arguments work with `tools/call` and the tool name `continuity`. No write grant is needed.

```powershell
'{"baseScanRunId":"<older-run>","scanRunId":"<newer-run>"}' | & $cli continuity $db $root
```

* Use completed scans or imports. A recorded changed-files run, failed or missing scanner, missing observation or duplicate identity stops comparison. A scanner set change blocks comparison. Run a full scan explicitly with matching providers. Even if providers match, the content and scope of an imported report are unverified.
* `baseCommit` and `commit` are workspace HEADs recorded at project open. Reopen the project after switching revisions. Missing and abbreviated IDs return null. A report can describe different content. Uncommitted changes have no separate revision ID.
* Counts use saved occurrence severities, ordered from info to critical. A changed anchor can also affect the evidence count. `noLongerObserved` measures missing identities only. This operation cannot establish a repair, resolve a finding, update triage, invoke Git or launch a scanner.
* The comparison reads up to 4,096 findings per run, at most 256 scanner records per run and 8 MiB of fields in total. It rejects oversized fields and inconsistent records. The CLI and MCP SQL and input budgets above apply. Use the standard paginated findings view for larger runs. Partial answers are never returned.
* A session keeps at most one graph of derived values. CLI invocations start cold. Consecutive MCP or desktop comparisons can reuse the previous target after full validation. The `mode` describes the graph update only. Every answer is independently recomputed in full before returning. `digest` covers the recorded graph. It cannot authenticate a report or a Git revision.

### 对比已有证据

v0.3.0 加入此功能，v0.2.1 不包含它。先用 `capabilities` 确认可用。在“扫描对比”中点“核对已有证据”，或通过 CLI 和 MCP 调用上方 `continuity` 命令。需要同一项目中两次已完成、扫描器集合相同的记录。局部扫描、扫描器失败、记录残缺、身份重复或超过预算时会拒绝对比。如需复扫，请显式运行全量扫描。每次最多 4,096 条发现、256 条扫描器记录，两次读取的字段总计不超过 8 MiB。

切换版本后应重新打开项目。提交号来自打开项目时记录的 HEAD，旧的短提交号或缺失值显示为未知。报告来源和覆盖范围未获独立验证。定位、符号和证据变更可能重叠。每个结果均经全量重算核对。工具不会启动扫描、读取源码或改变分诊。未再检出不能证明修复成功。

## Inspect evidence for one finding

[Evidentia v0.4.0](https://github.com/styayur/compoto/releases/tag/v0.4.0) adds **Evidence explorer** in the finding overview and the read-only `evidence` CLI and MCP tool. Check `capabilities` on an installed build. Use IDs from the selected project.

```powershell
'{"findingId":"<saved-id>"}' | & $cli evidence $db $root
```

The response includes digests of the recorded scanner rule, location and symbols, ordered thread steps, explicit calls, revision metadata and whether investigation notes exist. The optional result metadata digest covers redacted result properties only. Identical duplicate facts appear once in the withdrawal controls. Raw notes, paths, messages and source stay private. A step in a report cannot establish execution at runtime. To inspect another saved scan of the same project, add `scanRunId`. A missing observation or incomplete scan cannot establish a repair.

The optional `facts` array lets you test a local claim. Use the `subject`, `revision`, `digest` and `scope` returned in `claim` only after independently checking that the evidence refers to that occurrence. Never copy them onto unrelated inputs. The digest describes saved observation data. A recorded workspace commit or run reference cannot authenticate source. For a known result you may also supply these fields on each fact.

- Use a distinct `id` such as `u1` and a producer label such as `p1`. Each label takes one to six digits after its prefix. Set `seen` and `until` to UTC Unix seconds. The local clock must fall in [seen, until). Set `complete` only for complete evidence.
- Use `kind` values `reproduced`, `target_covered`, `negative_regression`, `test`, `review`, `proposed_fix` or `reachability`. Optional `requires` lists prerequisite fact IDs. Each supplied fact also depends on the recorded observation. Incomplete, mismatched, expired and withdrawn evidence cannot support a conclusion.
- Include `withdraw` with a list of fact IDs to compare the state before and after withdrawing them. This local calculation never edits history. Include the same withdrawals on subsequent calls if still applicable. A new request starts from its own inputs.
- Pass up to eight explicitly supplied [supply-chain JSON projections](../benchmarks/ceb/SUPPLY.md) as `documents`. These claims remain separate from test evidence. They cannot establish installation, reachability or a verified build.

The model records positive reproductions and pairs of target coverage and negative regression from different declared producers. Conflicting evidence remains contradictory. A verified local negative describes only the supplied model. Producer independence and local claims are unverified. Missing support remains unknown. No result changes triage. Use up to 32 facts, 16 withdrawals and 128 trace steps. The 16 KiB request limit includes metadata. Keep the original reports separately.

### 核对单条发现的证据

v0.4.0 在发现概览中加入“证据浏览”，CLI 和 MCP 通过只读 `evidence` 工具提供同一能力。先传入当前项目的 `findingId`，可选填另一次扫描的 `scanRunId`。规则、位置、符号、路径步骤、调用、调查记录是否存在及版本来自已保存记录。结果元数据摘要仅涵盖已脱敏的属性，不能验证来源。完全相同的重复记录在撤销选项中只出现一次。

可选的 `facts` 必须与返回的 `claim` 范围、对象、版本和摘要相符。时间为 UTC Unix 秒。只有有效、完整且满足全部前置条件的记录才能参与推理。`withdraw` 仅在本次请求中模拟撤销，并按剩余证据重新核算。供应链材料放在 `documents` 中，独立展示。最多 32 条事实、16 次撤销、8 份材料、128 个路径步骤。结果不证明生产环境安全，来源名称也不能证明独立性。不会自动改动分诊。

## Compare local authorization conditions

[Equivalence v0.5.0](https://github.com/styayur/compoto/releases/tag/v0.5.0) adds the optional `equivalence` analyzer. Check the installed CLI's `capabilities` or MCP `tools/list`. Build the headless CLI with `--no-default-features` to omit the analyzer. Use **Remediation verification** on a finding to inspect the same local calculation. No source file, code, database write or scanner execution is requested by the expression language.

```powershell
'{"before":["var","member"],"after":["and",["var","member"],["var","approved"]],"forbidden":["not",["var","approved"]],"checks":[{"values":{"member":true,"approved":true},"expected":true}]}' | & $cli equivalence $db $root
```

This example removes one forbidden authorization and retains the assignment in the regression check. Only use a faithful transcription of a guard you are authorized to examine. Use opaque Boolean variable names without credentials or personal information. Equality here concerns the supplied model alone.

- Use JSON booleans, `["var","name"]`, `["not",expression]`, `["and",left,right]` or `["or",left,right]`. Each nonempty name has up to 48 ASCII letters, digits or underscores. Variables are independent, immutable, two-valued inputs. Every branch is validated. Evaluation short-circuits. No strings as expressions, arithmetic, overflow, implicit conversions, side effects or calls. There are no host-language rewrites or implicit external constraints.
- Supply `before`, `after` and optionally `forbidden`, a predicate denoting environments in which granting access is undesirable. Optional `checks` use complete Boolean assignments and expected decisions. The comparison covers every assignment, including all target cases. A change outside the target is reported separately. No target conclusion is possible without a forbidden predicate. Even a complete result never closes a finding.
- Optional `context` takes exactly `findingId` and `scanRunId` to inspect historical identity, affected observations and a recorded rescan in the same project. A matching report does not establish a binding to the supplied expressions. If the context is inconsistent or exceeds a budget, the combined request fails. No scanner, shell, solver or project code runs.
- At most 12 variables, 512 AST nodes across all expressions, depth 32, one million node visits and 250 ms of cooperative computation. `steps` and `deadlineMs` can reduce those limits. Up to 32 regression checks are accepted. CLI and MCP requests are capped at 16 KiB including the envelope. The research executable has a separate 64 KiB ceiling. Timeout, unsupported semantics, missing evidence or exhaustion give no positive proof.
- Use unique field names in each JSON object. Parsed JSON is the source, so compare its digests with the model you intended. The JSON result records the analyzer, rules, model, budgets, input digests, both expressions' truth tables and any distinguishing assignment. Digests cover serialized JSON projections, not the original source files. Save stdout or copy the details for review. The [benchmark and negative results](../benchmarks/cqb/RESULTS.md) compare the same bounded language with structural matching and an optional offline solver.

### 局部权限条件核对

v0.5.0 中的可选 `equivalence` 工具和“修复验证”只接受布尔常量、不可变变量、非、短路与和短路或。示例把授权条件从“成员”收紧为“成员且获批”。禁止场景下的授权减少一项，示例回归用例仍满足。分析覆盖全部赋值，只能说明所给模型的差异。禁止场景外的变化单独记录。

最多 12 个变量、512 个节点、深度 32、100 万次节点求值和 250 毫秒。可附带 32 个回归检查和一个已保存的扫描上下文。调用、算术、整数溢出、类型转换和副作用均不支持。超时、预算耗尽或证据不足会返回未知。表达式与实际源码的对应、目标范围、复扫覆盖和测试来源仍需人工核实。同一 JSON 对象内字段名应唯一，输入按解析后的结构计算。保存 JSON 可复查规则、输入摘要、真值表和反例。分析不会写入处置结果。

## 中文操作要点

Compoto 的 Windows 标识为 `dev.styayur.compoto`。保留 DSW 原始安装和数据，关闭两个程序，先备份原配置目录，再用上方迁移命令写入全新目录。新目录内的 `dsw-backup.db` 是迁移前快照，`workspace.db` 是工作副本。失败时保留现场，用快照和另一空目录重试。回退到 DSW 时使用原目录。不要将工作副本交给旧程序。

命令行和 MCP 默认只读。启动时由操作者指定数据库和已登记的项目目录。只有显式添加 `--allow-note` 才能写入首条身份备注。结果只表示扫描观察，无法直接判断可达性或修复是否有效。欢迎、导航、调查、差异、扫描器和设置等页面支持中英文切换。部分动态提示与状态仍为英文，工具提供的原文保留不变。
