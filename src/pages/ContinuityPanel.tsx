import { useMutation } from "@tanstack/react-query";
import { GitCommitHorizontal } from "lucide-react";
import { api } from "../lib/api";
import { useText } from "../lib/locale";
import { Button } from "../components/ui";
import "./continuity.css";

type Props = { projectId: string; base: string; current: string };

export function ContinuityPanel({ projectId, base, current }: Props) {
  const t = useText();
  const { data, isPending, isError, mutate } = useMutation({
    mutationFn: () => api.inspectContinuity(projectId, base, current),
    retry: false,
  });
  const labels = [t("Info", "信息"), t("Low", "低"), t("Medium", "中"), t("High", "高"), t("Critical", "严重")];
  const unknown = t("Unknown", "未知");
  return <section className="continuity" aria-label={t("Evidence changes", "证据变化")}>
    <div className="continuity-heading">
      <GitCommitHorizontal size={17} aria-hidden="true" />
      <strong>{t("Evidence changes", "证据变化")}</strong>
      <Button disabled={isPending} onClick={() => mutate()}>
        {isPending ? t("Checking…", "正在核对…") : t("Check recorded evidence", "核对已有证据")}
      </Button>
    </div>
    <p>{t("Uses saved reports. Missing observations do not prove a fix.", "仅比较已保存的报告。未再检出不能证明问题已修复。")}</p>
    {isError && <p role="alert">{t("Comparison unavailable. Use two completed runs with matching scanners within the size limit. If coverage is partial, run a full scan first.", "无法对比。请使用两次已完成、扫描器相同且大小未超限的记录。覆盖不完整时请先执行全量扫描。")}</p>}
    {data && <div aria-live="polite">
      <dl className="continuity-changes">
        <div><dt>{t("New", "新增")}</dt><dd>{data.added}</dd></div>
        <div><dt>{t("No longer observed", "未再检出")}</dt><dd>{data.noLongerObserved}</dd></div>
        <div><dt>{t("Shared findings affected", "受影响的共同发现")}</dt><dd>{data.affectedShared}</dd></div>
        <div><dt>{t("File anchors", "文件定位变化")}</dt><dd>{data.fileAnchorsChanged}</dd></div>
        <div><dt>{t("Symbol changes", "符号变化")}</dt><dd>{data.symbolAnchorsChanged}</dd></div>
        <div><dt>{t("Evidence changes", "证据内容变化")}</dt><dd>{data.evidenceChanged}</dd></div>
        <div><dt>{t("Rules affected", "受影响规则")}</dt><dd>{data.rulesChanged}</dd></div>
      </dl>
      <details>
        <summary>{t("How this was checked", "查看核对方法")}</summary>
        <p>{t("Workspace commits recorded when opened", "工作区打开时记录的提交")} <code>{data.baseCommit ?? unknown} → {data.commit ?? unknown}</code></p>
        <p>{t("The report may describe a different revision. File and symbol counts use recorded finding anchors and can overlap.", "报告可能来自其他版本。文件和符号变化按发现的定位信息计数，可能重叠。")}</p>
        <table>
          <caption>{t("Observed severity", "观测到的严重性")}</caption>
          <thead><tr><th scope="col">{t("Level", "级别")}</th><th scope="col">{t("Before", "此前")}</th><th scope="col">{t("After", "当前")}</th></tr></thead>
          <tbody>{labels.map((level, i) => <tr key={level}><th scope="row">{level}</th><td>{data.baseCounts[i]}</td><td>{data.counts[i]}</td></tr>)}</tbody>
        </table>
        <p>{data.mode === "incremental" ? t("Incremental update", "增量更新") : t("Full rebuild", "全量重建")} · {data.recomputed} {t("nodes recomputed", "个节点重算")} · {data.reused} {t("reused", "个节点复用")} · {data.deduplicated} {t("duplicate records", "条重复证据")}</p>
        {data.verifiedByFullRecomputation && <p>{t("Result matches a full recomputation.", "结果与全量重算一致。")}</p>}
        {data.baseCache === "recovered" && <p>{t("The saved graph failed validation and was rebuilt.", "缓存校验失败，已重建。")}</p>}
        <p>{t("Graph digests", "图摘要")} · {data.version}</p>
        <code>{data.baseDigest} → {data.digest}</code>
      </details>
    </div>}
  </section>;
}
