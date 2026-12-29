import { useEffect, useId, useRef, useState } from "react";
import type { ReactNode } from "react";

import { chooseFolder, chooseWorkbook, closeRunFiles, errorMessage, readRunFiles, runWorkflowDraft, runWorkflowFromEditor, scanRunFolder } from "../api";
import { Badge } from "./Badge";
import { FileDetailModal, RowsTable, SourceRowsView } from "./FileDetailModal";
import { PAGE_SIZE, pageLabel, rowsLabel, sourceCellText } from "../lib/sourceRows";
import { alwaysSaves } from "../lib/alwaysSave";
import { matchesSearch } from "../lib/search";
import { SearchBox } from "./SearchBox";
import { Select } from "./Select";
import { TablePager } from "./TablePager";
import { USER_DEFINED, USER_RULE_LABEL, severityLabels, severityTone } from "../lib/audit";
import { formatDate, formatNumber } from "../lib/format";
import { checkMark } from "../lib/resultTable";
import { FilterMenu, FilterSwitch } from "./FilterMenu";
import { OrderCard } from "./OrderCard";
import { headColumns } from "../lib/tableLink";
import { CLASSIFY_KIND, COMBINE_KIND, EXCEL_KIND, FILES_KIND, FOLDER_KIND, LINK_KIND, mergesDays, readsFolder, readsWorkbook } from "../lib/tableFilter";
import { useTechnicalView } from "./TechnicalToggle";
import { useLicense } from "../lib/useLicense";
import { dayRuns, daysOf, filesOfDay, pickAlike, withDataDays } from "../lib/folderDays";
import type { DayChoice, FolderDay } from "../lib/folderDays";
import { filesInRange } from "../lib/mergedDays";
import type { RangeChoice } from "../lib/mergedDays";
import { BranchCounts } from "./BranchCounts";
import { CheckGroups } from "./CheckGroups";
import { GroupVerdicts } from "./GroupVerdicts";
import { groupCounts, groupVerdicts } from "../lib/rowGroups";
import { undecidedSteps } from "../lib/classify";
import { rangeColumn, rangeReady, rangeText, rangeTitles } from "../lib/dayRange";
import { DayRangeFields } from "./DayRangeFields";
import { choicesOf, combineText, stepConflicts, withEarlier } from "../lib/combine";
import type { Picks, StepConflict } from "../lib/combine";
import { leftOutOfDay, leftOutOfRange, pickedFiles } from "../lib/skippedFiles";
import type { FolderPick } from "../lib/skippedFiles";
import { ConfirmDialog } from "./ConfirmDialog";
import { ConflictModal } from "./ConflictModal";
import { CopyCode } from "./CopyCode";
import { DatePicker } from "./DatePicker";
import { FolderFiles } from "./FolderFiles";
import type { FolderReading } from "./FolderFiles";
import { FolderRange } from "./FolderRange";
import { RunDays } from "./RunDays";
import type { DayResult } from "./RunDays";
import type { CheckTable, EditorRun, FileSummary, FilterTable, LeftOutFiles, RunDays as Days, ScannedFile, SourceRecord, WorkflowDefinition, WorkflowGraph, WorkflowNode, WorkflowNodeRun } from "../types";
import { WorkflowDiagram } from "./WorkflowDiagram";
import { ResultTables } from "./ResultTable";
import { stepErrorText } from "../lib/workflow";
import { SkippedFiles } from "./SkippedFiles";
import { StepSummary } from "./StepSummary";
import { stepRefName, stepRefOf, stepRefsKey, useStepNames } from "./StepBadge";
import { TableIssues } from "./TableIssues";
import { ZoomControls } from "./ZoomControls";
import type { Zoom } from "../lib/zoom";
import { Button } from "./ui/button";
import { Dialog, DialogTitle } from "./ui/dialog";
import { ModalBody, ModalCloseButton, ModalContent, ModalFooter, ModalHeader } from "./Modal";
import { Switch } from "./ui/switch";
import { Tabs, TabsList, TabsTrigger } from "./ui/tabs";
import { Field, FieldLabel } from "./ui/field";
import { Alert, AlertDescription, AlertTitle } from "./ui/alert";
import { useToast } from "../lib/toast";

/** Steps that read a file the user picks for the run. */
const FILE_STEPS = new Set([EXCEL_KIND, FOLDER_KIND, FILES_KIND, "source.daily_report", "source.invoice_detail"]);

const runStatusLabels: Record<EditorRun["status"], string> = {
  COMPLETED: "Chạy xong mọi bước",
  PARTIAL: "Chưa đầy đủ",
  FAILED: "Không chạy được",
};

/** CR-042 §5: where "Xuất Excel" wrote last, kept on this computer. */
const OUTPUT_DIR_KEY = "acc-soft.run.output-dir";

/** Today in Vietnam (UTC+7), `YYYY-MM-DD`. */
function vietnamToday(): string {
  return new Date(Date.now() + 7 * 3600 * 1000).toISOString().slice(0, 10);
}

function fileName(path: string): string {
  return path.split(/[\\/]/).pop() ?? path;
}

interface RunWorkflowModalProps {
  workflowKey: string;
  version: number;
  nodes: WorkflowNode[];
  edges: WorkflowGraph["edges"];
  onClose: () => void;
  /** Shows a stored run with its findings in the Workflow tab (WF-098). */
  onOpenRun: (workflowRunId: string) => void;
  /** CR-048: out of sight while a stored run is looked at; the runs go on and nothing is lost. */
  hidden?: boolean;
  /** CR-048: what is being run, in words; `null` when nothing is. */
  onProgress?: (progress: string | null) => void;
  /** A finished "Chạy thử", for the editor behind. */
  onTrial?: (run: EditorRun) => void;
  /** CR-019: "Chạy thử" of the editor's unsaved definition; nothing is stored. */
  draft?: WorkflowDefinition;
}

/**
 * Runs a saved version with one file per file step (WF-078). CR-023: the
 * result stays in memory only (closing the dialog drops it) unless "Luôn lưu
 * khi chạy" (the "…" menu) or "Lưu khi chạy" (this dialog) is on. CR-048: a run
 * locks the choices and the dialog itself until it is done. A draft's run is never stored: its version is not saved yet.
 */
export function RunWorkflowModal({ workflowKey, version, nodes, edges, onClose, onOpenRun, hidden = false, onProgress, onTrial, draft }: RunWorkflowModalProps) {
  const fileSteps = nodes.filter((node) => FILE_STEPS.has(node.kind));
  // The name of the file declaration (e.g. "HDTH"), like the diagram shows it.
  const names = useStepNames(stepRefsKey(fileSteps));
  const declarationName = (node: WorkflowNode) => {
    const ref = stepRefOf(node, node.kind);
    return ref ? stepRefName(ref, names) : "";
  };
  const [oneDate, setOneDate] = useState(vietnamToday);
  const id = useId();
  const [oneFiles, setOneFiles] = useState<Record<string, string>>({});
  const [running, setRunning] = useState(false);
  const [oneResult, setOneResult] = useState<EditorRun | null>(null);
  // CR-042 §4: a folder per "Thư mục Excel" step; each day found is a run of its own.
  const [scanned, setFolders] = useState<Record<string, { folder: string; files: ScannedFile[] }>>({});
  const [choices, setChoices] = useState<Record<string, DayChoice>>({});
  // CR-044 §3: the range of each folder read as one table.
  const [ranges, setRanges] = useState<Record<string, RangeChoice>>({});
  const [dayResults, setDayResults] = useState<Record<string, DayResult>>({});
  const [openDay, setOpenDay] = useState<string | null>(null);
  const stop = useRef(false);
  const [stopping, setStopping] = useState(false);
  // CR-048: Windows' own file or folder window is open, or the folder is being listed.
  const [picking, setPicking] = useState(false);
  const locked = running || picking;
  const picked = (choose: () => Promise<void>) => async () => {
    setPicking(true);
    try {
      await choose();
    } finally {
      setPicking(false);
    }
  };
  const [askClose, setAskClose] = useState(false);
  // Closing the dialog stops after the day being run.
  useEffect(() => {
    stop.current = false;
    return () => {
      stop.current = true;
      void closeRunFiles();
    };
  }, []);
  // CMB-002: what each folder's files hold, read before the run.
  const [readings, setReadings] = useState<Record<string, FolderReading>>({});
  const turns = useRef<Record<string, number>>({});
  const readFolder = async (node: WorkflowNode, files: ScannedFile[]) => {
    const { schema, schema_version: version } = node.params;
    if (typeof schema !== "string") {
      return;
    }
    // A later folder of the same step replaces this one: its result is not shown.
    const turn = (turns.current[node.id] ?? 0) + 1;
    turns.current[node.id] = turn;
    const show = (next: FolderReading) => {
      if (turns.current[node.id] === turn) {
        setReadings((current) => ({ ...current, [node.id]: next }));
      }
    };
    show({ total: files.length, done: 0 });
    try {
      const paths = files.map((file) => file.path);
      // The day of a line is that of the column "Gộp các tệp" uses, not of a delivery date beside it.
      const combine = edges.find((edge) => edge.fromNode === node.id && edge.toPort === "files")?.toNode;
      const dateColumn = nodes.find((other) => other.id === combine)?.params.date_column;
      const read = await readRunFiles(node.id, schema, typeof version === "number" ? version : null, paths, node.kind === FILES_KIND, typeof dateColumn === "string" ? dateColumn : null, (done) =>
        show({ total: files.length, done }),
      );
      show({ total: files.length, done: files.length, files: read });
      if (turns.current[node.id] !== turn) {
        return;
      }
      const daysOfFiles = (of: FileSummary[] | undefined) => JSON.stringify(withDataDays(files, of));
      if (daysOfFiles(readings[node.id]?.files) === daysOfFiles(read) && readings[node.id]?.files) {
        return;
      }
      // Files of another kind in the folder do not stop the run: they are left out and named.
      if (node.kind === FILES_KIND) {
        const broken = files.filter((_, index) => read[index]?.errorCode).map((file) => file.path);
        setFilePicks((current) => {
          const pick = current[node.id];
          return { ...current, [node.id]: { ...pick, broken, off: [...new Set([...(pick?.off ?? []), ...broken])] } };
        });
      }
      // The days are others now: what was picked for them, or ran, no longer holds.
      dropOrders();
      setChoices({});
      setDayResults({});
      setOneResult(null);
      setOpenDay(null);
    } catch (cause) {
      show({ total: files.length, done: 0, error: errorMessage(cause) });
    }
  };
  const reading = Object.values(readings).find((one) => !one.files && !one.error);
  const [outputDir, setOutputDir] = useState(() => localStorage.getItem(OUTPUT_DIR_KEY));
  const { can } = useLicense();
  const codes = useTechnicalView().allowed;
  const hasExport = !draft && nodes.some((node) => node.kind === "output.excel");
  const exports = hasExport && can("run.export");
  const [error, setError] = useState<string | null>(null);
  useToast(error, "error", "Không chạy được");
  // WF-097: the "Tệp Excel" step whose picked file is shown in detail.
  const [detailOf, setDetailOf] = useState<WorkflowNode | null>(null);
  // Set in the workflow's "…" menu; while it is off, a run is stored on request.
  const [alwaysSave] = useState(alwaysSaves);
  const [saveRun, setSaveRun] = useState(alwaysSave);

  // The day of a checked file is that of its lines; until then its name's.
  const folders = Object.fromEntries(
    Object.entries(scanned).map(([step, { folder, files }]) => [step, { folder, files: withDataDays(files, readings[step]?.files) }]),
  );

  // CMB-003: the files of each "Lấy cả thư mục" folder, and the file picked for each order that differs between them.
  // CR-046 §3.3: the days of each "Lọc dòng" step that keeps a range.
  const rangeSteps = nodes.filter((node) => rangeColumn(node.kind, node.params));
  const rangeNames = rangeTitles(nodes, edges, declarationName);
  const [stepDays, setStepDays] = useState<Record<string, Partial<Days>>>({});
  const [filePicks, setFilePicks] = useState<Record<string, FolderPick>>({});
  const [waiting, setWaiting] = useState<{ conflicts: StepConflict[]; open: boolean } | null>(null);
  const [orderPicks, setOrderPicks] = useState<Picks>({});
  const dropOrders = () => {
    setWaiting(null);
    setOrderPicks({});
  };
  const wholeFolders = fileSteps.flatMap((node) =>
    node.kind === FILES_KIND && folders[node.id] ? [{ node, ...pickedFiles(folders[node.id]!.files, filePicks[node.id]) }] : [],
  );
  /** A file ticked and not usable: the run would stop at it. */
  const brokenFile = wholeFolders
    .flatMap(({ node, read }) =>
      folders[node.id]!.files.flatMap((file, index) =>
        read.includes(file) && readings[node.id]?.files?.[index]?.errorCode ? [file.name] : [],
      ),
    )
    .at(0);

  // CR-042 §3: runs as far as it can; a step without its file fails, the others run.
  const mergedSteps = fileSteps.filter((node) => mergesDays({ type: node.kind, params: node.params }));
  const merged = mergedSteps.flatMap((node) =>
    folders[node.id] ? [{ node, files: filesInRange(folders[node.id]!.files, ranges[node.id]) }] : [],
  );
  // A "Tệp Excel" and a merged folder beside day folders are the same on every day.
  const fixedFiles: Record<string, string[]> = {
    ...Object.fromEntries(Object.entries(oneFiles).map(([step, path]) => [step, [path]])),
    ...Object.fromEntries(merged.filter((m) => m.files.read.length > 0).map((m) => [m.node.id, m.files.read.map((f) => f.path)])),
    ...Object.fromEntries(wholeFolders.filter((w) => w.read.length > 0).map((w) => [w.node.id, w.read.map((f) => f.path)])),
  };
  const folderSteps = fileSteps.filter((node) => node.kind === FOLDER_KIND && !mergedSteps.includes(node));
  const dayFolders = folderSteps.flatMap((node) => (folders[node.id] ? [[node.id, folders[node.id]!.files] as const] : []));
  const unpicked = fileSteps.filter((node) => !fixedFiles[node.id] && !dayFolders.some(([step]) => step === node.id)).length;
  const byDay = folderSteps.length > 0;
  const { days, undated } = daysOf(Object.fromEntries(dayFolders));
  const stepIds = folderSteps.map((node) => node.id);
  const filesOn = (day: FolderDay): Record<string, string[]> => ({
    ...fixedFiles,
    ...Object.fromEntries(Object.entries(filesOfDay(day, choices[day.date])).map(([step, path]) => [step, [path]])),
  });
  // CR-046 §3.1: what a run does not read is told with it, so its gaps are named.
  const leftOutOn = (day?: FolderDay): Record<string, LeftOutFiles> =>
    Object.fromEntries(
      [
        ...merged.map(({ node }) => [node.id, leftOutOfRange(folders[node.id]!.files, ranges[node.id])] as const),
        ...wholeFolders.map(({ node, leftOut }) => [node.id, leftOut] as const),
        ...(day ? dayFolders.map(([step, all]) => [step, leftOutOfDay(all, day, step, choices[day.date])] as const) : []),
      ].flatMap(([step, left]) => (left && left.files.length > 0 ? [[step, left]] : [])),
    );
  const toRun = days.filter((day) => dayRuns(day, stepIds, choices[day.date]));
  const ready =
    (!exports || !!outputDir) &&
    !brokenFile &&
    rangeSteps.every((node) => rangeReady(stepDays[node.id])) &&
    (byDay
      ? toRun.length > 0
      : fileSteps.length === 0 || unpicked < fileSteps.length);

  // What the result below is about: the one run, or the day opened from the list.
  const shownDay = byDay ? days.find((day) => day.date === openDay) : undefined;
  // A run of several days is filed under its last one.
  const hasPeriod = mergedSteps.length > 0 || rangeSteps.length > 0 || fileSteps.some((node) => node.kind === FILES_KIND);
  const lastDay = [
    ...merged.flatMap((m) => m.files.to ?? []),
    ...rangeSteps.flatMap((node) => stepDays[node.id]?.to ?? []),
    // The range asked for is the period; the files' own days only without one.
    ...(rangeSteps.length > 0 ? [] : wholeFolders).flatMap(({ node, read }) =>
      folders[node.id]!.files.flatMap((file, index) => (read.includes(file) ? (readings[node.id]?.files?.[index]?.lastDay ?? []) : [])),
    ),
  ]
    .sort()
    .at(-1);
  const runDate = hasPeriod ? (lastDay ?? oneDate) : oneDate;
  const date = shownDay?.date ?? runDate;
  const files = byDay ? (shownDay ? filesOn(shownDay) : {}) : fixedFiles;
  const result = byDay ? (shownDay && dayResults[shownDay.date]?.run) || null : oneResult;

  const pick = async (nodeId: string) => {
    const path = await chooseWorkbook("file");
    if (path) {
      setDayResults({});
      setOneFiles((current) => ({ ...current, [nodeId]: path }));
      setOneResult(null);
    }
  };

  const pickFolder = async (node: WorkflowNode) => {
    const nodeId = node.id;
    const folder = await chooseFolder("Chọn thư mục chứa tệp Excel");
    if (!folder) {
      return;
    }
    setError(null);
    try {
      const found = await scanRunFolder(folder);
      setFolders((current) => ({ ...current, [nodeId]: { folder, files: found } }));
      // Not opened until "Kiểm tra tệp" is pressed; a reading of the folder before is dropped.
      turns.current[nodeId] = (turns.current[nodeId] ?? 0) + 1;
      setReadings(({ [nodeId]: _, ...others }) => others);
      setRanges((current) => ({ ...current, [nodeId]: {} }));
      setFilePicks((current) => ({ ...current, [nodeId]: {} }));
      dropOrders();
      setChoices({});
      setDayResults({});
      setOneResult(null);
      setOpenDay(null);
    } catch (cause) {
      setError(errorMessage(cause));
    }
  };

  const pickOutput = async () => {
    const folder = await chooseFolder("Chọn thư mục lưu tệp Excel");
    if (folder) {
      setOutputDir(folder);
      localStorage.setItem(OUTPUT_DIR_KEY, folder);
    }
  };

  /** `null`: nothing ran, an order differs between files and the user has to pick one. */
  const runOnce = async (day: string, dayFiles: Record<string, string[]>, leftOut: Record<string, LeftOutFiles>, picks: Picks) => {
    const choices = choicesOf(waiting?.conflicts ?? [], picks);
    const days = Object.fromEntries(rangeSteps.flatMap(({ id: step }) => (rangeReady(stepDays[step]) ? [[step, stepDays[step] as Days]] : [])));
    const run = draft
      ? await runWorkflowDraft(draft, day, dayFiles, leftOut, choices, days)
      : await runWorkflowFromEditor(workflowKey, version, day, dayFiles, saveRun, exports ? outputDir : null, leftOut, choices, days);
    if (Object.keys(run.conflicts ?? {}).length > 0) {
      const all = withEarlier(waiting?.conflicts ?? [], stepConflicts(run.conflicts!), picks);
      setOrderPicks(all.picks);
      setWaiting({ conflicts: all.conflicts, open: true });
      return null;
    }
    if (run.nodes.some((node) => node.errorCode === "COMBINE_CHOICE_INVALID")) {
      dropOrders();
    }
    if (draft) {
      onTrial?.(run);
    }
    return run;
  };

  // The button pressed is disabled at once: keys must stay in the dialog.
  const dialogRef = useRef<HTMLDivElement>(null);

  /** One run per day, one after another; a day that fails does not stop the next. */
  const runDays = async (picks: Picks) => {
    dialogRef.current?.focus();
    stop.current = false;
    setStopping(false);
    setRunning(true);
    setError(null);
    setDayResults({});
    setOpenDay(null);
    for (const day of toRun) {
      if (stop.current) {
        break;
      }
      setDayResults((current) => ({ ...current, [day.date]: { state: "running" } }));
      let done: DayResult;
      try {
        const run = await runOnce(day.date, filesOn(day), leftOutOn(day), picks);
        if (!run) {
          setDayResults({});
          break;
        }
        done = { state: "done", run };
      } catch (cause) {
        done = { state: "error", message: errorMessage(cause) };
      }
      setDayResults((current) => ({ ...current, [day.date]: done }));
    }
    setRunning(false);
  };

  const run = async (picks: Picks) => {
    dialogRef.current?.focus();
    setRunning(true);
    setError(null);
    setOneResult(null);
    try {
      setOneResult(await runOnce(runDate, fixedFiles, leftOutOn(), picks));
    } catch (cause) {
      setError(errorMessage(cause));
    } finally {
      setRunning(false);
    }
  };

  // "Lấy cả thư mục" not checked yet: the run opens the files anyway, so they are
  // checked first. Its day is then that of the data, never today by default.
  const unchecked = wholeFolders.filter(({ node }) => typeof node.params.schema === "string" && !readings[node.id]?.files);
  const [runNext, setRunNext] = useState(false);
  useEffect(() => {
    if (runNext && !reading) {
      setRunNext(false);
      if (unchecked.length === 0 && ready) {
        void (byDay ? runDays(orderPicks) : run(orderPicks));
      }
    }
  }, [runNext, reading]);
  const start = () => {
    if (unchecked.length > 0) {
      unchecked.forEach(({ node }) => void readFolder(node, scanned[node.id]!.files));
      setRunNext(true);
    } else {
      void (byDay ? runDays(orderPicks) : run(orderPicks));
    }
  };

  const at = toRun.findIndex((day) => dayResults[day.date]?.state === "running");
  const progress = !running
    ? null
    : at < 0
      ? "Đang chạy"
      : `Đang chạy ngày ${formatDate(toRun[at]!.date)} (${formatNumber(at + 1)}/${formatNumber(toRun.length)})`;
  useEffect(() => onProgress?.(progress), [onProgress, progress]);

  // CR-048: days done and not stored are minutes of work; one run is not asked about.
  const unsaved = draft ? 0 : Object.values(dayResults).filter((day) => day.state === "done" && !day.run.auditRunId).length;
  const close = () => {
    if (running) {
      return;
    }
    if (unsaved > 0) {
      setAskClose(true);
    } else {
      onClose();
    }
  };

  // The setup above is long: bring a new result into view.
  const openRunRef = useRef<HTMLButtonElement>(null);
  const resultRef = useRef<HTMLElement>(null);
  useEffect(() => {
    if (result) {
      resultRef.current?.scrollIntoView({ block: "start" });
    }
  }, [result]);

  const stopped = result?.nodes.filter((node) => node.status === "FAILED" || node.status === "INSUFFICIENT_DATA") ?? [];
  // CR-044 §5: rows no class could be decided for are never a clean result.
  const undecided = undecidedSteps(result?.nodes ?? []);

  const findings = result && result.findings.length > 0 && (
    <div className="table-frame">
      <table>
        <thead>
          <tr>
            <th scope="col">Mức</th>
            <th scope="col">Quy tắc</th>
            <th scope="col">Bản ghi</th>
            <th scope="col">Nguồn</th>
            <th scope="col">Nội dung</th>
          </tr>
        </thead>
        <tbody>
          {result.findings.slice(0, 500).map((finding, index) => (
            <tr key={index}>
              <td>
                <Badge tone={severityTone(finding.severity)}>{severityLabels[finding.severity]}</Badge>
              </td>
              <td>
                {finding.title}
                {finding.origin === USER_DEFINED && <span className="muted"> · {USER_RULE_LABEL}</span>}
              </td>
              <td className="nowrap">
                <CopyCode value={finding.record ?? "—"} />
              </td>
              <td>
                {finding.sources
                  .map((s) => `${s.fileName}${s.rows.length > 0 ? ` · dòng ${s.rows.join(", ")}` : ""}`)
                  .join(" · ") || "—"}
              </td>
              <td>{finding.message}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );

  return (
    <Dialog open={!hidden} onOpenChange={(open) => !open && close()}>
      <ModalContent
        ref={dialogRef}
        className="sm:max-w-[1180px]"
        // Esc held down on the run page brings the dialog back, not closed again.
        onEscapeKeyDown={(event) => event.repeat && event.preventDefault()}
        onOpenAutoFocus={(event) => {
          // Back from a stored run: to the result it was opened from.
          if (openRunRef.current) {
            event.preventDefault();
            resultRef.current?.scrollIntoView({ block: "start" });
            openRunRef.current.focus({ preventScroll: true });
          }
        }}
      >
        <ModalHeader>
          <div>
            <p className="eyebrow">{draft ? "Chạy thử" : "Chạy quy trình"}</p>
            <DialogTitle asChild>
              <h3 className="mt-0.5 mb-0">{draft ? "Bản đang sửa, chưa lưu" : `Bản v${version}`}</h3>
            </DialogTitle>
          </div>
          <div className="flex items-center gap-3">
            {!draft && !alwaysSave && (
              <Field orientation="horizontal" className="w-auto">
                <FieldLabel htmlFor={`${id}-save-run`}>Lưu khi chạy</FieldLabel>
                <Switch id={`${id}-save-run`} checked={saveRun} disabled={running} onCheckedChange={setSaveRun} />
              </Field>
            )}
            <ModalCloseButton label="Đóng hộp chạy" disabled={running} />
          </div>
        </ModalHeader>

        <ModalBody>
          {!byDay && !hasPeriod && (
            <Field>
              <FieldLabel id={`${id}-date-label`} htmlFor={`${id}-date`}>
                Ngày bán
              </FieldLabel>
              <DatePicker
                id={`${id}-date`}
                labelId={`${id}-date-label`}
                value={oneDate}
                today={vietnamToday()}
                disabled={running}
                onChange={(day) => {
                  // A result belongs to the day it ran for.
                  if (day !== oneDate) {
                    setOneDate(day);
                    setOneResult(null);
                  }
                }}
              />
            </Field>
          )}

          {fileSteps.length === 0 ? (
            <p className="muted">Quy trình này không có bước nào cần chọn tệp.</p>
          ) : (
            <ul className="run-files">
              {fileSteps.map((node) => (
                <li key={node.id}>
                  <span>
                    <strong>{declarationName(node) || node.label}</strong>{" "}
                    <span className="muted">· {declarationName(node) ? node.label : node.id}</span>
                  </span>
                  <span className="run-file-name">
                    {folders[node.id] ? (
                      <span title={folders[node.id]!.folder}>
                        {fileName(folders[node.id]!.folder)} · {formatNumber(folders[node.id]!.files.length)} tệp
                      </span>
                    ) : oneFiles[node.id] ? (
                      <>
                        {fileName(oneFiles[node.id]!)}
                        {byDay && <span className="muted"> · dùng cho mọi ngày</span>}
                      </>
                    ) : (
                      <span className="muted">{readsFolder(node.kind) ? "Chưa chọn thư mục" : "Chưa chọn tệp"}</span>
                    )}
                  </span>
                  <span className="run-file-actions">
                    {scanned[node.id] && typeof node.params.schema === "string" && (
                      <Button
                        variant="outline"
                        disabled={locked || !!reading}
                        title="Mở từng tệp để xem ngày, số dòng và tệp nào không đọc được. Tên tệp đặt thế nào cũng được."
                        onClick={() => void readFolder(node, scanned[node.id]!.files)}
                      >
                        Kiểm tra tệp
                      </Button>
                    )}
                    {readsFolder(node.kind) ? (
                      <Button variant="outline" disabled={locked} onClick={picked(() => pickFolder(node))}>
                        Chọn thư mục…
                      </Button>
                    ) : (
                      <Button variant="outline" disabled={locked} onClick={picked(() => pick(node.id))}>
                        Chọn tệp…
                      </Button>
                    )}
                    {oneFiles[node.id] && readsWorkbook(node.kind) && typeof node.params.schema === "string" && (
                      <Button variant="outline" onClick={() => setDetailOf(node)}>
                        Xem chi tiết
                      </Button>
                    )}
                  </span>
                  {readings[node.id] && (
                    <FolderFiles
                      title={declarationName(node) || node.label}
                      reading={readings[node.id]!}
                      choice={
                        node.kind === FILES_KIND
                          ? {
                              files: folders[node.id]!.files,
                              pick: filePicks[node.id] ?? {},
                              disabled: running,
                              onChange: (pick) => {
                                setFilePicks((current) => ({ ...current, [node.id]: pick }));
                                // A result, and a file picked for an order, belong to the files read.
                                setOneResult(null);
                                setDayResults({});
                                dropOrders();
                              },
                            }
                          : undefined
                      }
                    />
                  )}
                </li>
              ))}
            </ul>
          )}


          {brokenFile && <p className="text-destructive">Không đọc được {brokenFile}. Bỏ chọn tệp đó hoặc sửa rồi chọn lại thư mục.</p>}
          {waiting && (
            <p>
              {formatNumber(Object.keys(orderPicks).length)}/{formatNumber(waiting.conflicts.length)} đơn trùng khác nội dung đã chọn tệp.{" "}
              <Button variant="outline" size="sm" disabled={running} onClick={() => setWaiting({ ...waiting, open: true })}>
                {Object.keys(orderPicks).length > 0 ? "Đổi…" : "Chọn tệp…"}
              </Button>
            </p>
          )}
          {hasExport && !exports && (
            <p className="muted">Tài khoản chưa có quyền xuất kết quả: bước Xuất Excel không tạo tệp.</p>
          )}
          {exports && (
            <div className="run-output">
              <strong>Lưu tệp Excel vào</strong>
              <span className="run-file-name">
                {outputDir ?? <span className="muted">Chưa chọn thư mục lưu</span>}
              </span>
              <Button variant="outline" disabled={locked} onClick={picked(pickOutput)}>
                Chọn thư mục lưu…
              </Button>
            </div>
          )}

          {merged.map(({ node, files: range }) => (
            <FolderRange
              key={node.id}
              title={declarationName(node) || node.label}
              files={range}
              choice={ranges[node.id] ?? {}}
              today={vietnamToday()}
              disabled={running}
              onChange={(choice) => {
                setRanges((current) => ({ ...current, [node.id]: choice }));
                // A result belongs to the files it ran with.
                setOneResult(null);
                setDayResults({});
              }}
            />
          ))}
          {rangeSteps.map((node) => (
            <DayRangeFields
              key={node.id}
              title={rangeNames[node.id]!}
              days={stepDays[node.id] ?? {}}
              today={vietnamToday()}
              disabled={running}
              onChange={(days) => {
                setStepDays((current) => ({ ...current, [node.id]: days }));
                // A result belongs to the days it ran with.
                setOneResult(null);
                setDayResults({});
              }}
            />
          ))}
          {!byDay && lastDay && <p className="muted">Lần chạy được ghi vào ngày {formatDate(lastDay)}.</p>}

          {dayFolders.length > 0 && (
            <RunDays
              days={days}
              undated={undated}
              checked={dayFolders.every(([step]) => readings[step]?.files)}
              steps={folderSteps.map((node) => ({ id: node.id, name: declarationName(node) || node.label }))}
              choices={choices}
              onRun={(day, on) => setChoices((current) => ({ ...current, [day]: { ...current[day], run: on } }))}
              onPick={(day, step, path) => {
                const changed = pickAlike(days, choices, day, step, path);
                setChoices((current) => ({ ...current, ...changed }));
                // A result belongs to the files it ran with.
                setDayResults((current) => Object.fromEntries(Object.entries(current).filter(([date]) => !changed[date])));
              }}
              results={dayResults}
              running={running}
              open={openDay}
              onOpen={setOpenDay}
            />
          )}

          {unpicked > 0 && unpicked < fileSteps.length && (
            <p className="muted">
              Còn {unpicked} mục chưa chọn: bước đó sẽ báo lỗi, các bước không cần tệp đó vẫn chạy.
            </p>
          )}

          {result && (
            <section aria-live="polite" ref={resultRef}>
              {draft ? (
                <Alert className="mt-4" role="status">
                  <AlertTitle>Chạy thử — không lưu kết quả</AlertTitle>
                  <AlertDescription>
                    {result.trialReasons.join(" ")} Bấm Lưu rồi chạy từ phiên bản đó để lưu lần chạy.
                  </AlertDescription>
                </Alert>
              ) : result.workflowRunId ? (
                <Alert className="mt-4" role="status">
                  <AlertTitle>
                    {result.auditRunId ? "Đã lưu" : "Chưa lưu được"}
                  </AlertTitle>
                  <AlertDescription>
                    {result.auditRunId
                      ? `Đã lưu lần chạy ngày ${formatDate(date)}; xem và xác minh dưới sơ đồ quy trình.`
                      : "Lần chạy đã ghi vào nhật ký nhưng không có kết quả nào được lưu."}
                  </AlertDescription>
                  {result.workflowRunId && (
                    <Button
                      ref={openRunRef}
                      variant="outline"
                      className="col-start-2 mt-2 justify-self-start"
                      onClick={() => result.workflowRunId && onOpenRun(result.workflowRunId)}
                    >
                      Xem và xác minh kết quả
                    </Button>
                  )}
                </Alert>
              ) : null}
              {result.status === "COMPLETED" && stopped.length === 0 && undecided.length === 0 && result.findings.length === 0 && Object.values(result.ranged ?? {}).every((r) => r.kept > 0) ? (
                <Alert className="mt-4 border-in-line bg-in-wash text-in-text" role="status">
                  <AlertTitle>✓ Không phát hiện sai sót</AlertTitle>
                  <AlertDescription>
                    Mọi bước chạy xong, không có chênh lệch nào theo quy tắc đã cấu hình.
                  </AlertDescription>
                </Alert>
              ) : (
                <p className="finding-sub">
                  {runStatusLabels[result.status]} · {formatNumber(result.findings.length)} kết quả
                </p>
              )}
              {Object.entries(result.ranged ?? {}).map(([step, ranged]) => (
                <p key={step}>
                  <strong>{rangeNames[step] ?? step}</strong>: {rangeText(ranged).join(" · ")}
                </p>
              ))}
              {Object.entries(result.combined ?? {}).map(([step, summary]) => (
                <ul key={step} aria-label="Gộp các tệp">
                  {combineText(summary).map((text) => (
                    <li key={text}>{text}</li>
                  ))}
                </ul>
              ))}
              <SkippedFiles files={result.skipped ?? []} />
              {(result.exported?.length ?? 0) > 0 && (
                <ul className="run-stopped" aria-label="Tệp đã xuất">
                  {result.exported!.map((path) => (
                    <li key={path}>Đã xuất: {path}</li>
                  ))}
                </ul>
              )}
              {undecided.length > 0 && (
                <ul className="run-stopped" aria-label="Chưa đủ dữ liệu">
                  {undecided.map(({ nodeId, records, unit }) => (
                    <li key={nodeId}>
                      Bước “{nodes.find((n) => n.id === nodeId)?.label ?? nodeId}”: {formatNumber(records)}{" "}
                      {unit} {{ nhóm: "chưa đủ dữ liệu để kết luận", dòng: "chưa đủ dữ liệu để phân loại", mã: "chưa đủ dữ liệu để so" }[unit]}. Chọn bước đó ở “Xem kết quả của”.
                    </li>
                  ))}
                </ul>
              )}
              {stopped.length > 0 && (
                <ul className="run-stopped">
                  {stopped.map((node) => (
                    <li key={node.nodeId}>
                      Bước “{nodes.find((n) => n.id === node.nodeId)?.label ?? node.nodeId}”:{" "}
                      {stepErrorText(node) ?? (
                        <>
                          {node.status === "FAILED" ? "lỗi" : "thiếu dữ liệu"}
                          {node.errorCode && codes ? <> (mã <code>{node.errorCode}</code>)</> : null}
                        </>
                      )}
                    </li>
                  ))}
                </ul>
              )}
              {result.nodes.length > 0 && (
                <RunOnDiagram key={openDay} findings={findings} trial={!!draft} edges={edges} nodes={nodes} result={result} version={version} workflowKey={workflowKey} files={files} />
              )}
              {result.nodes.length === 0 && findings}
            </section>
          )}
        </ModalBody>

        {detailOf && oneFiles[detailOf.id] && (
          <FileDetailModal
            path={oneFiles[detailOf.id]!}
            schema={String(detailOf.params.schema)}
            schemaVersion={typeof detailOf.params.schema_version === "number" ? detailOf.params.schema_version : null}
            stepLabel={detailOf.label}
            onClose={() => setDetailOf(null)}
          />
        )}

        <ModalFooter>
          <Button variant="outline" disabled={running} onClick={close}>
            Đóng
          </Button>
          <span className="finding-sub dialog-foot-note" role="status">
            {progress
              ? `${progress}. Chạy xong mới đổi hoặc đóng được.`
              : draft
              ? "Tệp chỉ được đọc, không bị sửa. Chạy thử không lưu kết quả và không ghi vào Lịch sử."
              : "Tệp chỉ được đọc, không bị sửa. Lần chạy được lưu ghi lại mã SHA-256 của từng tệp; lưu khi tệp đã đổi thì bị từ chối."}
          </span>
          {byDay && running && (
            <Button
              variant="outline"
              disabled={stopping}
              onClick={() => {
                stop.current = true;
                setStopping(true);
              }}
            >
              {stopping ? "Sẽ dừng sau ngày này" : "Dừng sau ngày này"}
            </Button>
          )}
          <Button variant="default" disabled={!ready || locked || !!reading || runNext} onClick={start}>
            {running
              ? "Đang chạy…"
              : reading
              ? `Đang đọc ${formatNumber(reading.done)}/${formatNumber(reading.total)} tệp…`
              : `${draft ? "Chạy thử" : "Chạy"}${byDay ? ` ${formatNumber(toRun.length)} ngày` : ""}`}
          </Button>
        </ModalFooter>
        {waiting?.open && (
          <ConflictModal
            conflicts={waiting.conflicts}
            picks={orderPicks}
            onClose={() => setWaiting({ ...waiting, open: false })}
            onRun={(picks) => {
              setOrderPicks(picks);
              setWaiting({ ...waiting, open: false });
              void (byDay ? runDays(picks) : run(picks));
            }}
          />
        )}
        <ConfirmDialog
          open={askClose}
          onOpenChange={setAskClose}
          title="Đóng và bỏ kết quả?"
          confirmLabel="Bỏ kết quả"
          closeLabel="Ở lại"
          onConfirm={onClose}
        >
          Kết quả của {formatNumber(unsaved)} ngày chưa lưu sẽ mất.
        </ConfirmDialog>
      </ModalContent>
    </Dialog>
  );
}

const nodeStatusLabels: Record<WorkflowNodeRun["status"], string> = {
  SUCCEEDED: "Chạy xong",
  FAILED: "Lỗi",
  SKIPPED: "Bỏ qua",
  INSUFFICIENT_DATA: "Thiếu dữ liệu",
};

/** A step in words that tell it from others of its kind: "Ghép bảng · Đơn gốc". */
function stageName(node: WorkflowNode, names: Map<string, string>): string {
  const ref = stepRefOf(node, node.kind);
  const link = node.params.link as { name?: string } | undefined;
  const own = (node.kind === LINK_KIND ? link?.name : node.kind === CLASSIFY_KIND ? node.params.column_name : null) ?? (ref && stepRefName(ref, names));
  return own ? `${node.label} · ${String(own)}` : node.label;
}

/**
 * CR-022: the run on the diagram of the definition it ran; a picked
 * step shows its status, counts and its own findings on the right.
 */
function RunOnDiagram({
  findings,
  trial,
  edges,
  nodes,
  result,
  version,
  workflowKey,
  files,
}: {
  /** The table of every finding, part of the last result. */
  findings: ReactNode;
  /** Step id → the files picked for it: a file step shows what it read. */
  files: Record<string, string[]>;
  trial: boolean;
  edges: WorkflowGraph["edges"];
  nodes: WorkflowNode[];
  result: EditorRun;
  version: number;
  workflowKey: string;
}) {
  // Owner 24/12/2026: the last result shows at once; "" = it, else a step's id.
  const [stage, setStage] = useState("");
  const names = useStepNames(stepRefsKey(nodes));
  const rangeNames = rangeTitles(nodes, edges, (node) => {
    const ref = stepRefOf(node, node.kind);
    return ref ? stepRefName(ref, names) : "";
  });
  const [selected, setSelected] = useState<string | null>(null);
  const [zoom, setZoom] = useState<Zoom>(1);
  const stageId = useId();
  const graph: WorkflowGraph = {
    key: `run:${workflowKey}`,
    name: "kết quả chạy",
    description: null,
    version: { version, status: "DRAFT", origin: "USER", sha256: "", note: null, createdAt: "" },
    nodes,
    edges,
  };
  const steps = new Map<string, WorkflowNodeRun>(
    result.nodes.map((node, seq) => [
      node.nodeId,
      {
        seq,
        nodeId: node.nodeId,
        nodeKind: node.nodeKind,
        status: node.status,
        skipKind: null,
        skipNode: null,
        errorCode: node.errorCode,
        errorFile: node.errorFile,
        recordsIn: node.recordsIn,
        recordsOut: node.recordsOut,
        durationMs: 0,
        branches: node.branches,
        missingInputs: [],
        ruleCodes: node.ruleCodes,
      },
    ]),
  );
  const step = selected ? steps.get(selected) ?? null : null;
  const runLabel = trial ? "Lần chạy thử" : "Lần chạy";
  const label = nodes.find((node) => node.id === selected)?.label ?? selected;
  const picked = nodes.find((node) => node.id === selected) ?? null;
  const tables = { reconciles: result.reconciles, checks: result.checks };
  const head = headColumns(nodes);
  const stepName = (id: string) => {
    const node = nodes.find((n) => n.id === id);
    if (!node) {
      return id;
    }
    if (node.kind === "table.group" && Array.isArray(node.params.group_by)) {
      const columns = result.filters?.find((table) => table.nodeId === id)?.columns ?? [];
      const by = node.params.group_by.map((key) => columns.find((column) => column.key === key)?.label).filter(Boolean);
      return by.length > 0 ? `${node.label} · theo ${by.join(", ")}` : node.label;
    }
    return rangeNames[node.id] ?? stageName(node, names);
  };
  const verdicts = groupVerdicts(result.checkTables ?? [], result.nodes, result.findings);
  const staged = nodes.find((node) => node.id === stage);
  const stagedRun = steps.get(stage);
  const hasTables = result.reconciles.length > 0 || result.checks.length > 0 || !!findings;
  // Feedback 10/12/2026: the canvas takes the width; a step's details open in a dialog.
  return (
    <>
      <Field orientation="horizontal" className="my-3 max-w-[640px]">
        <FieldLabel htmlFor={stageId} className="shrink-0 whitespace-nowrap">
          Xem kết quả của
        </FieldLabel>
        <Select id={stageId} value={stage} onChange={(event) => setStage(event.target.value)}>
          <option value="">Kết quả cuối</option>
          {result.nodes.map((node, index) => (
            <option key={node.nodeId} value={node.nodeId}>
              {`${index + 1}. ${stepName(node.nodeId)}${node.status === "SUCCEEDED" ? "" : ` (${nodeStatusLabels[node.status]})`}`}
            </option>
          ))}
        </Select>
      </Field>
      <section aria-label="Kết quả đang xem">
        {staged && stagedRun ? (
          <StepResult key={stage} node={staged} step={stagedRun} runLabel={runLabel} result={result} files={files} head={head} />
        ) : (
          <>
            {verdicts.length > 0 && <GroupVerdicts verdicts={verdicts} counts={groupCounts(result.nodes)} stepName={stepName} />}
            <ResultTables results={tables} findings={findings} />
            {verdicts.length === 0 && !hasTables && (
              <p className="muted">Không có bảng kết quả nào. Chọn một bước ở trên để xem dữ liệu của bước đó.</p>
            )}
          </>
        )}
      </section>
      <div className="run-diagram" aria-label="Kết quả trên sơ đồ" role="group">
        <div className="wf-canvas-frame wf-run-stage">
          <WorkflowDiagram
            graph={graph}
            steps={steps}
            selected={selected}
            onSelect={(id) => setSelected(id === selected ? null : id)}
            zoom={zoom}
            onZoom={setZoom}
          />
          <ZoomControls zoom={zoom} onChange={setZoom} />
        </div>
      </div>
      <p className="muted">Bấm một bước trên sơ đồ để xem chi tiết của bước đó.</p>
      {step && picked && (
        <Dialog open onOpenChange={(open) => !open && setSelected(null)}>
          <ModalContent className="sm:max-w-[1180px]" aria-label="Kết quả của bước">
            <ModalHeader>
              <div>
                <p className="eyebrow">Chi tiết bước</p>
                <DialogTitle asChild>
                  <h3 className="mt-0.5 mb-0">{label}</h3>
                </DialogTitle>
              </div>
              <ModalCloseButton label="Đóng" />
            </ModalHeader>
            <ModalBody>
              <StepResult node={picked} step={step} runLabel={runLabel} result={result} files={files} head={head}>
                <StepSummary node={picked} nodes={nodes} edges={graph.edges} />
              </StepResult>
            </ModalBody>
          </ModalContent>
        </Dialog>
      )}
    </>
  );
}

/** What one step did in the run; `children`, in the step's own dialog, is what the step is set to do. */
function StepResult({
  node,
  step,
  runLabel,
  result,
  files,
  head,
  children,
}: {
  node: WorkflowNode;
  step: WorkflowNodeRun;
  runLabel: string;
  result: EditorRun;
  files: Record<string, string[]>;
  head: Set<string>;
  children?: ReactNode;
}) {
  const codes = useTechnicalView().allowed;
  const own = result.findings.filter((finding) => step.ruleCodes.includes(finding.ruleCode));
  return (
    <>
      {children ? (
          <div className="step-detail">
          {children}
          <section className="step-detail-run" aria-label={runLabel}>
          <h4 className="run-diagram-title">{runLabel}</h4>
          <dl className="wf-facts">
            <div>
              <dt>Trạng thái</dt>
              <dd>{nodeStatusLabels[step.status]}</dd>
            </div>
            {step.errorCode && (
              <div>
                <dt>Lỗi</dt>
                <dd>
                  {stepErrorText(step) ?? (codes ? <code>{step.errorCode}</code> : "Bước không chạy được")}
                </dd>
              </div>
            )}
            <div>
              <dt>Bản ghi</dt>
              <dd>
                vào {formatNumber(step.recordsIn)} · ra {formatNumber(step.recordsOut)}
              </dd>
            </div>
          </dl>
          </section>
          </div>
      ) : (
        <p className="finding-sub">
          {nodeStatusLabels[step.status]} · vào {formatNumber(step.recordsIn)} · ra {formatNumber(step.recordsOut)}
          {step.errorCode && <> · {stepErrorText(step) ?? (codes ? <code>{step.errorCode}</code> : "Bước không chạy được")}</>}
        </p>
      )}
      <BranchCounts branches={step.branches} />
      {step.ruleCodes.length > 0 && (
        <>
          <h4 className="run-diagram-title">Kết quả của bước: {formatNumber(own.length)}</h4>
          {own.length === 0 ? (
            <p className="muted">Không có chênh lệch cần kiểm tra ở bước này.</p>
          ) : (
            <ul className="run-diagram-findings">
              {own.slice(0, 200).map((finding, index) => (
                <li key={index}>
                  <Badge tone={severityTone(finding.severity)}>{severityLabels[finding.severity]}</Badge>{" "}
                  {finding.record ?? ""} · {finding.message}
                </li>
              ))}
            </ul>
          )}
        </>
      )}
      <ResultTables results={{ reconciles: result.reconciles, checks: result.checks }} step={{ nodeId: step.nodeId, ruleCodes: step.ruleCodes }} />
      {((node.kind === "table.filter" && !rangeColumn(node.kind, node.params)) || node.kind === "table.group" || node.kind === "table.totals" ||
        node.kind === CLASSIFY_KIND || node.kind === LINK_KIND) &&
        (() => {
          const kept = result.filters?.find((table) => table.nodeId === node.id);
          return kept ? (
            <FilterRows
              table={kept}
              grouped={node.kind === "table.group"}
              totals={node.kind === "table.totals"}
              classified={node.kind === CLASSIFY_KIND}
              linked={node.kind === LINK_KIND}
              head={head}
            />
          ) : null;
        })()}
      {(node.kind === COMBINE_KIND || rangeColumn(node.kind, node.params)) && (
        <StepTables
          tables={result.filters?.filter((table) => table.nodeId === node.id) ?? []}
          main={node.kind === COMBINE_KIND ? "Bảng đã gộp" : "Bảng sau khi lọc"}
          head={head}
        />
      )}
      {node.kind === "check.criteria" &&
        (() => {
          const checked = result.checkTables?.find((table) => table.nodeId === node.id);
          if (!checked) {
            return null;
          }
          return checked.results.some((r) => r.lines) ? (
            <CheckGroups check={checked} head={head} />
          ) : (
            <CheckRows check={checked} head={head} />
          );
        })()}
      {FILE_STEPS.has(node.kind) && files[node.id] && typeof node.params.schema === "string" && (
        <section aria-label="Dữ liệu đã đọc">
          <h4 className="run-diagram-title">Dữ liệu đã đọc</h4>
          <PickedFileRows
            key={node.id}
            paths={files[node.id]!}
            schema={node.params.schema}
            schemaVersion={typeof node.params.schema_version === "number" ? node.params.schema_version : null}
          />
        </section>
      )}
    </>
  );
}

const tableLabels: Record<string, string> = {
  duplicates: "Đơn trùng",
  keyless: "Trống mã đơn",
  outside: "Ngoài khoảng ngày",
  undated: "Trống hoặc sai ngày",
};

/** The table of a step that gives several lists, one at a time. */
function StepTables({ tables, main, head }: { tables: FilterTable[]; /** The name of its own table. */ main: string; head: Set<string> }) {
  const labels: Record<string, string> = { ...tableLabels, table: main };
  const [port, setPort] = useState("table");
  const shown = tables.find((table) => (table.port ?? "table") === port);
  if (tables.length === 0) {
    return null;
  }
  return (
    <>
      <Tabs value={port} onValueChange={setPort}>
        <TabsList aria-label="Các bảng của bước">
          {tables.map(({ port: of = "table", total }) => (
            <TabsTrigger key={of} value={of}>
              {labels[of]} ({formatNumber(total)})
            </TabsTrigger>
          ))}
        </TabsList>
      </Tabs>
      {shown &&
        (port === "duplicates" && shown.total === 0 ? (
          <p className="muted">Không có đơn trùng.</p>
        ) : (
          <FilterRows key={port} table={shown} title={labels[port]} head={head} />
        ))}
    </>
  );
}

/** The lines of a step's file; one of them at a time when it read several (CR-044 §3). */
function PickedFileRows({ paths, schema, schemaVersion }: { paths: string[]; schema: string; schemaVersion: number | null }) {
  const [path, setPath] = useState(paths[0]!);
  return (
    <>
      {paths.length > 1 && (
        <Select aria-label="Tệp đang xem" value={path} onChange={(event) => setPath(event.target.value)}>
          {paths.map((item) => (
            <option key={item} value={item}>
              {fileName(item)}
            </option>
          ))}
        </Select>
      )}
      <SourceRowsView key={path} path={path} schema={schema} schemaVersion={schemaVersion} />
    </>
  );
}

/**
 * What a "Kiểm tra" step read and each record's result, passed ones too
 * (owner, 11/12/2026). A file input shows its lines with a result column; a
 * reconciliation input shows each key, its table being on the "Đối soát" step.
 */
function CheckRows({ check, head }: { check: CheckTable; head: Set<string> }) {
  const [card, setCard] = useState<SourceRecord | null>(null);
  const [flaggedOnly, setFlaggedOnly] = useState(false);
  const [page, setPage] = useState(0);
  const [query, setQuery] = useState("");
  const flagged = check.results.filter((r) => r.severity).length;
  const unknown = check.results.filter((r) => r.outcome === "INSUFFICIENT_DATA").length;
  const lines = check.results.map((result, index) => ({ result, record: check.input?.rows[index] }));
  const found = lines.filter(
    ({ result, record }) =>
      (!flaggedOnly || result.severity || result.outcome === "INSUFFICIENT_DATA") &&
      matchesSearch(query, [
        ...(result.record.keys ?? []),
        ...Object.values(record?.cells ?? {}).flatMap((cell) => [cell.raw, sourceCellText(cell)]),
        rowsLabel(record?.group_rows ?? []),
      ]),
  );
  const shown = found.slice(page * PAGE_SIZE, (page + 1) * PAGE_SIZE);
  return (
    <section aria-label="Dữ liệu vào và kết quả">
      <h4 className="run-diagram-title">Dữ liệu vào và kết quả</h4>
      <p className="finding-sub">
        {check.input
          ? `Tệp ${check.input.fileName} · trang “${check.input.sheet}” · `
          : "Bảng của bước Đối soát · "}
        {formatNumber(check.total)} {check.input ? "dòng" : "mã"} được kiểm tra: {formatNumber(check.total - flagged - unknown)} đạt ·{" "}
        {formatNumber(flagged)} cần kiểm tra · {formatNumber(unknown)} chưa đủ dữ liệu
        {check.total > check.results.length && ` · hiện ${formatNumber(check.results.length)} dòng đầu`}
      </p>
      <div className="table-tools">
        <SearchBox
          value={query}
          onChange={(next) => {
            setQuery(next);
            setPage(0);
          }}
          label="Tìm trong dữ liệu vào"
          placeholder="Tìm mã, tên hàng, số tiền…"
        />
        <FilterMenu active={flaggedOnly ? 1 : 0}>
          <FilterSwitch
            label={`Chỉ dòng chưa đạt (${formatNumber(flagged + unknown)})`}
            checked={flaggedOnly}
            onChange={(on) => {
              setFlaggedOnly(on);
              setPage(0);
            }}
          />
        </FilterMenu>
      </div>
      {check.input ? (
        <RowsTable
          columns={check.input.columns}
          files={check.input.files}
          rows={shown.map((line) => line.record!).filter(Boolean)}
          marks={shown.map((line) => checkMark(line.result.outcome, line.result.severity))}
          caption="Các dòng bước Kiểm tra đã đọc và kết quả"
          onOpen={check.input.parts?.length ? setCard : undefined}
        />
      ) : (
        <div className="table-frame">
          <table>
            <caption className="sr-only">Các mã bước Kiểm tra đã đọc và kết quả</caption>
            <thead>
              <tr>
                <th scope="col">Kết quả</th>
                <th scope="col">Mã</th>
              </tr>
            </thead>
            <tbody>
              {shown.map(({ result }, index) => {
                const mark = checkMark(result.outcome, result.severity);
                return (
                  <tr key={index}>
                    <td className={`result-cell result-${mark.tone}`}>
                      {mark.symbol} {mark.label}
                    </td>
                    <td>
                      <CopyCode value={(result.record.keys ?? []).join(" · ")} />
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      )}
      <div className="table-pager">
        <span className="muted">{pageLabel(page * PAGE_SIZE, shown.length, found.length)}</span>
        <TablePager page={page} pageCount={Math.ceil(found.length / PAGE_SIZE)} onChange={setPage} label="Phân trang dữ liệu vào" />
      </div>
      {card && check.input && <OrderCard table={check.input} record={card} head={head} onClose={() => setCard(null)} />}
    </section>
  );
}

/**
 * CR-023: the lines a "Lọc bảng" step kept; CR-027: the table a "Gom nhóm"
 * step made, one line per group with its source rows and what it could not
 * place. A page at a time (first 500 only).
 */
function FilterRows({
  table,
  grouped = false,
  totals = false,
  classified = false,
  linked = false,
  title: given,
  head,
}: {
  table: FilterTable;
  /** Instead of the title of the step's kind. */
  title?: string;
  grouped?: boolean;
  totals?: boolean;
  /** CR-044 §5: every row with its class. */
  classified?: boolean;
  /** CR-044 §4: each left row with a row it matches. */
  linked?: boolean;
  head: Set<string>;
}) {
  const [card, setCard] = useState<SourceRecord | null>(null);
  const [page, setPage] = useState(0);
  const [query, setQuery] = useState("");
  const found = table.rows.filter((record) =>
    matchesSearch(query, [
      ...Object.values(record.cells).flatMap((cell) => [cell.raw, sourceCellText(cell)]),
      rowsLabel(record.group_rows ?? []),
    ]),
  );
  const shown = found.slice(page * PAGE_SIZE, (page + 1) * PAGE_SIZE);
  const title = given ? given : totals ? "Các tổng" : grouped ? "Bảng sau khi gom nhóm" : classified ? "Bảng sau khi phân loại" : linked ? "Bảng sau khi ghép" : "Bảng sau khi lọc";
  if (totals) {
    // CR-034: one record; its row is not an Excel row, each issue names its table.
    return (
      <section aria-label={title}>
        <h4 className="run-diagram-title">{title}</h4>
        <p className="finding-sub">Cộng mọi dòng của {table.fileName} · {formatNumber(table.columns.length)} tổng</p>
        {(table.issues?.length ?? 0) > 0 && <TableIssues issues={(table.issues ?? []).map((issue) => ({ ...issue, file: table.fileName }))} files={table.files} />}
        <RowsTable columns={table.columns} rows={table.rows} caption="Các tổng bước Tính tổng tạo ra" />
      </section>
    );
  }
  const lines = table.rows.reduce((sum, record) => sum + (record.group_rows?.length || 1), 0);
  return (
    <section aria-label={title}>
      <h4 className="run-diagram-title">{title}</h4>
      <p className="finding-sub">
        Tệp {table.fileName} · trang “{table.sheet}” · {formatNumber(table.columns.length)} cột ·{" "}
        {grouped ? `${formatNumber(table.total)} nhóm` : `${formatNumber(table.total)} dòng${classified || linked ? "" : " giữ lại"}`}
        {grouped && table.total === table.rows.length && ` từ ${formatNumber(lines)} dòng của tệp`}
        {table.filteredRows > 0 && ` · ${formatNumber(table.filteredRows)} dòng bị lọc`}
        {table.total > table.rows.length && ` · hiện ${formatNumber(table.rows.length)} ${grouped ? "nhóm" : "dòng"} đầu`}
      </p>
      {(table.issues?.length ?? 0) > 0 && (
        <TableIssues issues={(table.issues ?? []).map((issue) => ({ ...issue, file: table.fileName }))} files={table.files} />
      )}
      <SearchBox
        className="mb-3"
        value={query}
        onChange={(next) => {
          setQuery(next);
          setPage(0);
        }}
        label={grouped ? "Tìm trong bảng đã gom" : classified ? "Tìm trong bảng đã phân loại" : linked ? "Tìm trong bảng đã ghép" : "Tìm trong bảng đã lọc"}
        placeholder="Tìm mã, tên hàng, số tiền…"
      />
      <RowsTable
        columns={table.columns}
        rows={shown}
        files={table.files}
        caption={
          grouped
            ? "Các nhóm bước Gom dòng tạo ra"
            : classified
              ? "Các dòng và loại của từng dòng"
              : linked
                ? "Các dòng bước Dò và ghép bảng tạo ra"
                : "Các dòng bước Lọc dòng giữ lại"
        }
        onOpen={table.parts?.length ? setCard : undefined}
      />
      <div className="table-pager">
        <span className="muted">{pageLabel(page * PAGE_SIZE, shown.length, found.length)}</span>
        <TablePager
          page={page}
          pageCount={Math.ceil(found.length / PAGE_SIZE)}
          onChange={setPage}
          label="Phân trang bảng sau khi lọc"
        />
      </div>
      {card && <OrderCard table={table} record={card} head={head} onClose={() => setCard(null)} />}
    </section>
  );
}
