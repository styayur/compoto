import { GuardReview } from "./GuardReview";
import { EvidenceExplorer } from "./EvidenceExplorer";
import { IdentityHistory } from "./IdentityHistory";
import { useText } from "../lib/locale";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import "../lib/monaco";
import { ArrowLeft, ArrowRight, Check, Copy, FileCode2, FolderOpen, Info, ListTree, ScrollText, ShieldAlert, Sparkles, Wrench, XCircle } from "lucide-react";
import { useEffect, useState } from "react";
import { Link, useNavigate, useOutletContext, useParams } from "react-router-dom";
import { Group, Panel, Separator, useDefaultLayout } from "react-resizable-panels";
import { api, revealPath } from "../lib/api";
import { debuggerLayoutStorage } from "../lib/debuggerLayout";
import { TraceDebugger } from "../components/TraceDebugger";
import { useAppStore } from "../stores/app";
import type { FindingLocation, FindingStatus, Project } from "../types/domain";
import { JsonViewer } from "../components/JsonViewer";
import { MonacoSource } from "../components/MonacoSource";
import { Button, EmptyState, ErrorState, IconButton, SeverityBadge, Spinner, StatusBadge } from "../components/ui";
import * as Tabs from "@radix-ui/react-tabs";

export function FindingDetailPage() {
  const t = useText();
  const project = useOutletContext<Project>();
  const { findingId } = useParams();
  const navigate = useNavigate();
  const queryClient = useQueryClient();
  const theme = useAppStore((state) => state.theme);
  const [activeLocation, setActiveLocation] = useState<FindingLocation>();
  const [activeTab, setActiveTab] = useState("overview");
  const [note, setNote] = useState("");
  const [rawError, setRawError] = useState<string>();
  const [fullRaw, setFullRaw] = useState<Record<string, unknown>>();
  const { defaultLayout, onLayoutChanged } = useDefaultLayout({ id: "dsw-finding-debugger", panelIds: ["source", "inspector"], storage: debuggerLayoutStorage });
  const detail = useQuery({ queryKey: ["finding", findingId], queryFn: () => api.getFinding(findingId!), enabled: Boolean(findingId) });
  const navigation = useQuery({ queryKey: ["finding-navigation", findingId], queryFn: () => api.findingNavigation(findingId!), enabled: Boolean(findingId) });
  const finding = detail.data;
  useEffect(() => { if (finding) { setActiveLocation(finding.location); setNote(finding.triageNote ?? ""); setFullRaw(undefined); } }, [finding]);
  const source = useQuery({ queryKey: ["source", project.id, activeLocation?.filePath], queryFn: () => api.readSource(project.id, activeLocation!.filePath), enabled: Boolean(activeLocation?.filePath && activeLocation.filePath !== "unknown") });
  const currentIndex = (navigation.data?.position ?? 1) - 1;
  const previous = navigation.data?.previous;
  const next = navigation.data?.next;
  const triage = useMutation({ mutationFn: ({ status, value }: { status: FindingStatus; value?: string }) => api.updateTriage(finding!.id, status, value ?? note), onSuccess: (updated) => { queryClient.setQueryData(["finding", updated.id], updated); queryClient.invalidateQueries({ queryKey: ["findings", project.id] }); } });
  const copy = (value: string) => navigator.clipboard.writeText(value);
  if (detail.isLoading) return <div className="page-loading"><Spinner label={t("Loading finding…", "正在加载发现…")} /></div>;
  if (detail.error || !finding) return <ErrorState error={detail.error ?? "Finding not found"} />;
  const filePath = activeLocation?.filePath ?? finding.location.filePath;
  const currentLocation: FindingLocation = activeLocation ?? finding.location;
  const line = currentLocation.region.startLine;
  return (
    <div className="finding-debugger">
      <header className="debugger-toolbar">
        <div className="debugger-nav"><Link className="icon-button" to={"/workspace/" + project.id + "/findings"} aria-label={t("Back to findings", "返回发现列表")}><ArrowLeft size={16} /></Link><IconButton label={t("Previous finding", "上一条")} disabled={!previous} onClick={() => previous && navigate("/workspace/" + project.id + "/findings/" + previous)}><ArrowLeft size={15} /></IconButton><span className="finding-counter">{currentIndex >= 0 ? currentIndex + 1 : 1} / {navigation.data?.total ?? 1}</span><IconButton label={t("Next finding", "下一条")} disabled={!next} onClick={() => next && navigate("/workspace/" + project.id + "/findings/" + next)}><ArrowRight size={15} /></IconButton></div>
        <div className="debugger-file"><FileCode2 size={15} /><span>{filePath}</span><strong>:{line}</strong></div>
        <div className="debugger-actions"><Button variant="ghost" onClick={() => copy(filePath)}><Copy size={14} />{t("Copy path", "复制路径")}</Button><Button variant="ghost" onClick={() => copy(finding.ruleId)}><Copy size={14} />{t("Copy rule", "复制规则")}</Button><Button variant="ghost" onClick={() => copy(finding.title + "\n" + finding.message + "\n" + filePath + ":" + line)}><Copy size={14} />{t("Copy summary", "复制摘要")}</Button><Button variant="ghost" onClick={() => currentLocation.absolutePath && revealPath(currentLocation.absolutePath)}><FolderOpen size={14} />{t("Open file", "打开文件")}</Button></div>
      </header>
      <Group orientation="horizontal" defaultLayout={defaultLayout} onLayoutChanged={onLayoutChanged} className="debugger-workbench">
        <Panel id="source" defaultSize="62%" minSize="35%">
          <div className="source-pane"><div className="source-breadcrumb"><span>{project.name}</span><span>/</span>{filePath.split("/").map((part, index, parts) => <span key={part + index}>{part}{index < parts.length - 1 ? " /" : ""}</span>)}</div>{source.error ? <EmptyState title={t("Source unavailable", "无法获取源码")} description={source.error instanceof Error ? source.error.message : String(source.error)} /> : <MonacoSource source={source.data} location={currentLocation} theme={theme === "light" ? "vs" : "vs-dark"} />}</div>
        </Panel>
        <Separator className="resize-handle" aria-label={t("Resize source and inspector", "调整源码与详情的分栏宽度")} />
        <Panel id="inspector" defaultSize="38%" minSize="28%">
          <aside className="inspector-pane">
            <div className="inspector-summary"><div className="inspector-title-row"><SeverityBadge severity={finding.severity} /><StatusBadge status={finding.status} /></div><h2>{finding.title}</h2><p>{finding.message}</p><div className="inspector-rule">{finding.scannerName} · {finding.ruleId}</div></div>
            <Tabs.Root value={activeTab} onValueChange={setActiveTab} className="inspector-tabs"><Tabs.List className="tabs-list"><Tabs.Trigger value="overview"><Info size={13} />{t("Overview", "概览")}</Tabs.Trigger><Tabs.Trigger value="trace"><ListTree size={13} />{t("Trace", "路径")}</Tabs.Trigger><Tabs.Trigger value="rule"><ScrollText size={13} />{t("Rule", "规则")}</Tabs.Trigger><Tabs.Trigger value="fix"><Wrench size={13} />{t("Fix", "修复")}</Tabs.Trigger><Tabs.Trigger value="raw"><ShieldAlert size={13} />{t("Raw", "原始数据")}</Tabs.Trigger></Tabs.List>
              <Tabs.Content value="overview" className="tab-content"><Metadata label={t("Lifecycle", "生命周期")} value={finding.lifecycle.state} /><Metadata label={t("Seen", "出现次数")} value={`${finding.lifecycle.occurrenceCount} ${t(finding.lifecycle.occurrenceCount === 1 ? "occurrence" : "occurrences", "次")} · ${finding.lifecycle.firstSeen}`} />{finding.lifecycle.matchedBy && <><Metadata label={t("Match", "匹配")} value={`${t("Matched by", "匹配方式")} ${finding.lifecycle.matchedBy.method} (${finding.lifecycle.matchedBy.confidence})`} /><Metadata label={t("Previous scan", "上次扫描")} value={finding.lifecycle.matchedBy.previousScanRunId} /></>}<GuardReview key={"guards-" + finding.id} projectId={project.id} findingId={finding.id} /><EvidenceExplorer key={"evidence-" + finding.id} projectId={project.id} findingId={finding.id} /><IdentityHistory key={finding.id} projectId={project.id} findingId={finding.id} currentRun={finding.scanRunId} /><Metadata label="Security IR" value={`v${finding.provenance.securityIrVersion} · ${finding.provenance.sourceFormat}`} /><Metadata label="CWE" value={finding.cwe.join(", ") || t("Not provided", "未提供")} /><Metadata label={t("Location", "位置")} value={filePath + ":" + line} /><Metadata label={t("Fingerprint", "指纹")} value={finding.workspaceFingerprint.slice(0, 18) + "…"} mono /><div className="triage-block"><h3>{t("Triage", "研判")}</h3><div className="triage-actions"><Button onClick={() => triage.mutate({ status: "confirmed" })}><Check size={14} />{t("Confirm", "确认")}</Button><Button onClick={() => triage.mutate({ status: "false_positive" })}><XCircle size={14} />{t("False positive", "误报")}</Button><Button onClick={() => triage.mutate({ status: "accepted_risk" })}>{t("Accept risk", "接受风险")}</Button><Button variant="ghost" onClick={() => triage.mutate({ status: "ignored" })}>{t("Ignore", "忽略")}</Button><Button variant="ghost" onClick={() => triage.mutate({ status: "reopened" })}>{t("Reopen", "重新打开")}</Button></div><textarea value={note} onChange={(event) => setNote(event.target.value)} placeholder={t("Add triage note…", "添加研判备注…")} /><Button onClick={() => triage.mutate({ status: finding.status })} disabled={triage.isPending}>{t("Save note", "保存备注")}</Button></div></Tabs.Content>
              <Tabs.Content value="trace" className="tab-content"><TraceDebugger key={finding.id} flows={finding.codeFlows} onSelect={setActiveLocation} /></Tabs.Content>
              <Tabs.Content value="rule" className="tab-content"><Metadata label={t("Rule", "规则")} value={finding.ruleId} mono /><Metadata label={t("Scanner", "扫描器")} value={finding.scannerName} /><Metadata label={t("Severity", "严重性")} value={finding.severity.toUpperCase()} /><Metadata label="CWE" value={finding.cwe.join(", ") || t("Not provided", "未提供")} /><Metadata label={t("Taxa", "分类")} value={finding.taxa.map((taxon) => taxon.id).join(", ") || t("Not provided", "未提供")} /><p className="muted-copy">{t("Only scanner-provided rule metadata is shown. Missing fields are not inferred.", "仅显示扫描器提供的规则元数据，不推测缺失字段。")}</p></Tabs.Content>
              <Tabs.Content value="fix" className="tab-content">{finding.fixes.length ? finding.fixes.map((fix, index) => <div key={index} className="fix-card"><strong>{fix.description ?? t("Scanner-provided fix", "扫描器给出的修复方案")}</strong>{fix.replacements.map((replacement, replacementIndex) => <pre key={replacementIndex}>{replacement.filePath + ":" + replacement.deletedRegion.startLine + "\n" + (replacement.insertedContent ?? t("No replacement content", "无替换内容"))}</pre>)}</div>) : <EmptyState icon={<Wrench size={20} />} title={t("No fix provided", "未提供修复方案")} description={t("This scanner result did not include a SARIF fix.", "扫描结果中没有 SARIF 修复方案。")} />}</Tabs.Content>
              <Tabs.Content value="raw" className="tab-content raw-tab"><div className="raw-actions"><Button variant="ghost" onClick={async () => { try { setFullRaw(await api.fullSarif(finding.scanRunId)); setRawError(undefined); } catch (error) { setRawError(String(error)); } }}><Sparkles size={14} />{t("Open full SARIF run", "查看完整 SARIF 记录")}</Button></div>{rawError && <p role="alert">{rawError}</p>}<JsonViewer value={fullRaw ?? finding.rawSarif} /></Tabs.Content>
            </Tabs.Root>
          </aside>
        </Panel>
      </Group>
    </div>
  );
}

function Metadata({ label, value, mono = false }: { label: string; value: string; mono?: boolean }) { return <div className="metadata-row"><span>{label}</span><strong className={mono ? "font-mono" : undefined}>{value}</strong></div>; }
