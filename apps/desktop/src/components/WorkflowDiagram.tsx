import { useEffect, useLayoutEffect, useRef, useState } from "react";
import type { KeyboardEvent, PointerEvent } from "react";

import {
  NODE_HEIGHT,
  NODE_WIDTH,
  edgePath,
  formatDuration,
  layout,
  nodeStatusLabels,
  shorten,
  stepFamily,
} from "../lib/workflow";
import { fitZoom, svgSize } from "../lib/zoom";
import type { Zoom } from "../lib/zoom";
import { formatNumber } from "../lib/format";
import { fileLabels } from "../lib/plainWorkflow";
import type { WorkflowGraph, WorkflowNode, WorkflowNodeRun } from "../types";
import { useCanvasZoom } from "./ZoomControls";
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
  /** CR-019: opens at the scale that shows every step; Ctrl + wheel zooms. */
  onZoom?: (zoom: Zoom) => void;
  /** View mode: steps can be dragged to look around; nothing is saved. */
  movable?: boolean;
  /** Double click on a step (view mode: its settings, read-only). */
  onOpen?: (nodeId: string) => void;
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
    table: "Bảng",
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
  onZoom,
  movable = false,
  onOpen,
}: WorkflowDiagramProps) {
  const { boxes: laid, viewBox: base } = layout(graph);
  // View-mode moves, in drawing units; dropped when another graph opens.
  const [offsets, setOffsets] = useState<Map<string, { dx: number; dy: number }>>(new Map());
  const boxes = new Map(
    [...laid].map(([id, box]) => {
      const off = offsets.get(id);
      return [id, off ? { ...box, x: box.x + off.dx, y: box.y + off.dy } : box];
    }),
  );
  const nodeDrag = useRef<{ id: string; x: number; y: number; dx: number; dy: number; scale: number; moved: boolean } | null>(null);
  const badged = graph.nodes.some((node) => stepRefOf(node, node.kind) !== null);
  const stepNames = useStepNames(stepRefsKey(graph.nodes));
  // Room for the badge of a step on the bottom row.
  const viewBox = badged ? { ...base, height: base.height + BADGE_HEIGHT } : base;
  const statusOf = (id: string) => steps?.get(id)?.status ?? null;

  const frameRef = useRef<HTMLDivElement>(null);
  const touched = useRef(false);
  const anchor = useCanvasZoom(frameRef, zoom, onZoom, () => {
    touched.current = true;
  });

  // CR-019: each diagram opens showing all of its steps.
  const graphKey = `${graph.key}@${graph.version.version}`;
  useEffect(() => {
    touched.current = false;
    setOffsets(new Map());
  }, [graphKey]);
  const fitTo = viewBox.width + viewBox.height;
  useEffect(() => {
    const frame = frameRef.current;
    if (!frame || !onZoom || touched.current) {
      return;
    }
    const fit = fitZoom(viewBox.width, viewBox.height, frame.clientWidth, frame.clientHeight);
    if (zoom !== "fit" && zoom !== fit) {
      onZoom(fit);
    }
  }, [graphKey, fitTo]);

  // A zoom keeps the point under the pointer (or the middle) still.
  const previousZoom = useRef(zoom);
  useLayoutEffect(() => {
    const frame = frameRef.current;
    const before = previousZoom.current;
    previousZoom.current = zoom;
    if (!frame || before === zoom || before === "fit" || zoom === "fit") {
      return;
    }
    const ox = anchor.current?.ox ?? frame.clientWidth / 2;
    const oy = anchor.current?.oy ?? frame.clientHeight / 2;
    anchor.current = null;
    frame.scrollLeft = ((frame.scrollLeft + ox) * zoom) / before - ox;
    frame.scrollTop = ((frame.scrollTop + oy) * zoom) / before - oy;
  }, [zoom]);

  // Dragging the background moves the view (the scrollbars are hidden).
  const [pan, setPan] = useState<{ x: number; y: number; left: number; top: number } | null>(null);
  const startPan = (event: PointerEvent<HTMLDivElement>) => {
    const frame = frameRef.current;
    if (!frame || event.button !== 0 || (event.target as Element).closest(".wf-node")) {
      return;
    }
    frame.setPointerCapture?.(event.pointerId);
    setPan({ x: event.clientX, y: event.clientY, left: frame.scrollLeft, top: frame.scrollTop });
  };
  const movePan = (event: PointerEvent<HTMLDivElement>) => {
    const frame = frameRef.current;
    if (frame && pan) {
      frame.scrollLeft = pan.left - (event.clientX - pan.x);
      frame.scrollTop = pan.top - (event.clientY - pan.y);
    }
  };

  const handleKey = (event: KeyboardEvent<SVGGElement>, id: string) => {
    if (event.key === "Enter" || event.key === " ") {
      event.preventDefault();
      onSelect(id);
    }
  };

  return (
    <div
      ref={frameRef}
      className={`wf-canvas wf-canvas-view${pan ? " is-panning" : ""}`}
      onPointerDown={startPan}
      onPointerMove={movePan}
      onPointerUp={() => setPan(null)}
      onPointerCancel={() => setPan(null)}
    >
      <svg
        className="wf-svg"
        viewBox={`${viewBox.x} ${viewBox.y} ${viewBox.width} ${viewBox.height}`}
        style={svgSize(zoom, viewBox.width, viewBox.height)}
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
                  <title>{edge.branch || edge.dataLabel || `${edge.fromPort} → ${edge.toPort}`}</title>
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
          // CR-044: the branches it reads, above it: their wires leave the other step from one point.
          const branches = [...new Set(graph.edges.flatMap((e) => (e.toNode === node.id && e.branch ? [e.branch] : [])))];
          const spoken = step
            ? `${node.label}: ${nodeStatusLabels[step.status]}`
            : node.label;
          return (
            <g
              key={node.id}
              className={classes}
              style={movable ? { cursor: 'grab' } : undefined}
              data-family={stepFamily(node.kind)}
              transform={`translate(${box.x} ${box.y})`}
              role="button"
              tabIndex={0}
              aria-pressed={selected === node.id}
              aria-label={spoken}
              onClick={() => {
                // A drag ends with a click; it only selects when nothing moved.
                if (!nodeDrag.current?.moved) {
                  onSelect(node.id);
                }
                nodeDrag.current = null;
              }}
              onDoubleClick={() => onOpen?.(node.id)}
              onPointerDown={(event) => {
                if (!movable || event.button !== 0) {
                  return;
                }
                const svg = (event.currentTarget.ownerSVGElement as SVGSVGElement | null)?.getBoundingClientRect();
                const off = offsets.get(node.id) ?? { dx: 0, dy: 0 };
                nodeDrag.current = {
                  id: node.id,
                  x: event.clientX,
                  y: event.clientY,
                  ...off,
                  scale: svg && svg.width > 0 ? viewBox.width / svg.width : 1,
                  moved: false,
                };
                event.currentTarget.setPointerCapture(event.pointerId);
              }}
              onPointerMove={(event) => {
                const drag = nodeDrag.current;
                if (!drag || drag.id !== node.id) {
                  return;
                }
                const mx = event.clientX - drag.x;
                const my = event.clientY - drag.y;
                if (!drag.moved && Math.abs(mx) + Math.abs(my) < 4) {
                  return;
                }
                drag.moved = true;
                setOffsets((all) =>
                  new Map(all).set(node.id, { dx: drag.dx + mx * drag.scale, dy: drag.dy + my * drag.scale }),
                );
              }}
              onKeyDown={(event) => handleKey(event, node.id)}
            >
              {branches.length > 0 && (
                <text x="2" y="-6" className="wf-branch-label">
                  <title>{branches.join(", ")}</title>
                  {shorten(branches.join(", "), 34)}
                </text>
              )}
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
