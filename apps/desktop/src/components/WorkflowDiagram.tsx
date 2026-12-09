import type { KeyboardEvent } from "react";

import {
  NODE_HEIGHT,
  NODE_WIDTH,
  edgePath,
  formatDuration,
  layout,
  nodeStatusLabels,
  stepFamily,
} from "../lib/workflow";
import { svgSize } from "../lib/zoom";
import type { Zoom } from "../lib/zoom";
import { formatNumber } from "../lib/format";
import { fileLabels } from "../lib/plainWorkflow";
import type { WorkflowGraph, WorkflowNode, WorkflowNodeRun } from "../types";
import { BADGE_HEIGHT, StepBadge, stepRefOf, stepRefsKey, useStepNames } from "./StepBadge";

interface WorkflowDiagramProps {
  graph: WorkflowGraph;
  /** Step results of the selected run, by step id. */
  steps: Map<string, WorkflowNodeRun> | null;
  selected: string | null;
  onSelect: (nodeId: string) => void;
  /** Steps added or changed against a compared version (WF-041). */
  marks?: Map<string, "added" | "changed"> | null;
  /** Show step types and error codes (WF-FR-007). */
  technical?: boolean;
  /** WF-163: scale of the drawing. */
  zoom?: Zoom;
}

/** "Bước 2 · Hóa đơn ↔ báo cáo" → ["Bước 2", "Hóa đơn ↔ báo cáo"]. */
function splitLabel(node: WorkflowNode): [string, string] {
  const [head, ...rest] = node.label.split(" · ");
  if (rest.length > 0 && head) {
    return [head, rest.join(" · ")];
  }
  const family = node.kind.split(".")[0] ?? "";
  const kicker: Record<string, string> = {
    trigger: "Kích hoạt",
    source: "Nguồn",
    import: "Nhập tệp",
    reconcile: "Đối soát",
    check: "Kiểm tra",
    flow: "Luồng",
    output: "Kết quả",
    rule: "Quy tắc",
  };
  return [kicker[family] ?? family, node.label];
}

function detailLine(node: WorkflowNode, step: WorkflowNodeRun | undefined, technical: boolean): string {
  if (step) {
    const status = nodeStatusLabels[step.status];
    if (step.status === "SUCCEEDED") {
      return `${status} · ${formatNumber(step.recordsIn)} → ${formatNumber(step.recordsOut)} · ${formatDuration(step.durationMs)}`;
    }
    return step.errorCode && technical ? `${status} · ${step.errorCode}` : status;
  }
  const file = typeof node.params.file === "string" ? fileLabels[node.params.file] : undefined;
  return file ?? (technical ? node.kind : "");
}

/**
 * Read-only diagram of a workflow version (WF-030): steps at their saved
 * positions, connections labelled on hover with what travels on them.
 * With a run selected, each step shows its status, counts and duration.
 */
export function WorkflowDiagram({
  graph,
  steps,
  selected,
  onSelect,
  marks = null,
  technical = false,
  zoom = 1,
}: WorkflowDiagramProps) {
  const { boxes, viewBox: base } = layout(graph);
  const badged = graph.nodes.some((node) => stepRefOf(node, node.kind) !== null);
  const stepNames = useStepNames(stepRefsKey(graph.nodes));
  // Room for the badge of a step on the bottom row.
  const viewBox = badged ? { ...base, height: base.height + BADGE_HEIGHT } : base;
  const statusOf = (id: string) => steps?.get(id)?.status ?? null;

  const handleKey = (event: KeyboardEvent<SVGGElement>, id: string) => {
    if (event.key === "Enter" || event.key === " ") {
      event.preventDefault();
      onSelect(id);
    }
  };

  return (
    <div className="wf-canvas">
      <svg
        className="wf-svg"
        viewBox={`${viewBox.x} ${viewBox.y} ${viewBox.width} ${viewBox.height}`}
        {...svgSize(zoom, viewBox.width, viewBox.height)}
        role="group"
        aria-label={`Sơ đồ ${graph.name}, phiên bản ${graph.version.version}`}
      >
        <defs>
          <marker
            id="wf-arrow"
            viewBox="0 0 10 10"
            refX="9"
            refY="5"
            markerWidth="7"
            markerHeight="7"
            orient="auto-start-reverse"
          >
            <path d="M 0 0 L 10 5 L 0 10 z" className="wf-arrow" />
          </marker>
        </defs>

        <g aria-hidden="true">
          {graph.edges.map((edge) => {
            const from = boxes.get(edge.fromNode);
            const to = boxes.get(edge.toNode);
            if (!from || !to) {
              return null;
            }
            const target = statusOf(edge.toNode);
            const muted = target === "SKIPPED" || statusOf(edge.fromNode) === "SKIPPED";
            const touches = selected === edge.fromNode || selected === edge.toNode;
            const d = edgePath(from, to);
            return (
              <g key={`${edge.fromNode}.${edge.fromPort}-${edge.toNode}.${edge.toPort}`}>
                <path d={d} className={`wf-edge${muted ? " is-muted" : ""}${touches ? " is-focus" : ""}`} markerEnd="url(#wf-arrow)">
                  <title>{edge.dataLabel || `${edge.fromPort} → ${edge.toPort}`}</title>
                </path>
                {/* WF-167: data flowing from start to end; off for skipped edges and reduced motion. */}
                {!muted && <path d={d} className="wf-edge-flow" aria-hidden="true" />}
              </g>
            );
          })}
        </g>

        {graph.nodes.map((node) => {
          const box = boxes.get(node.id);
          if (!box) {
            return null;
          }
          const step = steps?.get(node.id);
          const [kicker, title] = splitLabel(node);
          const stepRef = stepRefOf(node, node.kind);
          const h = NODE_HEIGHT + (stepRef === null ? 0 : BADGE_HEIGHT);
          const status = step?.status ?? null;
          const classes = [
            "wf-node",
            node.isRule ? "is-rule" : "",
            status ? `is-${status.toLowerCase().replace("_", "-")}` : "",
            steps && !step ? "is-absent" : "",
            selected === node.id ? "is-selected" : "",
            marks?.get(node.id) ? `is-${marks.get(node.id)}` : "",
          ]
            .filter(Boolean)
            .join(" ");
          const spoken = step
            ? `${node.label}: ${nodeStatusLabels[step.status]}`
            : node.label;
          return (
            <g
              key={node.id}
              className={classes}
              data-family={stepFamily(node.kind)}
              transform={`translate(${box.x} ${box.y})`}
              role="button"
              tabIndex={0}
              aria-pressed={selected === node.id}
              aria-label={spoken}
              onClick={() => onSelect(node.id)}
              onKeyDown={(event) => handleKey(event, node.id)}
            >
              <rect width={NODE_WIDTH} height={h} rx="6" className="wf-node-box" />
              <rect width="5" height={h} rx="2" className="wf-node-band" />
              <text x="16" y="19" className="wf-node-kicker">
                {kicker}
              </text>
              <text x="16" y="38" className="wf-node-title">
                {title}
              </text>
              <text x="16" y="56" className="wf-node-detail">
                {detailLine(node, step, technical)}
              </text>
              {stepRef && <StepBadge y={NODE_HEIGHT - 4} stepRef={stepRef} names={stepNames} />}
            </g>
          );
        })}
      </svg>
    </div>
  );
}
