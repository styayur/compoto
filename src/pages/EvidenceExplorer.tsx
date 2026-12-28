import { useMutation } from "@tanstack/react-query";
import { Network } from "lucide-react";
import { useState } from "react";
import { api } from "../lib/api";
import { useText } from "../lib/locale";
import { Button } from "../components/ui";
import "./evidence.css";

type Props = { projectId: string; findingId: string };
type State = "unknown" | "observed" | "verified_local_negative" | "contradicted";

export function EvidenceExplorer({ projectId, findingId }: Props) {
  const t = useText();
  const [extra, setExtra] = useState("");
  const [run, setRun] = useState("");
  const [withdraw, setWithdraw] = useState<string[]>([]);
  const [invalid, setInvalid] = useState(false);
  const inspect = useMutation({
    mutationFn: (request: Record<string, unknown>) => api.inspectEvidence(projectId, request),
    retry: false,
  });
  const label = (s: State) => ({
    unknown: t("Insufficient evidence", "证据不足"),
    observed: t("Reproduction reported", "已报告复现"),
    contradicted: t("Conflicting evidence", "证据冲突"),
    verified_local_negative: t("Local negative under the supplied assumptions", "所给假设下的局部阴性"),
  })[s];
  function clear() {
    setInvalid(false);
    setWithdraw([]);
    inspect.reset();
  }
  function evaluate(ids: string[]) {
    setInvalid(false);
    try {
      const provided = extra.trim() ? JSON.parse(extra) : {};
      if (!provided || Array.isArray(provided) || typeof provided !== "object" ||
        Object.keys(provided).some(k => k !== "facts" && k !== "documents")) throw new Error();
      const request = { ...provided, findingId, ...(run.trim() ? { scanRunId: run.trim() } : {}), withdraw: ids };
      if (new TextEncoder().encode(JSON.stringify(request)).length > 16384) throw new Error();
      setWithdraw(ids);
      inspect.mutate(request);
    } catch {
      inspect.reset();
      setInvalid(true);
    }
  }
  const result = inspect.data;
  return <details className="evidence-panel">
    <summary><Network size={15} aria-hidden="true" />{t("Evidence explorer", "证据浏览")}</summary>
    <div className="evidence-body">
      <p>{t("Review the saved observation. This will not run a scanner or change triage.", "核对已保存的观测，不运行扫描器或更改分诊。")}</p>
      <details>
        <summary>{t("Add local evidence or a rescan", "加入本地证据或复扫记录")}</summary>
        <label>{t("Other saved run ID", "另一次扫描的 ID")}
          <input disabled={inspect.isPending} value={run} maxLength={128} onChange={e => { clear(); setRun(e.target.value); }} />
        </label>
        <label>{t("Optional JSON with facts or documents", "可选 JSON，包含 facts 或 documents")}
          <textarea disabled={inspect.isPending} rows={4} value={extra} maxLength={16384} spellCheck={false}
            placeholder={'{"facts":[]}'} onChange={e => { clear(); setExtra(e.target.value); }} />
        </label>
        <p>{t("Inspect first to get the claim identifiers. Only attach inputs you have checked. Submitted data is used for this request only.", "先核对观测取得声明标识。只附加你已核实的输入。材料仅用于本次请求。")}</p>
      </details>
      <Button onClick={() => evaluate([])} disabled={inspect.isPending}>
        {inspect.isPending ? t("Checking…", "正在核对…") : t("Inspect observation", "核对观测")}
      </Button>
      {(invalid || inspect.isError) && <p role="alert">{t("Check the run, input format and 16 KiB limit. No conclusion was returned.", "请核对扫描记录、输入格式及 16 KiB 限制。本次未返回结论。")}</p>}
      {result && <div aria-live="polite">
        <dl>
          <dt>{t("Recorded scan", "扫描记录")}</dt><dd>{result.record.recordedComplete ? t("Completed", "已完成") : t("Partial or incomplete", "局部或不完整")}</dd>
          <dt>{t("Workspace commit", "工作区提交")}</dt><dd>{result.record.commit?.slice(0, 12) ?? t("Unknown", "未知")}</dd>
          <dt>{t("Source line", "源码行")}</dt><dd>{result.record.line}</dd>
          <dt>{t("Symbols", "符号")}</dt><dd>{result.record.symbolCount}</dd>
          <dt>{t("Trace steps / calls", "路径步骤 / 调用")}</dt><dd>{result.record.trace.length} / {result.record.callSteps}</dd>
          <dt>{t("Investigation note", "调查备注")}</dt><dd>{result.record.hasInvestigationNote ? t("Present", "有") : t("None", "无")}</dd>
          {result.rescan && <><dt>{t("Other run", "其他扫描")}</dt><dd>{result.rescan.state === "observed_again" ? t("Observed again", "再次检出") : result.rescan.state === "not_observed" ? t("No matching record", "未见匹配记录") : t("Unknown", "未知")}</dd></>}
          {result.supply && <><dt>{t("Supply chain claims", "供应链声明")}</dt><dd>{result.supply.edges.length}</dd></>}
        </dl>
        <strong>{label(result.proofs.after.state)}</strong>
        <p>{t("Declared sources are unverified. Absence never establishes a fix.", "声明来源未经验证。缺失观测不能证明已修复。")}</p>
        {result.proofs.nodes.length > 0 && <fieldset disabled={inspect.isPending}>
          <legend>{t("Simulate withdrawal", "模拟撤销")}</legend>
          {result.proofs.nodes.map(node => <label key={node.id}>
            <input type="checkbox" checked={withdraw.includes(node.id)}
              disabled={!withdraw.includes(node.id) && withdraw.length >= 16}
              onChange={e => evaluate(e.target.checked ? [...withdraw, node.id] : withdraw.filter(x => x !== node.id))} />
            {node.id} · {node.kind ?? t("Missing kind", "类型缺失")} {node.stale && t("(stale)", "（已失效）")}
          </label>)}
          {withdraw.length > 0 && <p>{label(result.proofs.before.state)} → {label(result.proofs.after.state)}</p>}
        </fieldset>}
        <details><summary>{t("Claim, dependencies and source digests", "声明、证据依赖和来源摘要")}</summary>
          <pre>{JSON.stringify(result, null, 2)}</pre>
        </details>
      </div>}
    </div>
  </details>;
}
