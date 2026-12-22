import { ChevronRight, Inbox, Plus } from "lucide-react";
import { useEffect, useId, useState } from "react";

import { errorMessage, getWorkflowStats, listReceivedWorkflows, listWorkflowVersions, listWorkflows } from "../api";
import { formatDateTime, formatNumber } from "../lib/format";
import { runStatusLabels, runStatusTone } from "../lib/workflow";
import type { WorkflowStats, WorkflowSummary } from "../types";
import { useLicense } from "../lib/useLicense";
import { Badge } from "./Badge";
import { Button } from "./ui/button";
import { Card, CardAction, CardContent, CardDescription, CardHeader, CardTitle } from "./ui/card";
import { SearchBox } from "./SearchBox";
import { Checkbox } from "./ui/checkbox";
import { Field, FieldLabel } from "./ui/field";
import { Empty, EmptyDescription, EmptyHeader, EmptyTitle } from "./ui/empty";
import { useToast } from "../lib/toast";
import { ReceivedWorkflowsModal } from "./WorkflowSharing";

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
  useToast(error, "error", "Không đọc được danh sách quy trình");
  const [query, setQuery] = useState("");
  const [showArchived, setShowArchived] = useState(false);
  const archivedId = useId();
  const canReceive = can("workflow.run");
  const [inboxOpen, setInboxOpen] = useState(false);
  const [waiting, setWaiting] = useState(0);
  useEffect(() => {
    if (!canReceive) {
      return;
    }
    let cancelled = false;
    // Only the badge: sharing off or no network says so when the box is opened.
    listReceivedWorkflows()
      .then((items) => !cancelled && setWaiting(items.length))
      .catch(() => undefined);
    return () => {
      cancelled = true;
    };
  }, [canReceive]);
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
        <div className="flex flex-wrap gap-2">
          <Button
            variant="outline"
            onClick={() => setInboxOpen(true)}
            disabled={!canReceive}
            aria-label={waiting > 0 ? `Được gửi, ${waiting} đang chờ` : undefined}
          >
            <Inbox size={16} aria-hidden />
            Được gửi
            {waiting > 0 && <Badge tone="info">{waiting}</Badge>}
          </Button>
          <Button variant="default" onClick={onCreate} disabled={!can("workflow.edit")}>
            <Plus size={16} aria-hidden />
            Quy trình mới
          </Button>
        </div>
      </div>

      {inboxOpen && (
        <ReceivedWorkflowsModal onCount={setWaiting} onOpen={onOpen} onClose={() => setInboxOpen(false)} />
      )}

      <div className="wf-list-tools">
        <SearchBox value={query} onChange={setQuery} label="Tìm quy trình" placeholder="Tìm theo tên hoặc mã" />
        {hasArchived && (
          <Field orientation="horizontal" className="w-auto">
            <Checkbox
              id={archivedId}
              checked={showArchived}
              onCheckedChange={(checked) => setShowArchived(checked === true)}
            />
            <FieldLabel htmlFor={archivedId}>Hiện quy trình đã lưu trữ</FieldLabel>
          </Field>
        )}
      </div>


      {cards === null && !error && <p className="muted">Đang đọc danh sách quy trình…</p>}
      {cards !== null && cards.length === 0 && (
        <Empty className="border">
          <EmptyHeader>
            <EmptyTitle>Chưa có quy trình nào</EmptyTitle>
            <EmptyDescription>Bấm “Quy trình mới” để dựng sơ đồ đầu tiên.</EmptyDescription>
          </EmptyHeader>
        </Empty>
      )}
      {cards !== null && cards.length > 0 && shown.length === 0 && (
        <Empty className="border">
          <EmptyHeader>
            <EmptyDescription>Không có quy trình nào khớp “{query.trim()}”.</EmptyDescription>
          </EmptyHeader>
        </Empty>
      )}

      <ul className="wf-cards">
        {shown.map((card) => {
          const { workflow, latest, stats } = card;
          const last = stats.lastRun;
          return (
            <li key={workflow.key} aria-label={workflow.name}>
              {/* The title's button stretches over the whole card: one tab stop, the card is the target. */}
              <Card className="group relative h-full gap-3 py-4 shadow-none transition-colors hover:border-ring">
                <CardHeader className="px-4">
                  <CardTitle className="text-base">
                    <button
                      type="button"
                      className="text-left after:absolute after:inset-0 after:rounded-xl focus-visible:outline-none focus-visible:after:ring-[3px] focus-visible:after:ring-ring/50"
                      onClick={() => onOpen(workflow.key)}
                    >
                      {workflow.name}
                    </button>
                  </CardTitle>
                  <CardDescription className="truncate">Mã {workflow.key}</CardDescription>
                  <CardAction className="flex items-center gap-1">
                    {workflow.archived && <Badge tone="muted">Đã lưu trữ</Badge>}
                    <ChevronRight size={18} aria-hidden className="text-muted-foreground group-hover:text-primary" />
                  </CardAction>
                </CardHeader>
                <CardContent className="wf-card-facts px-4">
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
                </CardContent>
              </Card>
            </li>
          );
        })}
      </ul>

    </section>
  );
}
