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

## 中文操作要点

Compoto 的 Windows 标识为 `dev.styayur.compoto`。保留 DSW 原始安装和数据，关闭两个程序，先备份原配置目录，再用上方迁移命令写入全新目录。新目录内的 `dsw-backup.db` 是迁移前快照，`workspace.db` 是工作副本。失败时保留现场，用快照和另一空目录重试。回退到 DSW 时使用原目录。不要将工作副本交给旧程序。

命令行和 MCP 默认只读。启动时由操作者指定数据库和已登记的项目目录。只有显式添加 `--allow-note` 才能写入首条身份备注。结果只表示扫描观察，无法直接判断可达性或修复是否有效。欢迎、导航、调查、差异、扫描器和设置等页面支持中英文切换。部分动态提示与状态仍为英文，工具提供的原文保留不变。
