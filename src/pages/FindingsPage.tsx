import { useText } from "../lib/locale";
import { useQuery } from "@tanstack/react-query";
import { useVirtualizer } from "@tanstack/react-virtual";
import { Filter, RotateCcw, Search, ShieldCheck } from "lucide-react";
import { useDeferredValue, useEffect, useRef, useState } from "react";
import { useOutletContext, useSearchParams } from "react-router-dom";
import { api } from "../lib/api";
import { emptyFilters } from "../lib/filters";
import { cn } from "../lib/utils";
import { useAppStore } from "../stores/app";
import type { FindingCategory, FindingFilters, FindingStatus, Project, Severity } from "../types/domain";
import { FindingRow } from "../components/FindingRow";
import { Button, EmptyState, ErrorState, Input, Panel, Spinner } from "../components/ui";

const severities: Severity[] = ["critical", "high", "medium", "low", "info"];
const categories: FindingCategory[] = ["sast", "secrets", "sca", "iac", "container", "license", "misconfiguration", "unknown"];
const statuses: FindingStatus[] = ["new", "existing", "fixed", "confirmed", "false_positive", "accepted_risk", "ignored", "reopened"];

export function FindingsPage() {
  const t = useText();
  const project = useOutletContext<Project>();
  const [params] = useSearchParams();
  const stored = useAppStore((state) => state.filters);
  const setStored = useAppStore((state) => state.setFilters);
  const [filters, setFilters] = useState<FindingFilters>(() => stored?.projectId === project.id ? stored : emptyFilters(project.id));
  const [search, setSearch] = useState(params.get("q") ?? filters.search ?? "");
  const deferredSearch = useDeferredValue(search);
  const [offset, setOffset] = useState(0);
  const scrollRef = useRef<HTMLDivElement>(null);
  useEffect(() => { setFilters((current) => ({ ...current, projectId: project.id, search: deferredSearch })); }, [deferredSearch, project.id]);
  useEffect(() => { setStored(filters); }, [filters, setStored]);
  useEffect(() => { setOffset(0); scrollRef.current?.scrollTo?.(0, 0); }, [filters]);
  const query = useQuery({ queryKey: ["findings", project.id, filters, offset], queryFn: () => api.findingPage(filters, offset, 100), gcTime: 30_000 });
  const scannerOptions = useQuery({ queryKey: ["findings", project.id, "scanner-options"], queryFn: () => api.findingScanners(project.id) });
  const data = query.data?.items ?? [];
  const virtualizer = useVirtualizer({ count: data.length, getScrollElement: () => scrollRef.current, estimateSize: () => 78, overscan: 10 });
  const update = <K extends keyof FindingFilters>(key: K, value: FindingFilters[K]) => setFilters((current) => ({ ...current, [key]: value }));
  const toggle = <T,>(key: "severities" | "categories" | "statuses", value: T) => {
    const current = filters[key] as T[];
    update(key, (current.includes(value) ? current.filter((item) => item !== value) : [...current, value]) as never);
  };
  const reset = () => { const next = emptyFilters(project.id); setSearch(""); setFilters(next); };
  return (
    <div className="page findings-page">
      <header className="page-header"><div><span className="eyebrow">{t("Security inbox", "安全收件箱")}</span><h1>{t("Findings", "发现列表")}</h1><p>{t("Search, filter, and open every normalized finding in the active project.", "搜索、筛选和查看当前项目的发现。")}</p></div><span className="result-count">{(query.data?.total ?? 0).toLocaleString()} results</span></header>
      {project.name === "demo-workspace" && <div className="inline-notice">Tutorial: open SQL injection → Trace (choose a path and step) → Fix → Raw → Triage → Scan history → Compare. Two synthetic scans are ready; no code or secrets are sent anywhere.</div>}
      <Panel className="filters-panel">
        <div className="filter-main">
          <label className="search-field filter-search"><Search size={15} /><Input value={search} onChange={(event) => setSearch(event.target.value)} placeholder={t("Search title, message, rule, file, or scanner", "搜索标题、消息、规则、文件或扫描器")} /></label>
          <div className="filter-severities">{severities.map((severity) => <button key={severity} className={cn("filter-pill", "severity-" + severity, filters.severities.includes(severity) && "active")} onClick={() => toggle("severities", severity)}><span>{severity[0].toUpperCase()}</span>{severity}</button>)}</div>
          <Button variant="ghost" onClick={reset}><RotateCcw size={14} />{t("Reset", "重置")}</Button>
        </div>
        <div className="filter-secondary"><span><Filter size={13} />{t("Filter", "筛选")}</span>
          <label><span>{t("Scanner", "扫描器")}</span><select value={filters.scanners[0] ?? ""} onChange={(event) => update("scanners", event.target.value ? [event.target.value] : [])}><option value="">{t("All scanners", "全部扫描器")}</option>{(scannerOptions.data ?? []).map((scanner) => <option key={scanner} value={scanner}>{scanner}</option>)}</select></label>
          <label><span>{t("Category", "类别")}</span><select value={filters.categories[0] ?? ""} onChange={(event) => update("categories", event.target.value ? [event.target.value as FindingCategory] : [])}><option value="">{t("All categories", "全部类别")}</option>{categories.map((category) => <option key={category} value={category}>{category}</option>)}</select></label>
          <label><span>{t("Status", "状态")}</span><select value={filters.statuses[0] ?? ""} onChange={(event) => update("statuses", event.target.value ? [event.target.value as FindingStatus] : [])}><option value="">{t("All statuses", "全部状态")}</option>{statuses.map((status) => <option key={status} value={status}>{status.replaceAll("_", " ")}</option>)}</select></label>
          <label><span>{t("Lifecycle", "生命周期")}</span><select value={filters.diffClass ?? ""} onChange={(event) => update("diffClass", event.target.value || undefined)}><option value="">{t("All classes", "全部变化")}</option>{["new", "existing", "changed", "reopened"].map((value) => <option key={value}>{value}</option>)}</select></label><label className="file-filter"><span>{t("File", "文件")}</span><Input value={filters.filePath ?? ""} onChange={(event) => update("filePath", event.target.value || undefined)} placeholder="src/…" /></label><label className="file-filter"><span>CWE</span><Input value={filters.cwe ?? ""} onChange={(event) => update("cwe", event.target.value || undefined)} placeholder="CWE-89" /></label><label className="file-filter"><span>{t("Rule", "规则")}</span><Input value={filters.ruleId ?? ""} onChange={(event) => update("ruleId", event.target.value || undefined)} placeholder={t("rule id", "规则编号")} /></label>
        </div>
      </Panel>
      <div className="trace-controls"><Button disabled={offset === 0} onClick={() => setOffset(Math.max(0, offset - 100))}>{t("Previous page", "上一页")}</Button><span>{offset + (data.length ? 1 : 0)}–{offset + data.length} / {query.data?.total ?? 0}</span><Button disabled={offset + 100 >= (query.data?.total ?? 0)} onClick={() => setOffset(offset + 100)}>{t("Next page", "下一页")}</Button></div>
      {query.isLoading ? <div className="page-loading"><Spinner label={t("Loading findings…", "正在加载发现…")} /></div> : query.error ? <ErrorState error={query.error} /> : data.length === 0 ? <EmptyState icon={<ShieldCheck size={25} />} title={query.data?.total ? "No findings match these filters" : "No findings in this project"} description={query.data?.total ? "Adjust or reset the filters to widen the result set." : "Run a scanner, import SARIF, or open the Demo Workspace."} action={<Button onClick={reset}>{t("Reset filters", "重置筛选")}</Button>} /> : <Panel className="findings-table"><div className="findings-heading"><span>{t("Severity", "严重性")}</span><span>{t("Finding", "发现")}</span></div><div ref={scrollRef} className="virtual-scroll"><div style={{ height: virtualizer.getTotalSize(), position: "relative" }}>{virtualizer.getVirtualItems().map((virtualRow) => { const finding = data[virtualRow.index]; return <div key={finding.id} style={{ position: "absolute", top: 0, left: 0, width: "100%", transform: "translateY(" + virtualRow.start + "px)" }}><FindingRow finding={finding} projectId={project.id} /></div>; })}</div></div></Panel>}
    </div>
  );
}
