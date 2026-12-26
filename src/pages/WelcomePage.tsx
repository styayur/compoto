import mark from "../compoto.svg";
import { LanguageSwitch, useText } from "../lib/locale";
import { version as appVersion } from "../../package.json";
import { useSarifImport } from "../lib/useSarifImport";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { ArrowRight, FileSearch, FolderOpen, CodeXml, LockKeyhole, Play } from "lucide-react";
import { useNavigate } from "react-router-dom";
import { api, isDesktopRuntime, pickDirectory } from "../lib/api";
import { formatTimestamp } from "../lib/utils";
import { useAppStore } from "../stores/app";
import { Badge, Button, EmptyState, ErrorState, Panel, Spinner, Tooltip } from "../components/ui";

export function WelcomePage() {
  const navigate = useNavigate();
  const queryClient = useQueryClient();
  const setActiveProject = useAppStore((state) => state.setActiveProject);
  const recent = useQuery({ queryKey: ["recent-projects"], queryFn: () => api.recentProjects(12), enabled: isDesktopRuntime() });
  const selectProject = async (projectId: string) => { setActiveProject(projectId); navigate("/workspace/" + projectId + "/overview"); };
  const openProject = useMutation({
    mutationFn: async () => { const path = await pickDirectory(); if (!path) return null; return api.openProject(path); },
    onSuccess: async (project) => { if (!project) return; await queryClient.invalidateQueries({ queryKey: ["recent-projects"] }); await selectProject(project.id); },
  });
  const demo = useMutation({ mutationFn: () => api.openDemoWorkspace(), onSuccess: async (result) => { await queryClient.invalidateQueries({ queryKey: ["recent-projects"] }); setActiveProject(result.scanRun.projectId); navigate("/workspace/" + result.scanRun.projectId + "/findings"); } });
  const importSarif = useSarifImport(async (result) => { await queryClient.invalidateQueries({ queryKey: ["recent-projects"] }); await selectProject(result.scanRun.projectId); });
  const busy = openProject.isPending || demo.isPending || importSarif.isPending;
  const error = openProject.error || demo.error || importSarif.error;
  const t = useText();
  return <div className="welcome-page">
    <div className="welcome-glow" />
    <header className="welcome-header">
      <div className="brand-lockup">
        <img width="42" height="42" alt="" src={mark} />
        <div><strong>Compoto</strong><span>{t("Local-first security computation and evidence reasoning.", "本地优先的安全计算与证据推理")}</span></div>
      </div>
      <div className="brand-lockup"><LanguageSwitch /><Badge tone="accent">Genesis · v{appVersion}</Badge></div>
    </header>
    <section className="welcome-hero">
      <div className="welcome-copy">
        <span className="eyebrow">{t("Security investigation", "安全调查")}</span>
        <h1>{t("Trace a finding back to its source.", "从发现追溯到源码")}</h1>
        <p>{t("Open a local repository or SARIF report. Follow a path through the code, compare scans and record what you verified.", "打开本地仓库或 SARIF 报告，沿代码路径追踪证据，对比历史扫描，并记录核实结果。")}</p>
        <div className="welcome-actions">
          <Button variant="primary" onClick={() => openProject.mutate()} disabled={busy}><FolderOpen size={16} />{t("Open repository","打开仓库")}</Button>
          <Button onClick={() => demo.mutate()} disabled={busy}><Play size={16} />{t("Try Demo Workspace","体验示例工作区")}</Button>
          <Button onClick={() => importSarif.mutate()} disabled={busy}><FileSearch size={16} />{t("Import SARIF","导入 SARIF")}</Button>
        </div>
        {importSarif.progress && <div role="status">
          {importSarif.progress.phase} · {importSarif.progress.processed.toLocaleString()}{importSarif.progress.total !== undefined ? " / " + importSarif.progress.total.toLocaleString() : ""}
          <Button onClick={() => void importSarif.cancel()} disabled={importSarif.cancelling}>
            {importSarif.cancelling ? t("Cancelling…","正在取消…") : t("Cancel import","取消导入")}
          </Button>
        </div>}
        {busy ? <Spinner label={t("Preparing workspace…","正在准备工作区…")} /> : null}
        {error ? <ErrorState error={error} /> : null}
        {!isDesktopRuntime() ? <div className="runtime-warning">{t("Open the desktop application to use local files and scanners.", "请在桌面应用内访问本地文件及扫描器。")}</div> : null}
      </div>
      <div className="welcome-principles">
        <div><LockKeyhole size={17}/><strong>{t("Local storage","本地存储")}</strong><span>{t("Compoto keeps your findings on this device.","Compoto 将调查记录保存在本机。")}</span></div>
        <div><FileSearch size={17}/><strong>{t("Optional scanners","可选扫描器")}</strong><span>{t("External tools have their own network settings.","外部工具有各自的联网设置。")}</span></div>
        <div><CodeXml size={17}/><strong>{t("Open source","开放源代码")}</strong><span>AGPL-3.0-only</span></div>
      </div>
    </section>
    <Panel className="recent-panel">
      <div className="panel-header"><div><h2>{t("Recent workspaces","最近的工作区")}</h2><p>{t("Stored in the local database.","保存在本地数据库中。")}</p></div></div>
      {!isDesktopRuntime() ? <EmptyState title={t("Desktop runtime required","需要桌面环境")} description={t("Open Compoto to access your local projects.","请启动 Compoto 访问本地项目。")} />
        : recent.isLoading ? <Spinner /> : recent.error ? <ErrorState error={recent.error} /> : recent.data?.length ?
        <div className="recent-list">{recent.data.map((project) => <Tooltip key={project.id} content={project.path} side="top">
          <button className="recent-item" onClick={() => selectProject(project.id)}>
            <span className="recent-icon"><FolderOpen size={16}/></span>
            <span className="recent-main"><strong>{project.name}</strong><small>{project.path}</small></span>
            <span className="recent-meta">{project.primaryLanguage}<small>{formatTimestamp(project.lastOpenedAt)}</small></span>
            <ArrowRight size={15} />
          </button>
        </Tooltip>)}</div>
        : <EmptyState icon={<FolderOpen size={23}/>} title={t("No recent workspaces","暂无工作区")} description={t("Open a repository or try the two sample scans.","打开仓库或尝试对比两次示例扫描。")} />}
    </Panel>
    <p className="welcome-disclaimer">{t("A missing finding alone cannot confirm a fix. Check scan coverage and verify the affected behavior.","单凭扫描结果中未出现某条发现，无法确认修复。请检查扫描范围并验证受影响行为。")}</p>
  </div>;
}
