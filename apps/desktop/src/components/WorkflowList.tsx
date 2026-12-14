import { ChevronRight, Plus, Search } from "lucide-react";
import { useEffect, useState } from "react";

import { errorMessage, getWorkflowStats, listWorkflowVersions, listWorkflows } from "../api";
import { formatDateTime, formatNumber } from "../lib/format";
import { runStatusLabels, runStatusTone } from "../lib/workflow";
import type { WorkflowStats, WorkflowSummary } from "../types";
import { useLicense } from "../lib/useLicense";
import { Badge } from "./Badge";
import { Button } from "./ui/button";

interface Card {
  workflow: WorkflowSummary;
  /** Newest saved version; `null` = none yet. */
  latest: number | null;
  stats: WorkflowStats;
}

interface WorkflowListProps {
  onOpen: (key: string) => void;
  onCreate: () => void;
}

/** Name or key contains the query, case and accents ignored. */
function matches(workflow: WorkflowSummary, query: string): boolean {
  const fold = (text: string) =>
    text
      .normalize("NFD")
      .replace(/[̀-ͯ]/g, "")
      .replace(/đ/g, "d")
      .replace(/Đ/g, "D")
      .toLowerCase();
  const q = fold(query.trim());
  return !q || fold(workflow.name).includes(q) || fold(workflow.key).includes(q);
}

/**
 * WF-166 (CR-015 §5.3, §5.4): every workflow as a card with its newest
 * version and latest run. The whole card opens the workflow; running and
 * editing happen there (chủ dự án 09/12/2026).
 */
export function WorkflowList({ onOpen, onCreate }: WorkflowListProps) {
  const { can } = useLicense();
  const [cards, setCards] = useState<Card[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [query, setQuery] = useState("");
  const [showArchived, setShowArchived] = useState(false);
  useEffect(() => {
    let cancelled = false;
    (async () => {
      try {
        const workflows = await listWorkflows();
        const next = await Promise.all(
          workflows.map(async (workflow) => {
            const [versions, stats] = await Promise.all([listWorkflowVersions(workflow.key), getWorkflowStats(workflow.key)]);
            const latest = versions.length > 0 ? Math.max(...versions.map((item) => item.version)) : null;
            return { workflow, latest, stats };
          }),
        );
        if (!cancelled) {
          setCards(next);
        }
      } catch (cause) {
        if (!cancelled) {
          setError(errorMessage(cause));
        }
      }
    })();
    return () => {
      cancelled = true;
    };
  }, []);

  const hasArchived = cards?.some((card) => card.workflow.archived) ?? false;
  const shown = (cards ?? []).filter((card) => (showArchived || !card.workflow.archived) && matches(card.workflow, query));

  return (
    <section className="panel wf-panel" aria-labelledby="wf-list-title">
      <div className="wf-list-head">
        <div className="panel-heading">
          <h2 id="wf-list-title">Quy trình</h2>
          <p className="panel-lede">Bấm một quy trình để xem sơ đồ, sửa, chạy và xem các lần chạy.</p>
        </div>
        <Button variant="primary" onClick={onCreate} disabled={!can("workflow.edit")}>
          <Plus size={16} aria-hidden />
          Quy trình mới
        </Button>
      </div>

      <div className="wf-list-tools">
        <label className="wf-search">
          <Search size={16} aria-hidden />
          <input
            type="search"
            value={query}
            placeholder="Tìm theo tên hoặc mã"
            aria-label="Tìm quy trình"
            onChange={(event) => setQuery(event.target.value)}
          />
        </label>
        {hasArchived && (
          <label className="wf-list-archived">
            <input type="checkbox" checked={showArchived} onChange={(event) => setShowArchived(event.target.checked)} />
            Hiện quy trình đã lưu trữ
          </label>
        )}
      </div>

      {error && (
        <div className="notice notice-error" role="alert">
          <span className="notice-kicker">Không đọc được danh sách quy trình</span>
          <span className="notice-body">{error}</span>
        </div>
      )}

      {cards === null && !error && <p className="muted">Đang đọc danh sách quy trình…</p>}
      {cards !== null && cards.length === 0 && (
        <p className="wf-list-empty">Chưa có quy trình nào. Bấm “Quy trình mới” để dựng sơ đồ đầu tiên.</p>
      )}
      {cards !== null && cards.length > 0 && shown.length === 0 && (
        <p className="wf-list-empty">Không có quy trình nào khớp “{query.trim()}”.</p>
      )}

      <ul className="wf-cards">
        {shown.map((card) => {
          const { workflow, latest, stats } = card;
          const last = stats.lastRun;
          return (
            <li key={workflow.key} aria-label={workflow.name}>
              <button type="button" className="wf-card-item" onClick={() => onOpen(workflow.key)}>
                <span className="wf-card-title">
                  <span className="wf-card-name">{workflow.name}</span>
                  {workflow.archived && <Badge tone="muted">Đã lưu trữ</Badge>}
                  <ChevronRight size={18} aria-hidden className="wf-card-go" />
                </span>
                <span className="wf-card-code">Mã {workflow.key}</span>
                <span className="wf-card-facts">
                  <span>
                    <span>Phiên bản mới nhất</span>
                    <span>{latest === null ? "Chưa lưu" : `v${latest}`}</span>
                  </span>
                  <span>
                    <span>Lần chạy gần nhất</span>
                    <span>
                      {last ? (
                        <>
                          {formatDateTime(last.startedAt)}{" "}
                          <Badge tone={runStatusTone[last.status]}>{runStatusLabels[last.status]}</Badge>
                        </>
                      ) : (
                        "Chưa chạy"
                      )}
                    </span>
                  </span>
                  <span>
                    <span>Số lần chạy</span>
                    <span>{formatNumber(stats.total)}</span>
                  </span>
                </span>
              </button>
            </li>
          );
        })}
      </ul>

    </section>
  );
}
