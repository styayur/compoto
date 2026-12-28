import { useMutation, useQuery } from "@tanstack/react-query";
import { Equal } from "lucide-react";
import { useState } from "react";
import { api } from "../lib/api";
import { useText } from "../lib/locale";
import { Button } from "../components/ui";
import "./evidence.css";

type Props = { projectId: string; findingId: string };

const sample = {
  before: ["var", "member"],
  after: ["and", ["var", "member"], ["var", "approved"]],
  forbidden: ["not", ["var", "approved"]],
  checks: [{ values: { member: true, approved: true }, expected: true }],
};

const sampleText = "{\n" + Object.entries(sample)
  .map(([key, value]) => '  "' + key + '": ' + JSON.stringify(value))
  .join(",\n") + "\n}";

export function GuardReview({ projectId, findingId }: Props) {
  const t = useText();
  const [expanded, setExpanded] = useState(false);
  const [input, setInput] = useState("");
  const [run, setRun] = useState("");
  const [invalid, setInvalid] = useState(false);
  const available = useQuery({ queryKey: ["guard-comparison-available"], queryFn: api.guardComparisonAvailable, enabled: expanded, retry: false });
  const compare = useMutation({
    mutationFn: (request: Record<string, unknown>) => api.compareGuards(projectId, request),
    retry: false,
  });
  function clear() {
    compare.reset();
    setInvalid(false);
  }
  function submit() {
    clear();
    try {
      const args = JSON.parse(input);
      if (!args || typeof args !== "object" || Array.isArray(args) || "context" in args) throw new Error();
      if (run.trim()) args.context = { findingId, scanRunId: run.trim() };
      if (new TextEncoder().encode(JSON.stringify(args)).length > 16384) throw new Error();
      compare.mutate(args);
    } catch {
      setInvalid(true);
    }
  }
  const report = compare.data;
  function explainUnknown(reason: string) {
    switch (reason) {
      case "timeout": return t("Time ran out before the check finished.", "计算超时，未完成验证。");
      case "budget_exceeded": return t("The comparison exceeded a size or computation limit.", "比较超出规模或计算预算。");
      case "unsupported_semantics": return t("An expression uses operations outside this Boolean model.", "表达式包含该布尔模型不支持的操作。");
      case "insufficient_evidence": return t("The supplied evidence is incomplete.", "提供的证据不完整。");
      default: return t("The comparison was inconclusive.", "无法得出结论。");
    }
  }
  const outcome = (state: string) => {
    switch (state) {
      case "removed_in_model": return t("The modeled change removes all forbidden grants without changing other decisions.", "在该模型中，变更消除了全部禁止授权，其他决定未改变。");
      case "forbidden_grants_remain": return t("Some forbidden grants remain.", "仍存在禁止授权。");
      case "changed_outside_target": return t("Other decisions changed too. Review for regressions.", "目标范围外也有变化，请检查回归。");
      case "regression_failed": return t("A supplied regression check failed.", "至少一项回归检查失败。");
      case "no_original_witness": return t("No original grant in the forbidden set.", "变更前未找到禁止场景下的授权。");
      default: return t("Insufficient target evidence.", "目标证据不足。");
    }
  };
  return <details className="evidence-panel" onToggle={event => setExpanded(event.currentTarget.open)}>
    <summary><Equal size={15} aria-hidden="true" />{t("Remediation verification", "修复验证")}</summary>
    <div className="evidence-body">
      {available.isLoading && <p>{t("Checking availability…", "正在检查可用性…")}</p>}
      {(available.isError || available.data === false) && <p>{t("The local analyzer is unavailable in this build.", "当前构建未启用本地分析器。")}</p>}
      {available.data && <>
        <p>{t("Compare two pure Boolean conditions. Only the supplied model is checked. A result cannot verify a repair in the actual program.", "对比两个纯布尔条件。仅核对所给模型，无法据此确认实际程序已修复。")}</p>
        <p>{t("Use booleans, var, not, and, or. Up to 12 variables. No code, calls, numbers or side effects.", "仅支持布尔值、var、not、and、or，最多 12 个变量。不支持代码、调用、数值或副作用。")}</p>
        <Button disabled={compare.isPending || !!input} onClick={() => { clear(); setInput(sampleText); }}>
          {t("Load synthetic example", "载入合成示例")}
        </Button>
        <label>{t("Condition pair as JSON", "JSON 条件对")}
          <textarea rows={8} maxLength={16384} value={input} disabled={compare.isPending} spellCheck={false}
            onChange={e => { clear(); setInput(e.target.value); }} />
        </label>
        <label>{t("Optional saved rescan ID for this finding", "可选，当前发现的复扫记录 ID")}
          <input value={run} disabled={compare.isPending} maxLength={128} onChange={e => { clear(); setRun(e.target.value); }} />
        </label>
        <Button onClick={submit} disabled={compare.isPending || !input.trim()}>
          {compare.isPending ? t("Comparing…", "正在比较…") : t("Compare conditions", "对比条件")}
        </Button>
        {(invalid || compare.isError) && <p role="alert">{t("No proof available. Check the input, rescan scope and 16 KiB limit.", "无可用证明。请检查输入、复扫范围和 16 KiB 限制。")}</p>}
        {report && <div aria-live="polite">
          <strong>{report.result.status === "equivalent" ? t("Equivalent under this model", "该模型下等价") : report.result.status === "not_equivalent" ? t("Behavior differs under this model", "该模型下行为不同") : t("Unknown", "未知")}</strong>
          {report.result.reason && <p>{explainUnknown(report.result.reason)} <code>{report.result.reason}</code></p>}
          {report.review && <>
            <p>{outcome(report.review.status)}</p>
            <dl>
              <dt>{t("Assignments checked", "已检查赋值")}</dt><dd>{report.assignments}</dd>
              <dt>{t("Differences", "差异数")}</dt><dd>{report.result.differences}</dd>
              {report.result.forbiddenGrants && <><dt>{t("Forbidden grants", "禁止授权")}</dt><dd>{report.result.forbiddenGrants.join(" → ")}</dd></>}
              <dt>{t("Regression checks failed", "未通过的回归检查")}</dt><dd>{report.review.failed} / {report.review.regressionChecks.length}</dd>
            </dl>
          </>}
          {report.result.counterexample && <><strong>{t("Counterexample", "反例")}</strong><pre>{JSON.stringify(report.result.counterexample, null, 2)}</pre></>}
          {report.history && <p>{t("Recorded context attached. The source of the submitted conditions remains unverified.", "已附上历史记录，输入条件与源码的对应关系仍未核实。")}</p>}
          <details><summary>{t("Model, evidence and proof record", "模型、证据和证明记录")}</summary>
            <textarea readOnly rows={9} aria-label={t("Proof JSON", "证明 JSON")} value={JSON.stringify(report, null, 2)} />
          </details>
        </div>}
      </>}
    </div>
  </details>;
}
