import { useText } from "../lib/locale";
import { useQuery } from "@tanstack/react-query";
import { GitCompareArrows } from "lucide-react";
import { useState } from "react";
import { Link, useOutletContext, useParams } from "react-router-dom";
import { api } from "../lib/api";
import type { Project } from "../types/domain";
import { ContinuityPanel } from "./ContinuityPanel";
import { FindingRow } from "../components/FindingRow";
import { Button, EmptyState, ErrorState, Spinner } from "../components/ui";

export function ScanDiffPage() {
  const t = useText();
  const project = useOutletContext<Project>();
  const { runId } = useParams();
  const [tab, setTab] = useState<"new" | "fixed" | "existing" | "changed" | "reopened">("new");
  const [offset, setOffset] = useState(0);
  const diff = useQuery({ queryKey: ["scan-diff", project.id, runId, offset], queryFn: () => api.scanDiff(project.id, runId!, undefined, offset, 100), enabled: Boolean(runId) });
  if (diff.isLoading) return <div className="page-loading"><Spinner label={t("Comparing finding identities…", "正在比较发现身份…")} /></div>;
  if (diff.error) return <ErrorState error={diff.error} />;
  if (!diff.data) return <div className="page"><EmptyState icon={<GitCompareArrows size={25} />} title={t("No previous scan to compare", "没有更早的扫描可供对比")} description={t("Complete or import a second scan to see which findings are new, still present or no longer reported.", "完成或导入第二次扫描后，即可比较新增、持续存在和未再检出的发现。")} action={<Link className="button button-secondary" to={"/workspace/" + project.id + "/scans"}>{t("Back to scan history", "返回扫描历史")}</Link>} /></div>;
  const data = diff.data;
  const rows = data[tab];
  const labels = {
    new: t("new", "新增"),
    existing: t("existing", "持续存在"),
    fixed: t("no longer reported", "未再检出"),
    reopened: t("reopened", "重新出现"),
    changed: t("changed", "已变化"),
  };
  const emptyTitle = tab === "fixed"
    ? t("No findings disappeared from this scan", "没有未再检出的发现")
    : t("No " + tab + " findings", "没有" + labels[tab] + "的发现");
  return <div className="page diff-page"><header className="page-header"><div><span className="eyebrow">{t("Finding identity diff", "身份变化")}</span><h1>{t("Scan comparison", "扫描对比")}</h1><p>{t("The comparison uses recorded fingerprints, source context and symbols.", "对比依据包括已记录的指纹、源码上下文和符号。")}</p></div><Link className="button button-ghost" to={"/workspace/" + project.id + "/scans?run=" + data.currentRunId}>{t("Open run", "打开扫描")}</Link></header>
    <ContinuityPanel key={JSON.stringify([project.id, data.previousRunId, data.currentRunId])} projectId={project.id} base={data.previousRunId} current={data.currentRunId} />
    <div className="diff-summary">{(["new", "existing", "fixed", "reopened", "changed"] as const).map((value) => <button key={value} aria-pressed={tab === value} className={tab === value ? "active" : ""} onClick={() => { setTab(value); setOffset(0); }}><span>{data[`${value}Count`]}</span>{labels[value]}</button>)}</div><div className="trace-controls"><Button disabled={!offset} onClick={() => setOffset(Math.max(0, offset - 100))}>{t("Previous page", "上一页")}</Button><span>{rows.length ? (offset + 1) + "–" + (offset + rows.length) : "0"} / {data[`${tab}Count`]}</span><Button disabled={offset + 100 >= data[`${tab}Count`]} onClick={() => setOffset(offset + 100)}>{t("Next page", "下一页")}</Button></div>{rows.length ? <div className="diff-list">{rows.map((finding) => <FindingRow key={finding.id} finding={finding} projectId={project.id} compact />)}</div> : <EmptyState icon={<GitCompareArrows size={22} />} title={emptyTitle} description={t("This category is empty.", "所选类别没有记录。")} />}</div>;
}
