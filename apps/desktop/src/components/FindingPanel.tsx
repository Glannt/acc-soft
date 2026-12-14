import { zodResolver } from "@hookform/resolvers/zod";
import { useCallback, useEffect, useId, useState } from "react";
import { useForm } from "react-hook-form";
import { z } from "zod";

import { errorMessage, getFindingDetail, setFindingStatus } from "../api";
import {
  findingLocation,
  nextStatuses,
  reviewStatusLabels,
  reviewStatusTone,
  ruleLabel,
  severityLabels,
  severityTone,
  statusNeedsNote,
  USER_DEFINED,
  USER_RULE_LABEL,
} from "../lib/audit";
import { formatDate, formatDateTime, formatMoney, formatSignedMoney } from "../lib/format";
import type { Finding, FindingDetail, ReviewStatus } from "../types";
import { Badge } from "./Badge";
import { Select } from "./Select";
import { useLicense } from "../lib/useLicense";
import { Button } from "./ui/button";
import { Field, FieldError, FieldGroup, FieldLabel } from "./ui/field";
import { Sheet, SheetContent, SheetDescription, SheetHeader, SheetTitle } from "./ui/sheet";
import { Textarea } from "./ui/textarea";
import { Alert, AlertDescription } from "./ui/alert";

/** Form checks only (CR-032); the status transitions are enforced by the Rust core. */
const reviewSchema = z
  .object({ status: z.string(), note: z.string() })
  .superRefine((value, ctx) => {
    if (value.status !== "" && statusNeedsNote(value.status as ReviewStatus) && value.note.trim() === "") {
      ctx.addIssue({ code: "custom", path: ["note"], message: "Nhập ghi chú cho trạng thái này." });
    }
  });
type ReviewValues = z.infer<typeof reviewSchema>;

interface FindingPanelProps {
  findingId: string;
  onClose: () => void;
  /** Called after the status changed, so the list can refresh. */
  onChanged: (finding: Finding) => void;
}

interface UserSource {
  file_name?: string;
  sheet?: string;
  rows?: number[];
}

interface DefinitionRef {
  key?: string;
  version?: number;
}

/** Where a user check's finding comes from (WF-078): files, sheets, rows and versions. */
function UserRuleSource({ evidence }: { evidence: Record<string, unknown> }) {
  const sources = Array.isArray(evidence.sources) ? (evidence.sources as UserSource[]) : [];
  const criteria = evidence.criteria_set as DefinitionRef | undefined;
  const reconcile = evidence.reconcile_set as DefinitionRef | null | undefined;
  return (
    <>
      <div>
        <dt>Quy tắc</dt>
        <dd>
          {USER_RULE_LABEL}: bộ tiêu chí “{criteria?.key}” bản {criteria?.version}
          {reconcile ? ` · đối soát “${reconcile.key}” bản ${reconcile.version}` : ""}
        </dd>
      </div>
      <div>
        <dt>Nguồn</dt>
        <dd>
          {sources.map((source, index) => (
            <span key={index} className="finding-source">
              {source.file_name} · trang {source.sheet} ·{" "}
              {source.rows && source.rows.length > 0 ? `dòng ${source.rows.join(", ")}` : "không có dòng"}
            </span>
          ))}
        </dd>
      </div>
    </>
  );
}

function evidenceText(evidence: Record<string, unknown>, key: string): string | null {
  const value = evidence[key];
  if (value === null || value === undefined) {
    return null;
  }
  return typeof value === "string" ? value : JSON.stringify(value);
}

/**
 * APP-010 finding detail and APP-011/012 review. The panel only shows what
 * the ledger holds; the status rules are enforced by the Rust core.
 */
export function FindingPanel({ findingId, onClose, onChanged }: FindingPanelProps) {
  const { can } = useLicense();
  const [detail, setDetail] = useState<FindingDetail | null>(null);
  const [error, setError] = useState<string | null>(null);
  const form = useForm<ReviewValues>({
    resolver: zodResolver(reviewSchema),
    defaultValues: { status: "", note: "" },
  });
  const { errors, isSubmitting: saving } = form.formState;
  const next = form.watch("status") as ReviewStatus | "";
  const note = form.watch("note");
  const id = useId();

  const load = useCallback(async () => {
    try {
      setDetail(await getFindingDetail(findingId));
      setError(null);
    } catch (cause) {
      setError(errorMessage(cause));
    }
  }, [findingId]);

  useEffect(() => {
    setDetail(null);
    form.reset();
    void load();
  }, [load, form]);

  const save = async (values: ReviewValues) => {
    if (!values.status) {
      return;
    }
    try {
      const updated = await setFindingStatus(findingId, values.status as ReviewStatus, values.note.trim() || null);
      onChanged(updated);
      form.reset();
      await load();
    } catch (cause) {
      setError(errorMessage(cause));
    }
  };

  const finding = detail?.finding;
  const keyword = detail ? evidenceText(detail.evidence, "keyword") : null;
  const matched = detail ? evidenceText(detail.evidence, "matched_text") : null;
  const noteMissing = next !== "" && statusNeedsNote(next) && note.trim() === "";

  return (
    <Sheet open onOpenChange={(open) => !open && onClose()}>
      <SheetContent className="w-full gap-0 overflow-y-auto sm:max-w-[860px]">
        <SheetHeader>
          <SheetDescription className="eyebrow">{finding ? `${finding.ruleCode} · ${detail?.run.policyVersion ?? ""}` : "Đang mở…"}</SheetDescription>
          <SheetTitle>{finding ? ruleLabel(finding.ruleCode, finding.title) : "Kết quả đối soát"}</SheetTitle>
        </SheetHeader>
        <div className="px-4 pb-10">

        {error && (
          <Alert className="mt-4" variant="destructive" role="alert">
            <AlertDescription>{error}</AlertDescription>
          </Alert>
        )}

        {finding && detail && (
          <div className="finding-panel-body">
            <section className="finding-block">
              <div className="finding-badges">
                <Badge tone={severityTone(finding.severity)}>{severityLabels[finding.severity]}</Badge>
                <Badge tone={reviewStatusTone(finding.status)}>{reviewStatusLabels[finding.status]}</Badge>
                {finding.invoiceCode && <span className="code">{finding.invoiceCode}</span>}
              </div>
              <p className="finding-message">{finding.message}</p>
              <dl className="finding-facts">
                <div>
                  <dt>Vị trí</dt>
                  <dd>{findingLocation(finding)}</dd>
                </div>
                <div>
                  <dt>Ngày bán</dt>
                  <dd>{formatDate(detail.run.businessDate)}</dd>
                </div>
                {(finding.expected !== null || finding.actual !== null) && (
                  <>
                    <div>
                      <dt>Báo cáo cuối ngày</dt>
                      <dd>{formatMoney(finding.expected)}</dd>
                    </div>
                    <div>
                      <dt>Chi tiết hóa đơn</dt>
                      <dd>{formatMoney(finding.actual)}</dd>
                    </div>
                    <div>
                      <dt>Chênh lệch</dt>
                      <dd className={`amount-${formatSignedMoney(finding.difference).direction}`}>{formatSignedMoney(finding.difference).text}</dd>
                    </div>
                  </>
                )}
                {keyword && (
                  <div>
                    <dt>Từ khóa khớp</dt>
                    <dd>
                      {keyword} (“{matched}”) · bộ từ khóa v
                      {evidenceText(detail.evidence, "keyword_set_version") ?? "1"}
                    </dd>
                  </div>
                )}
                {detail.evidence.origin === USER_DEFINED && <UserRuleSource evidence={detail.evidence} />}
              </dl>
            </section>

            <section className="finding-block">
              <h3>Xác minh</h3>
              <form className="review-form" onSubmit={(event) => void form.handleSubmit(save)(event)} noValidate>
                <FieldGroup className="gap-2.5">
                  <Field>
                    <FieldLabel htmlFor={`${id}-status`}>Chuyển trạng thái</FieldLabel>
                    <Select
                      id={`${id}-status`}
                      value={next}
                      onChange={(event) => form.setValue("status", event.target.value, { shouldValidate: form.formState.isSubmitted })}
                    >
                      <option value="">— Giữ “{reviewStatusLabels[finding.status]}” —</option>
                      {nextStatuses(finding.status).map((status) => (
                        <option key={status} value={status}>
                          {reviewStatusLabels[status]}
                        </option>
                      ))}
                    </Select>
                  </Field>
                  <Field data-invalid={errors.note ? true : undefined}>
                    <FieldLabel htmlFor={`${id}-note`}>
                      Ghi chú{next !== "" && statusNeedsNote(next) ? " (bắt buộc)" : ""}
                    </FieldLabel>
                    <Textarea
                      id={`${id}-note`}
                      rows={3}
                      aria-invalid={errors.note ? true : undefined}
                      placeholder="Lý do xác minh, kết quả xử lý trên KiotViet…"
                      {...form.register("note")}
                    />
                    <FieldError errors={[errors.note]} />
                  </Field>
                  <Button
                    type="submit"
                    variant="default"
                    disabled={next === "" || noteMissing || saving || !can("workflow.run")}
                  >
                    {saving ? "Đang lưu…" : "Lưu xác minh"}
                  </Button>
                </FieldGroup>
              </form>

              {detail.events.length > 0 ? (
                <ol className="review-history">
                  {detail.events.map((event, index) => (
                    <li key={`${event.createdAt}-${index}`}>
                      <span className="review-when">{formatDateTime(event.createdAt)}</span>
                      <span>
                        {reviewStatusLabels[event.fromStatus]} → <strong>{reviewStatusLabels[event.toStatus]}</strong>
                      </span>
                      {event.note && <span className="review-note">{event.note}</span>}
                    </li>
                  ))}
                </ol>
              ) : (
                <p className="finding-sub">Chưa có lịch sử xác minh.</p>
              )}
            </section>
          </div>
        )}
        </div>
      </SheetContent>
    </Sheet>
  );
}
