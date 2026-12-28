# Compoto

**Local-first security computation and evidence reasoning.** · [项目官网](https://styayur.github.io/compoto/) · [English](README.md)

用 Compoto 在本机调查 SARIF 发现，追踪代码路径，比较历史扫描，检查一条证据撤销后哪些结论仍有依据。桌面应用、命令行和 MCP 共用 Rust 内核。无需账户或云端服务。

**[Compoto v0.5.0 · Equivalence](https://github.com/styayur/compoto/releases/tag/v0.5.0)** · [Windows x64 与 CLI](https://github.com/styayur/compoto/releases/latest) · [校验与签名](docs/release.md) · [第三方声明](THIRD_PARTY_NOTICES.txt)

在发现详情打开**修复验证**，载入合成示例并对比条件。将“成员即可访问”改成“成员且已获批”后，只有未获批的成员失去访问权限。[交互示例](https://styayur.github.io/compoto/#rules)演示了全部四种组合。结论仅适用于提供的布尔模型，无法据此确认实际修复。

[迁移、CLI 与 MCP](docs/genesis.md) · [架构](docs/architecture.md) · [演示教程](docs/demo-workspace.md) · [发行历史](https://github.com/styayur/compoto/releases) · [讨论](https://github.com/styayur/compoto/discussions)

| 调查任务 | 使用范围 | 基准与验收 |
|---|---|---|
| [核对权限条件](docs/genesis.md#compare-local-authorization-conditions) | 最多 12 个布尔变量，超时保留未知 | [CQB](benchmarks/cqb/RESULTS.md) · [Windows](docs/research/equivalence-performance.md) · [核验](https://github.com/styayur/compoto/issues/92) |
| [检查证据](docs/genesis.md#inspect-evidence-for-one-finding) | 追溯来源，预览撤销影响 | [CEB](benchmarks/ceb/RESULTS.md) · [Windows](docs/research/evidentia-performance.md) · [核验](https://github.com/styayur/compoto/issues/89) |
| [比较扫描](docs/genesis.md#compare-recorded-evidence) | 对照已保存的记录，未检出仍需复核 | [CCB](benchmarks/ccb/RESULTS.md) · [Windows](docs/research/continuity-performance.md) · [核验](https://github.com/styayur/compoto/issues/81) |
| [追踪身份](docs/identity.md) | 只读候选关联不转移风险接受状态 | [CIB](benchmarks/cib/RESULTS.md) · [Windows](docs/research/identity-performance.md) · [核验](https://github.com/styayur/compoto/issues/77) |

**从 DSW 迁移**　Compoto 自 [Genesis](https://github.com/styayur/compoto/releases/tag/v0.1.0) 重新编号，和 [Developer Security Workspace v1.0.1](https://github.com/styayur/compoto/releases/tag/v1.0.1) 独立安装。请在首次启动 Compoto 前备份并[显式迁移数据库](docs/genesis.md#explicit-windows-transfer)。从旧版 Compoto 升级前也请备份。

[历史 Windows 界面](docs/assets/desktop-trace-v1.png) · [截图来源](docs/assets/README.md) · [Alpha 成熟度评估](https://github.com/styayur/styayur/blob/main/portfolio/maturity.json)。截图来自 DSW 的内置合成工作区。GitHub 正式版已通过受控环境下的安装、升级和恢复验收，仍需长期实际使用验证。

<details>
<summary>历史版本与研究</summary>

[Identity](https://github.com/styayur/compoto/releases/tag/v0.2.0) · [v0.2.1](https://github.com/styayur/compoto/releases/tag/v0.2.1) · [Continuity](https://github.com/styayur/compoto/releases/tag/v0.3.0) · [Evidentia](https://github.com/styayur/compoto/releases/tag/v0.4.0) · [基线](BASELINE.md) · [研究](ALGORITHM_RESEARCH.md) · [Genesis 实测](docs/research/genesis-performance.md) · [核验](https://github.com/styayur/compoto/issues/74)

v0.2.1 包含 opener 补丁、许可文本和构建来源证明。

</details>

## 安装

从 [Releases](https://github.com/styayur/compoto/releases) 下载 Windows x64 NSIS 安装器、校验和及公开证书。需要 Windows 10/11 和 WebView2。Compoto 使用自签名 Authenticode，不提供公有 CA 信任、时间戳或消除 SmartScreen 的保证；不要自动导入根证书。按[签名与校验说明](docs/release.md)核验下载。

[Genesis 性能实测](docs/research/genesis-performance.md) · [Identity 性能实测](docs/research/identity-performance.md)

## 第一次调查

选择 **Try Demo Workspace**，无需安装扫描器即可打开两次合成扫描。选择 **SQL data flow**，在 **Trace** 中逐步跟踪并查看 **Fix**，然后在 **Scan history** 对比结果。参见[演示教程](docs/demo-workspace.md)。

1. 打开仓库或导入 SARIF 2.1.0；在 SQLite 分页发现列表中筛选。
2. 用 Monaco 打开发现，选择数据流路径并逐步查看 source / propagation / sink，以及规则、CWE、修复建议和脱敏原始证据。
3. 对比扫描的 New / Existing / Fixed / Reopened / Changed，检查 Native / Exact / Context / Relocated 匹配依据。
4. 在稳定发现身份上保存 triage 和备注，以便重新扫描后沿用。

Security IR v1 统一来源与规范化；歧义身份不会强行合并。SQLite 事务迁移保留预览版项目、历史及 triage；100 条 UI 分页、有界 IPC 和延迟原始结果读取限制交互负担。

## 扫描器范围

扫描器二进制须另行安装，Compoto 不会静默下载或打包它们。

| 输入 | 支持方式与边界 |
| --- | --- |
| Semgrep | 原生 SARIF；关闭 metrics，规则/配置由用户选择 |
| Trivy | 原生 SARIF；依赖、秘密、配置、容器及许可信息 |
| TruffleHog | 可信 JSON 适配器，移除原始候选值；验证行为取决于扫描器设置 |
| Bandit | SARIF / 可信 JSON 适配器，保留规则、严重性、置信度与 CWE |
| Gitleaks 扩展 | 需显式审批的已审查离线只读 profile；原生 SARIF |
| CodeQL 等 | 导入 SARIF；CodeQL 运行时由用户提供，不捆绑完整数据库分析 |

见[扫描器详情与历史验证版本](docs/scanner-providers.md)和[扩展安全边界](docs/extension-model.md)。权限声明不等于能隔离恶意原生二进制的操作系统沙箱。

## 架构、安全与限制

```text
Scanner / SARIF → normalize + redact → Security IR v1
                                    → layered matcher → identity + occurrence
                                    → SQLite → paginated inbox → Monaco / trace / triage
```

React/TypeScript、Monaco、Tauri 2、Rust 与本地 SQLite，无 localhost 后端、数据库服务或 AI 匹配。源码读取限制在规范工作区；扫描器使用 executable + argv，限制日志、时间并支持取消。持久化及 UI 事件前脱敏；上下文指纹只保存哈希。Compoto 无账号、遥测或云存储，外部扫描器可能有自己的联网、数据库和凭据验证行为，见[安全模型](docs/security-model.md)。

- SARIF 导入使用可取消的磁盘暂存；输入上限 1 GiB、单结果/值 2 MiB、元数据 8 MiB。扫描器机器输出上限 128 MiB，完整 Raw 查看上限 8 MiB。
- 歧义重复项不匹配；v1 不跨不同规则或冲突符号匹配。
- 扩展执行目前只支持已审查的 Gitleaks profile，任意命令/自定义转换器关闭。
- [v0.5.0 的三轮实测](docs/research/equivalence-performance.md)在同一台 Windows x64 电脑上运行，每轮两次导入 10 万条合成结果并对比。总耗时中位数为 154.386 秒，峰值工作集中位数为 61.01 MiB。Rust 调试测试进程限额为 512 MiB，不含 WebView2 和扫描器。[历史 1.32 GiB 数据](docs/performance.md)来自早期整份文档导入器。
- Windows 以外的应用打包、完整 CodeQL 分析及公有 CA 签名不在当前交付中。

## 源码开发与测试

使用 CI 对应的 Node.js 22、pnpm 12.10.0、stable Rust。Windows 原生开发还需 C++ Build Tools 和 WebView2。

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

Windows 桌面测试还使用 `--features desktop`。`pnpm tauri build` 生成安装器；已有 [GNU 构建脚本](scripts/build-windows-gnu.ps1)需要预装 GNU/MinGW。现有 CI 在 Ubuntu / Windows 检查前端及 Rust，Windows 另检查 desktop feature；发布与扫描器集成有独立工作流，见[操作说明](docs/release.md)。

生成合成性能输入：`node scripts/generate-large-sarif.mjs 50000 work/large-50000.sarif`。测量仅代表记录的环境，见[性能与限制](docs/performance.md)。

## 贡献与支持

见[贡献指南](CONTRIBUTING.md)。PR 运行适用检查并说明未验证范围；[Issues](https://github.com/styayur/compoto/issues)用于脱敏复现，[Discussions](https://github.com/styayur/compoto/discussions)用于设计讨论。不要提交真实发现、源码快照或凭据。漏洞必须按 [SECURITY.md](SECURITY.md) 私下报告。维护者按精确版本 Tag 发布，不由贡献者自行发版。

## 许可证

应用源码为 [AGPL-3.0-only](LICENSE)。扫描器独立安装且保留原许可；见 [NOTICE](NOTICE.md)、[第三方许可](THIRD_PARTY_LICENSES.md)与[许可边界](docs/licensing.md)。项目不隶属任何扫描器厂商，也未获其背书。
