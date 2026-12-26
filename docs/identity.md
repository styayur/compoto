# Compoto Identity · compare observed findings

[English](#read-a-result) · [简体中文](#中文说明) · [CIB results and replay](../benchmarks/cib/RESULTS.md) · [DSW migration](genesis.md)

## Read a result

In the finding overview, open **Identity history**. Choose one of the other recent scans for the same project. Compare a finding from either direction. The panel explains the evidence and links a single candidate when available. It runs only on demand. Neither the panel nor its API changes notes, triage, closure or risk acceptance.

| Result | Meaning |
|---|---|
| Verified | The requested run contains the very same stored occurrence. No cross-run pair is verified by this algorithm. |
| Candidate | A unique observation has the same origin, compatible source evidence and an independent path, symbol or scanner identifier. Review the source before acting. |
| Ambiguous | More than one candidate fits. Input order cannot break ties. |
| Conflict | Evidence such as a different expression or conflicting scanner ID contradicts the proposed relationship. |
| Unknown | There is insufficient comparable evidence. This includes incomplete or changed-files scans, missing anchors, missing source, no matches and truncated comparisons. Absence alone cannot establish remediation. |

Source reads use the existing authorized workspace path and 2 MiB source limit during normalization. The comparison itself never reads files. A normalized snapshot stores only a digest and format in the optional site field. Literal lines are trimmed and limited to 4,096 bytes. A complete two-identifier Boolean guard with **&&** or **||** also tolerates whitespace and one outer parenthesis pair. Order, operator and identifiers are preserved. This is syntactic matching. It cannot establish program equivalence, authenticity, reachability, exploitability or a successful fix. A scanner version change does not veto a proposal. A different scanner or rule is outside the comparison group.

An independently recorded source version is needed for each observation. Importing two historical reports against today's checkout can misrepresent earlier code. Preserve the correct authorized checkout when importing each version. Existing Genesis observations without site evidence are not silently reinterpreted. The same schema 2 database can be read. Keep a separate backup before upgrading. The legacy exact lifecycle checks additionally require equality of the optional site record. Missing or changed evidence on one side can start a new triage scope. Existing notes remain attached to their previous records.

## CLI and MCP

Use the operator-selected database and workspace. Finding IDs and run IDs come from the paged findings API. The tool returns a read-only explanation, never the underlying source, paths, notes or executable instructions. The example placeholders must be replaced by recorded IDs.

```powershell
$database = Join-Path $env:APPDATA 'dev.styayur.compoto/workspace.db'
$root = 'C:\work\example'
'{"limit":20}' | compoto-cli findings $database $root
'{"findingId":"observation-id","scanRunId":"comparison-run"}' | compoto-cli identity $database $root
compoto-cli mcp $database $root
```

MCP exposes the same `identity` tool after initialization. Only `findingId` and `scanRunId` are accepted. Missing or out-of-project records are unavailable even with note permission. Each ID is at most 128 UTF-8 bytes. The comparison reads a transactionally consistent scan, up to 4,096 candidates with one overflow sentinel, 16 KiB per candidate JSON and 8 MiB of decoded field data in total. It shares the 2 million SQLite instruction and two-second progress limits. Resource, scope and record failures return structured errors. Lookup results carry the algorithm name, version, both run identifiers, evidence reasons, examined count, optional linked observation ID and `inheritDisposition: false`.

## 中文说明

在发现详情的概览中展开“身份历史”，选择同一项目的另一次扫描。工具只在请求时工作，既不联网，也不重读源码。它会解释匹配依据，并在有唯一候选时提供跳转链接。比较不会改动备注、分诊或风险接受状态。扫描结果没有再次出现，不能作为修复完成的依据。

只有同一条数据库记录可以显示为已验证。跨扫描结果最多为候选。多个候选、证据冲突、局部扫描、缺少对应版本源码或超出预算时，系统拒绝自动选择。导入历史报告前，应准备与报告对应的已授权源码版本。旧数据库中没有源码行证据的记录不会被自动补写。升级前请备份数据库，保留旧版本的项目历史和分诊。

命令行与 MCP 共用 `identity`，请求仅包含发现 ID 和对照扫描 ID。候选比较需要同一扫描器和规则、相符的源码行证据，以及相同路径、符号或原生标识中的至少一项。两个标识符构成的简单布尔条件允许空白和外层括号变化。此功能不验证任意程序的语义等价性。CIB 中同时改变路径和符号又缺少原生标识的 20 条有效关联全部漏报，历史依赖样例未显示相对提升。
