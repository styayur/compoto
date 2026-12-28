import { Provider as TooltipProvider } from "@radix-ui/react-tooltip";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { MemoryRouter, Outlet, Route, Routes } from "react-router-dom";
import { afterEach, describe, expect, it, vi } from "vitest";
import { api } from "../lib/api";
import { FindingsPage } from "./FindingsPage";
import { FindingDetailPage } from "./FindingDetailPage";
import { ScanDiffPage } from "./ScanDiffPage";
import { LanguageSwitch } from "../lib/locale";
import type { Finding, FindingListItem, Project, ScanDiff } from "../types/domain";

vi.mock("../lib/monaco", () => ({}));
vi.mock("../components/MonacoSource", () => ({ MonacoSource: () => <div>Source editor</div> }));
vi.mock("@tanstack/react-virtual", () => ({ useVirtualizer: ({ count }: { count: number }) => ({ getTotalSize: () => count * 78, getVirtualItems: () => Array.from({ length: count }, (_, index) => ({ index, start: index * 78 })) }) }));

const project: Project = { id: "p", name: "Project", path: "/workspace", isGit: false, primaryLanguage: "TypeScript", fileCount: 1, lastOpenedAt: "now", createdAt: "now" };
const row: FindingListItem = { id: "f", scanRunId: "s", scannerId: "test", scannerName: "Test", ruleId: "sql", title: "SQL injection", message: "Untrusted input reaches query", severity: "high", category: "sast", filePath: "src/a.ts", startLine: 5, cwe: ["CWE-89"], status: "new", workspaceFingerprint: "hash" };
const finding: Finding = { ...row, projectId: "p", location: { filePath: row.filePath, logicalLocations: [], region: { startLine: 5, endLine: 5, startColumn: 1, endColumn: 10 } }, relatedLocations: [], codeFlows: [], fixes: [], taxa: [], rawSarif: {}, fingerprints: { exact: "hash" }, lifecycle: { identityId: "identity", firstSeen: "now", lastSeen: "now", occurrenceCount: 1, state: "new" }, provenance: { scannerId: "test", scannerName: "Test", adapterVersion: "1", sourceFormat: "sarif", securityIrVersion: 1, source: "imported", scanRunId: "s" } };

function mount(path: string) {
  const client = new QueryClient({ defaultOptions: { queries: { retry: false }, mutations: { retry: false } } });
  return render(<QueryClientProvider client={client}><TooltipProvider><MemoryRouter initialEntries={[path]}><Routes><Route path="/workspace/p" element={<Outlet context={project} />}><Route path="findings" element={<FindingsPage />} /><Route path="findings/:findingId" element={<FindingDetailPage />} /><Route path="scans/:runId/diff" element={<ScanDiffPage />} /></Route></Routes></MemoryRouter></TooltipProvider></QueryClientProvider>);
}
afterEach(() => vi.restoreAllMocks());

describe("investigation workflow", () => {
  it("loads a bounded list then opens detail and saves triage", async () => {
    vi.spyOn(api, "findingPage").mockResolvedValue({ items: [row], total: 1, offset: 0, limit: 100 });
    vi.spyOn(api, "findingScanners").mockResolvedValue(["test"]);
    vi.spyOn(api, "getFinding").mockResolvedValue(finding);
    vi.spyOn(api, "findingNavigation").mockResolvedValue({ total: 1, position: 1 });
    vi.spyOn(api, "readSource").mockResolvedValue({ path: row.filePath, absolutePath: "/workspace/src/a.ts", content: "query(input)", language: "typescript", size: 12, truncated: false });
    const triage = vi.spyOn(api, "updateTriage").mockResolvedValue({ ...finding, status: "confirmed" });
    const user = userEvent.setup(); mount("/workspace/p/findings");
    await user.click(await screen.findByRole("link", { name: /SQL injection/ }));
    expect(await screen.findByRole("heading", { name: "SQL injection" })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Confirm" }));
    await waitFor(() => expect(triage).toHaveBeenCalledWith("f", "confirmed", ""));
    expect(api.findingPage).toHaveBeenCalledWith(expect.objectContaining({ projectId: "p" }), 0, 100);
  });
  it("shows withdrawals in the local graph without granting write authority", async () => {
    vi.spyOn(api, "getFinding").mockResolvedValue(finding);
    vi.spyOn(api, "findingNavigation").mockResolvedValue({ total: 1, position: 1 });
    vi.spyOn(api, "readSource").mockResolvedValue({ path: row.filePath, absolutePath: "/workspace/src/a.ts", content: "query(input)", language: "typescript", size: 12, truncated: false });
    const triage = vi.spyOn(api, "updateTriage");
    const report: Awaited<ReturnType<typeof api.inspectEvidence>> = {
      record: { recordedComplete: true, commit: null, line: 3, symbolCount: 1, trace: [], callSteps: 0, hasInvestigationNote: true },
      rescan: null, supply: null, canClose: false,
      proofs: { before: { state: "observed" }, after: { state: "observed" }, nodes: [{ id: "u1", kind: "reproduced", stale: false }] },
    };
    const inspect = vi.spyOn(api, "inspectEvidence").mockResolvedValueOnce(report)
      .mockResolvedValueOnce({ ...report, proofs: { ...report.proofs, after: { state: "unknown" } } });
    const user = userEvent.setup();
    mount("/workspace/p/findings/f");
    await user.click(await screen.findByText("Evidence explorer"));
    expect(inspect).not.toHaveBeenCalled();
    await user.click(screen.getByText("Add local evidence or a rescan"));
    const input = screen.getByLabelText(/Optional JSON/);
    expect(input).toBeVisible();
    // jsdom puts the resize separator at the default pointer coordinates (0, 0).
    const focusInput = () => user.pointer({ target: input, coords: { clientX: 750, clientY: 240 }, keys: "[MouseLeft]" });
    await focusInput();
    expect(input).toHaveFocus();
    await user.paste('{"findingId":"wrong"}');
    expect(input).toHaveValue('{"findingId":"wrong"}');
    const go = screen.getByRole("button", { name: "Inspect observation" });
    await user.click(go);
    expect(await screen.findByRole("alert")).toHaveTextContent("No conclusion");
    expect(inspect).not.toHaveBeenCalled();
    await user.clear(input);
    await focusInput();
    await user.paste('{"facts":[{"id":"u1"}]}');
    expect(input).toHaveValue('{"facts":[{"id":"u1"}]}');
    await user.click(go);
    await user.click(await screen.findByRole("checkbox", { name: /u1/ }));
    expect(await screen.findByText("Insufficient evidence")).toBeVisible();
    expect(inspect).toHaveBeenLastCalledWith("p", { findingId: "f", facts: [{ id: "u1" }], withdraw: ["u1"] });
    expect(triage).not.toHaveBeenCalled();
  });
  it("reports a modeled counterexample and removes it after a timeout", async () => {
    vi.spyOn(api, "getFinding").mockResolvedValue(finding);
    vi.spyOn(api, "findingNavigation").mockResolvedValue({ total: 1, position: 1 });
    vi.spyOn(api, "readSource").mockResolvedValue({ path: row.filePath, absolutePath: "/workspace/src/a.ts", content: "query(input)", language: "typescript", size: 12, truncated: false });
    const triage = vi.spyOn(api, "updateTriage");
    vi.spyOn(api, "guardComparisonAvailable").mockResolvedValue(true);
    const compare = vi.spyOn(api, "compareGuards").mockResolvedValueOnce({
      assignments: 4, history: null, canClose: false,
      result: { status: "not_equivalent", differences: 1, forbiddenGrants: [1, 0], counterexample: { member: true, approved: false } },
      review: { status: "removed_in_model", failed: 0, regressionChecks: [{}] },
    }).mockResolvedValueOnce({ assignments: 0, history: null, canClose: false, result: { status: "unknown", reason: "timeout" } });
    const user = userEvent.setup();
    mount("/workspace/p/findings/f");
    await user.click(await screen.findByText("Remediation verification"));
    await user.click(await screen.findByRole("button", { name: "Load synthetic example" }));
    expect(compare).not.toHaveBeenCalled();
    const go = screen.getByRole("button", { name: "Compare conditions" });
    await user.click(go);
    expect(await screen.findByText("Behavior differs under this model")).toBeVisible();
    expect(screen.getByText("Counterexample")).toBeVisible();
    expect(screen.getByText("1 → 0")).toBeVisible();
    expect(compare).toHaveBeenCalledWith("p", expect.objectContaining({ before: ["var", "member"] }));
    await user.click(go);
    expect(await screen.findByText("timeout")).toBeVisible();
    expect(screen.getByText("Time ran out before the check finished.")).toBeVisible();
    render(<LanguageSwitch />);
    await user.click(screen.getByRole("button", { name: "简体中文" }));
    try {
      expect(screen.getByText("未知")).toBeVisible();
      expect(screen.getByText("计算超时，未完成验证。")).toBeVisible();
      expect(screen.getByText("研判")).toBeInTheDocument();
      expect(screen.queryByText("反例")).not.toBeInTheDocument();
      expect(compare).toHaveBeenCalledTimes(2);
    } finally {
      await user.click(screen.getByRole("button", { name: "English" }));
    }
    expect(screen.queryByText("Counterexample")).not.toBeInTheDocument();
    expect(triage).not.toHaveBeenCalled();
  });
  it("only compares on request and never changes risk when following candidates", async () => {
    vi.spyOn(api, "getFinding").mockResolvedValue(finding);
    vi.spyOn(api, "findingNavigation").mockResolvedValue({ total: 1, position: 1 });
    vi.spyOn(api, "readSource").mockResolvedValue({ path: row.filePath, absolutePath: "/workspace/src/a.ts", content: "query(input)", language: "typescript", size: 12, truncated: false });
    const triage = vi.spyOn(api, "updateTriage");
    const scans = vi.spyOn(api, "listScanRuns").mockResolvedValue([
      { id: "old", projectId: "p", startedAt: "2026-01-01", status: "completed", source: "scan", scanners: [], findingCount: 1 },
      { id: "s", projectId: "p", startedAt: "2026-01-02", status: "completed", source: "scan", scanners: [], findingCount: 1 },
    ]);
    const lookup = vi.spyOn(api, "inspectIdentity").mockResolvedValue({
      algorithm: "compoto/identity/site-v1", version: "0.2.0", findingId: "f", scanRunId: "old", sourceScanRunId: "s",
      state: "candidate", linkedFindingId: "other", reasons: ["same_site"], examined: 1, inheritDisposition: false,
    });
    const user = userEvent.setup();
    mount("/workspace/p/findings/f");
    const history = await screen.findByText("Identity history");
    expect(scans).not.toHaveBeenCalled();
    await user.click(history);
    const select = await screen.findByRole("combobox", { name: /Compare with a recent scan/ });
    expect(lookup).not.toHaveBeenCalled();
    await user.selectOptions(select, "old");
    expect(await screen.findByText(/Likely match/)).toBeInTheDocument();
    expect(screen.getByText(/Matching source expression/)).toBeInTheDocument();
    expect(lookup).toHaveBeenCalledWith("p", "f", "old");
    expect(screen.getByRole("link", { name: "Open related observation" })).toHaveAttribute("href", "/workspace/p/findings/other");
    expect(triage).not.toHaveBeenCalled();
  });
  it("checks recorded evidence only on demand and leaves triage alone", async () => {
    vi.spyOn(api, "scanDiff").mockResolvedValue({ currentRunId: "s", previousRunId: "old", new: [], fixed: [], existing: [row], changed: [], reopened: [], newCount: 0, fixedCount: 0, existingCount: 1, changedCount: 0, reopenedCount: 0, offset: 0, limit: 100 });
    const inspect = vi.spyOn(api, "inspectContinuity").mockResolvedValueOnce({
      version: "compoto/continuity/v1", baseCommit: null, commit: "a".repeat(40),
      baseDigest: "d".repeat(64), digest: "f".repeat(64), mode: "incremental", baseCache: "recovered",
      counts: [0,0,0,0,1], baseCounts: [0,0,0,1,0], added: 0, noLongerObserved: 0, affectedShared: 1,
      fileAnchorsChanged: 1, symbolAnchorsChanged: 0, evidenceChanged: 1, rulesChanged: 0,
      recomputed: 3, reused: 1, deduplicated: 0, verifiedByFullRecomputation: true, canClose: false, scannerInvoked: false,
    }).mockRejectedValueOnce(new Error("sensitive path"));
    const triage = vi.spyOn(api, "updateTriage");
    const user = userEvent.setup();
    mount("/workspace/p/scans/s/diff");
    const action = await screen.findByRole("button", { name: "Check recorded evidence" });
    expect(inspect).not.toHaveBeenCalled();
    await user.click(action);
    await user.click(await screen.findByText("How this was checked"));
    expect(inspect).toHaveBeenCalledWith("p", "old", "s");
    expect(screen.getByText(/matches a full recomputation/)).toBeVisible();
    expect(screen.getByText(/failed validation/)).toBeVisible();
    expect(screen.getByRole("table", { name: "Observed severity" })).toBeVisible();
    await user.click(action);
    expect(await screen.findByRole("alert")).toHaveTextContent("Comparison unavailable");
    expect(screen.queryByText(/sensitive path/)).not.toBeInTheDocument();
    expect(screen.queryByText(/matches a full recomputation/)).not.toBeInTheDocument();
    expect(triage).not.toHaveBeenCalled();
  });
  it("distinguishes an absent report from a verified repair in both languages", async () => {
    const user = userEvent.setup();
    vi.spyOn(api, "scanDiff").mockResolvedValue({
      currentRunId: "s", previousRunId: "old", new: [], fixed: [], existing: [], changed: [], reopened: [],
      newCount: 0, fixedCount: 0, existingCount: 0, changedCount: 0, reopenedCount: 0, offset: 0, limit: 100,
    });
    mount("/workspace/p/scans/s/diff");
    render(<LanguageSwitch />);
    await user.click(await screen.findByRole("button", { name: /no longer reported/ }));
    expect(screen.getByText("0 / 0")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "简体中文" }));
    try {
      expect(screen.getByRole("button", { name: /未再检出/, pressed: true })).toBeInTheDocument();
      expect(screen.getByText("没有未再检出的发现")).toBeInTheDocument();
      expect(screen.queryByText("已修复")).not.toBeInTheDocument();
    } finally {
      await user.click(screen.getByRole("button", { name: "English" }));
    }
  });

  it("filters the comparison into Changed and Reopened buckets", async () => {
    const diff: ScanDiff = { currentRunId: "s", previousRunId: "old", new: [], fixed: [], existing: [], changed: [row], reopened: [], newCount: 0, fixedCount: 0, existingCount: 0, changedCount: 1, reopenedCount: 0, offset: 0, limit: 100 };
    vi.spyOn(api, "scanDiff").mockResolvedValue(diff);
    const user = userEvent.setup(); mount("/workspace/p/scans/s/diff");
    await user.click(await screen.findByRole("button", { name: /changed/ }));
    expect(screen.getByRole("link", { name: /SQL injection/ })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: /reopened/ }));
    expect(screen.queryByRole("link", { name: /SQL injection/ })).not.toBeInTheDocument();
    expect(screen.getByText("No reopened findings")).toBeInTheDocument();
  });
});
