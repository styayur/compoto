import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { History } from "lucide-react";
import { Link } from "react-router-dom";
import { api } from "../lib/api";
import { useText } from "../lib/locale";
import "./identity.css";

interface Props {
  projectId: string;
  findingId: string;
  currentRun: string;
}

export function IdentityHistory({ projectId, findingId, currentRun }: Props) {
  const t = useText();
  const [open, setOpen] = useState(false);
  const [target, setTarget] = useState("");
  const scans = useQuery({
    queryKey: ["identity-scans", projectId],
    queryFn: () => api.listScanRuns(projectId, 100),
    enabled: open,
  });
  const result = useQuery({
    queryKey: ["identity", projectId, findingId, target],
    queryFn: () => api.inspectIdentity(projectId, findingId, target),
    enabled: open && !!target,
    retry: false,
  });
  const others = scans.data?.filter(s => s.id !== currentRun) ?? [];
  const states = {
    verified: t("Same stored observation", "同一条已存记录"),
    candidate: t("Likely match · review needed", "很可能相关，待核对"),
    ambiguous: t("Multiple possible matches", "存在多个候选"),
    conflict: t("Conflicting evidence", "证据冲突"),
    unknown: t("Insufficient evidence", "证据不足"),
  };
  const reasons: Record<string, string> = {
    same_stored_occurrence: t("The observation IDs are identical.", "两次查询指向同一记录。"),
    same_origin: t("Same scanner and rule", "扫描器和规则相同"),
    same_site: t("Matching source expression", "源码表达式匹配"),
    same_path: t("Same path", "路径相同"),
    same_symbol: t("Same symbol", "符号相同"),
    same_native_identifier: t("Same scanner identifier", "扫描器标识相同"),
    different_native_identifiers: t("The scanner identifiers differ.", "扫描器标识不同。"),
    different_source_evidence: t("The source expression changed.", "源码表达式已变化。"),
    missing_source_evidence: t("A source fingerprint is unavailable.", "缺少源码指纹。"),
    incomparable_source_evidence: t("Source fingerprints use different formats.", "源码指纹格式不同。"),
    no_common_anchor: t("No shared path, symbol or scanner identifier.", "路径、符号和扫描器标识均无法对应。"),
    multiple_eligible_candidates: t("The evidence does not identify a unique match.", "现有证据无法唯一定位。"),
    incomplete_origin: t("Missing scanner or rule.", "缺少扫描器或规则信息。"),
    origin_changed: t("Different scanner or rule.", "扫描器或规则不同。"),
    no_current_observation: t("No matching observation. A fix has not been established.", "未找到对应记录，无法据此确认修复。"),
    candidate_budget: t("More than 4,096 records need comparison.", "需比较的记录超过 4,096 条。"),
    incomplete_scan: t("A partial or unfinished scan cannot establish identity.", "局部扫描或未完成的扫描无法确认身份。"),
  };
  const comparison = result.data;
  return (
    <details className="identity-history" onToggle={event => setOpen(event.currentTarget.open)}>
      <summary><History size={15} aria-hidden="true" />{t("Identity history", "身份历史")}</summary>
      {open && <div className="identity-body">
        {scans.isLoading ? <p role="status">{t("Loading scans…", "正在加载扫描…")}</p>
          : scans.isError ? <p role="alert">{t("Could not load scan history.", "无法加载扫描历史。")}</p>
          : !others.length ? <p>{t("No other scans in recent history.", "近期没有其他扫描。")}</p>
          : <label>
            {t("Compare with a recent scan", "选择近期扫描进行比较")}
            <select value={target} onChange={event => setTarget(event.currentTarget.value)}>
              <option value="">{t("Choose a scan", "选择扫描")}</option>
              {others.map(s => <option key={s.id} value={s.id}>{s.startedAt} · {(s.gitCommit || s.id).slice(0, 8)}</option>)}
            </select>
          </label>}
        {target && <div aria-live="polite">
          {result.isLoading && <p>{t("Comparing observations…", "正在比较记录…")}</p>}
          {result.isError && <p role="alert">{t("Comparison unavailable. Review the two scans separately.", "无法比较，请分别查看两次扫描。")}</p>}
          {comparison && <>
            <strong>{states[comparison.state]}</strong>
            <ul>{comparison.reasons.map(r => <li key={r}>{reasons[r] || t("Unknown reason", "原因未知")}</li>)}</ul>
            {comparison.linkedFindingId && <Link to={"/workspace/" + encodeURIComponent(projectId) + "/findings/" + encodeURIComponent(comparison.linkedFindingId)}>
              {t("Open related observation", "打开关联记录")}
            </Link>}
            <p>{t("Read only. This comparison cannot transfer notes or risk acceptance.", "只读比较，不会转移备注或风险接受状态。")}</p>
          </>}
        </div>}
      </div>}
    </details>
  );
}
