import { memo, useEffect, useLayoutEffect, useRef, useState } from "react";
import type { KeyboardEvent, MutableRefObject, PointerEvent } from "react";

import { NODE_WIDTH, shorten, stepFamily } from "../lib/workflow";
import { fitZoom, svgSize } from "../lib/zoom";
import type { Zoom } from "../lib/zoom";
import { fileLabels, portLabel, stepName } from "../lib/plainWorkflow";
import { useCanvasZoom } from "./ZoomControls";
import { BADGE_HEIGHT, StepBadge, stepRefOf, stepRefsKey, useStepNames } from "./StepBadge";
import { dropWire, outputsOf, specOf } from "../lib/workflowEditor";
import type { Definition, PortRef } from "../lib/workflowEditor";
import type { WorkflowCatalog } from "../types";

export type Selection = { kind: "node"; id: string } | { kind: "edge"; index: number } | null;

/** MIME type of a catalog item dragged from the palette. */

const HEADER = 46;
const PORT_GAP = 20;
const MARGIN = 40;

interface WorkflowCanvasProps {
  definition: Definition;
  catalog: WorkflowCatalog;
  selection: Selection;
  /** Steps and connections the validator reported. */
  /** Steps with problems, and the problems' messages. */
  problemNodes: Map<string, string[]>;
  problemEdges: Set<number>;
  /** Show step ids and port names instead of words (WF-FR-007). */
  technical: boolean;
  /** `open`: a deliberate pick (click without moving, Enter, a click on a wire) that shows the properties. */
  onSelect: (selection: Selection, open?: boolean) => void;
  /** A drag of a step starts (one undo entry per drag). */
  onMoveStart: () => void;
  onMove: (id: string, x: number, y: number) => void;
  onConnect: (from: PortRef, to: PortRef) => void;
  onDropKind: (kind: string, x: number, y: number) => void;
  onDelete: () => void;
  /** WF-163: scale of the drawing; pointer positions follow it (getScreenCTM). */
  zoom?: Zoom;
  /** CR-019: the canvas opens at the scale that shows every step, and Ctrl + wheel zooms. */
  onZoom?: (zoom: Zoom) => void;
  /** CR-019: filled with a function giving the middle of the visible area, in diagram units. */
  centerRef?: MutableRefObject<(() => { x: number; y: number }) | null>;
  /** Places a step of `kind` under a screen point; false when the point is off the canvas. */
  dropRef?: MutableRefObject<((clientX: number, clientY: number, kind: string) => boolean) | null>;
}

type Drag =
  | { kind: "move"; id: string; dx: number; dy: number; sx: number; sy: number; moved: boolean }
  | { kind: "pan"; x: number; y: number; left: number; top: number; moved: boolean }
  | { kind: "connect"; from: PortRef; x1: number; y1: number; x: number; y: number; over: { from: PortRef; to: PortRef } | null };

const height = (inputs: number, outputs: number, head: number) =>
  head + Math.max(inputs, outputs, 1) * PORT_GAP + 4;

const portY = (index: number, head: number) => head + index * PORT_GAP + PORT_GAP / 2 - 2;

const familyKicker: Record<string, string> = {
  trigger: "Kích hoạt",
  source: "Nguồn dữ liệu",
  import: "Nhập tệp",
  reconcile: "Đối soát",
  check: "Kiểm tra",
  table: "Bảng",
  rule: "Quy tắc",
  flow: "Luồng",
  output: "Kết quả",
};

/** The small line above a step title: the file it reads, or its family. */
function kicker(node: Definition["nodes"][number]): string {
  const file = typeof node.params.file === "string" ? fileLabels[node.params.file] : undefined;
  return file ?? familyKicker[node.type.split(".")[0] ?? ""] ?? "";
}

function curve(x1: number, y1: number, x2: number, y2: number): string {
  const bend = Math.max(40, Math.abs(x2 - x1) / 2);
  return `M ${x1} ${y1} C ${x1 + bend} ${y1}, ${x2 - bend} ${y2}, ${x2} ${y2}`;
}

/**
 * Editable diagram (WF-040). Mouse: drag a step to move it, drag from an
 * output port (right) to an input port (left) to connect, drop a step from
 * the palette. Keyboard: Tab to a step, arrows move it (Shift = further),
 * Delete removes the selected step or connection. Connecting by keyboard is
 * in the step panel.
 */
export const WorkflowCanvas = memo(function WorkflowCanvas(props: WorkflowCanvasProps) {
  const { definition, catalog, selection, problemNodes, problemEdges, technical, zoom = 1 } = props;
  const nameOf = (id: string) => {
    const found = definition.nodes.find((node) => node.id === id);
    return found ? stepName(found, catalog) : id;
  };
  const stepNames = useStepNames(stepRefsKey(definition.nodes.map((node) => ({ kind: node.type, params: node.params }))));
  const svgRef = useRef<SVGSVGElement>(null);
  const frameRef = useRef<HTMLDivElement>(null);
  const [drag, setDrag] = useState<Drag | null>(null);
  // CR-019: the visible frame, so the drawing always reaches past it.
  const [frame, setFrame] = useState({ w: 0, h: 0 });
  useEffect(() => {
    const element = frameRef.current;
    if (!element) {
      return;
    }
    const measure = () => setFrame({ w: element.clientWidth, h: element.clientHeight });
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(element);
    return () => observer.disconnect();
  }, []);

  const geometry = new Map(
    definition.nodes.map((node, index) => {
      const inputs = specOf(catalog, node.type)?.inputs.map((p) => p.name) ?? [];
      const outputs = outputsOf(catalog, node).map((p) => p.name);
      const x = node.position?.x ?? (index % 5) * 240;
      const y = node.position?.y ?? Math.floor(index / 5) * 140;
      const head = HEADER + (stepRefOf(node, node.type) === null ? 0 : BADGE_HEIGHT);
      return [
        node.id,
        {
          x,
          y,
          head,
          h: height(inputs.length, outputs.length, head),
          inputs,
          outputs,
        },
      ];
    }),
  );
  const boxes = [...geometry.values()];
  const left = Math.min(0, ...boxes.map((b) => b.x));
  const top = Math.min(0, ...boxes.map((b) => b.y));
  const right = Math.max(left + NODE_WIDTH, ...boxes.map((b) => b.x + NODE_WIDTH));
  const bottom = Math.max(top + 120, ...boxes.map((b) => b.y + b.h));
  // CR-019: at a fixed zoom the drawing reaches one visible frame past the
  // steps on every side, so it can be dragged and dropped on in any direction
  // and grows as steps move outward; "fit" shows just the steps.
  const scale = zoom === "fit" ? 1 : zoom;
  const padX = zoom === "fit" ? MARGIN : Math.max(MARGIN, frame.w / scale);
  const padY = zoom === "fit" ? MARGIN : Math.max(MARGIN, frame.h / scale);
  // While a step is dragged the drawing keeps its edges (moving them would
  // scroll the whole view under the pointer at every step); it only grows
  // when the step comes near an edge. They settle when the step is dropped.
  const frozen = useRef<{ minX: number; minY: number; width: number; tall: number } | null>(null);
  let minX = left - padX;
  let minY = top - padY;
  let width = right + padX;
  let tall = bottom + padY;
  if (drag?.kind === "move" && zoom !== "fit") {
    frozen.current ??= { minX, minY, width, tall };
    minX = Math.min(frozen.current.minX, left - MARGIN);
    minY = Math.min(frozen.current.minY, top - MARGIN);
    width = Math.max(frozen.current.width, right + MARGIN);
    tall = Math.max(frozen.current.tall, bottom + MARGIN);
    frozen.current = { minX, minY, width, tall };
  } else {
    frozen.current = null;
  }

  // CR-019: until the user scrolls, drags, zooms or adds a step, the view
  // follows the steps (they may still be loading); then it stays where they put it.
  const touched = useRef(false);
  const touch = () => {
    touched.current = true;
  };
  const anchor = useCanvasZoom(frameRef, zoom, props.onZoom, touch);

  // Opens at the scale that shows every step, as long as the user has not taken over.
  const onZoom = props.onZoom;
  const fit = fitZoom(right - left + 2 * MARGIN, bottom - top + 2 * MARGIN, frame.w, frame.h);
  useEffect(() => {
    if (!touched.current && frame.w > 0 && onZoom && zoom !== "fit" && zoom !== fit) {
      onZoom(fit);
    }
    // Only a new fit (steps loaded, frame resized) re-runs this; not the zoom itself.
  }, [fit, frame.w > 0]);

  // The steps in the middle of the frame, while the user has not taken over.
  const centerSteps = useRef(() => {});
  centerSteps.current = () => {
    const element = frameRef.current;
    if (element && zoom !== "fit" && !touched.current) {
      element.scrollLeft = ((left + right) / 2 - minX) * scale - element.clientWidth / 2;
      element.scrollTop = ((top + bottom) / 2 - minY) * scale - element.clientHeight / 2;
    }
  };
  // The drawing's scroll room is only known once it is laid out; center again then.
  useEffect(() => {
    const svg = svgRef.current;
    if (!svg) {
      return;
    }
    const observer = new ResizeObserver(() => centerSteps.current());
    observer.observe(svg);
    return () => observer.disconnect();
  }, []);

  const origin = useRef<{ x: number; y: number; scale: number } | null>(null);
  useLayoutEffect(() => {
    const element = frameRef.current;
    const previous = origin.current;
    if (!element || zoom === "fit" || frame.w === 0) {
      origin.current = null;
      return;
    }
    origin.current = { x: minX, y: minY, scale };
    if (!previous || !touched.current) {
      centerSteps.current();
      return;
    }
    // The drawing grew, shrank or zoomed: keep the same point under the pointer (or the middle).
    const ox = anchor.current?.ox ?? element.clientWidth / 2;
    const oy = anchor.current?.oy ?? element.clientHeight / 2;
    anchor.current = null;
    const x = previous.x + (element.scrollLeft + ox) / previous.scale;
    const y = previous.y + (element.scrollTop + oy) / previous.scale;
    element.scrollLeft = (x - minX) * scale - ox;
    element.scrollTop = (y - minY) * scale - oy;
  }, [minX, minY, scale, frame.w, frame.h, left, right, top, bottom]);

  // Keeps the drag when the pointer leaves the step; not every pointer can be captured.
  const capture = (pointerId: number) => {
    try {
      svgRef.current?.setPointerCapture(pointerId);
    } catch {
      // The drag still works while the pointer stays over the canvas.
    }
  };

  const toSvg = (clientX: number, clientY: number) => {
    const svg = svgRef.current;
    const matrix = svg?.getScreenCTM();
    if (!svg || !matrix) {
      return { x: clientX, y: clientY };
    }
    const point = new DOMPoint(clientX, clientY).matrixTransform(matrix.inverse());
    return { x: point.x, y: point.y };
  };

  if (props.centerRef) {
    props.centerRef.current = () => {
      touch();
      const rect = frameRef.current?.getBoundingClientRect();
      return rect ? toSvg(rect.left + rect.width / 2, rect.top + rect.height / 2) : { x: 0, y: 0 };
    };
  }

  const startMove = (event: PointerEvent<SVGGElement>, id: string) => {
    if (event.button !== 0) {
      return;
    }
    const box = geometry.get(id);
    if (!box) {
      return;
    }
    const point = toSvg(event.clientX, event.clientY);
    capture(event.pointerId);
    props.onSelect({ kind: "node", id });
    setDrag({ kind: "move", id, dx: point.x - box.x, dy: point.y - box.y, sx: event.clientX, sy: event.clientY, moved: false });
  };

  const startConnect = (event: PointerEvent<SVGCircleElement>, node: string, port: string, index: number) => {
    event.stopPropagation();
    const box = geometry.get(node);
    if (!box || event.button !== 0) {
      return;
    }
    const point = toSvg(event.clientX, event.clientY);
    capture(event.pointerId);
    setDrag({
      kind: "connect",
      from: { node, port },
      x1: box.x + NODE_WIDTH,
      y1: box.y + portY(index, box.head),
      x: point.x,
      y: point.y,
      over: null,
    });
  };

  const handleMove = (event: PointerEvent<SVGSVGElement>) => {
    if (!drag) {
      return;
    }
    if (drag.kind === "pan") {
      const element = frameRef.current;
      const dx = event.clientX - drag.x;
      const dy = event.clientY - drag.y;
      if (element) {
        element.scrollLeft = drag.left - dx;
        element.scrollTop = drag.top - dy;
      }
      if (!drag.moved && Math.abs(dx) + Math.abs(dy) > 3) {
        setDrag({ ...drag, moved: true });
      }
      return;
    }
    const point = toSvg(event.clientX, event.clientY);
    if (drag.kind === "move") {
      if (!drag.moved) {
        // A shake under 3 px is still a click.
        if (Math.abs(event.clientX - drag.sx) + Math.abs(event.clientY - drag.sy) <= 3) {
          return;
        }
        props.onMoveStart();
        setDrag({ ...drag, moved: true });
      }
      props.onMove(drag.id, point.x - drag.dx, point.y - drag.dy);
    } else {
      // CR-019: a wire over any part of a step lights the step up when it can take it.
      const nodeId = document
        .elementFromPoint(event.clientX, event.clientY)
        ?.closest("[data-node-id]")
        ?.getAttribute("data-node-id");
      const over =
        nodeId && nodeId !== drag.from.node ? dropWire(definition, catalog, drag.from, nodeId) : null;
      setDrag({ ...drag, x: point.x, y: point.y, over });
    }
  };

  const handleUp = (event: PointerEvent<SVGSVGElement>) => {
    if (drag?.kind === "connect") {
      // Pointer capture sends the event to the svg: find the port under it.
      const target = document
        .elementFromPoint(event.clientX, event.clientY)
        ?.closest("[data-in-port]") as SVGElement | null;
      const node = target?.getAttribute("data-node");
      const port = target?.getAttribute("data-in-port");
      const onPort = node && port && node !== drag.from.node ? dropWire(definition, catalog, drag.from, node, port) : null;
      const wire = onPort ?? drag.over;
      if (wire) {
        props.onConnect(wire.from, wire.to);
      }
    }
    if (drag?.kind === "move" && !drag.moved) {
      // A click on a step, not a drag, opens its properties.
      props.onSelect({ kind: "node", id: drag.id }, true);
    }
    if (drag?.kind === "pan" && !drag.moved) {
      // A click on empty space clears the selection.
      props.onSelect(null);
    }
    setDrag(null);
  };

  const handleNodeKey = (event: KeyboardEvent<SVGGElement>, id: string) => {
    const box = geometry.get(id);
    if (!box) {
      return;
    }
    const step = event.shiftKey ? 50 : 10;
    const moves: Record<string, [number, number]> = {
      ArrowLeft: [-step, 0],
      ArrowRight: [step, 0],
      ArrowUp: [0, -step],
      ArrowDown: [0, step],
    };
    const move = moves[event.key];
    if (move) {
      event.preventDefault();
      props.onMoveStart();
      props.onMove(id, box.x + move[0], box.y + move[1]);
    } else if (event.key === "Enter" || event.key === " ") {
      event.preventDefault();
      props.onSelect({ kind: "node", id }, true);
    } else if (event.key === "Delete" || event.key === "Backspace") {
      event.preventDefault();
      props.onSelect({ kind: "node", id });
      props.onDelete();
    }
  };

  // CR-019: the step list drags with the pointer, not HTML drag-and-drop,
  // which the desktop webview can refuse.
  if (props.dropRef) {
    props.dropRef.current = (clientX, clientY, kind) => {
      const frame = frameRef.current?.getBoundingClientRect();
      if (!frame || clientX < frame.left || clientX > frame.right || clientY < frame.top || clientY > frame.bottom) {
        return false;
      }
      touch();
      const point = toSvg(clientX, clientY);
      props.onDropKind(kind, point.x - NODE_WIDTH / 2, point.y - HEADER / 2);
      return true;
    };
  }

  return (
    <div
      ref={frameRef}
      className={`wf-canvas wf-canvas-edit${technical ? "" : " is-plain"}${drag?.kind === "pan" ? " is-panning" : ""}`}
    >
      <svg
        ref={svgRef}
        className="wf-svg"
        viewBox={`${minX} ${minY} ${width - minX} ${tall - minY}`}
        style={svgSize(zoom, width - minX, tall - minY)}
        role="group"
        aria-label="Sơ đồ đang sửa"
        onPointerMove={handleMove}
        onPointerUp={handleUp}
        onPointerCancel={() => setDrag(null)}
        onPointerDown={(event) => {
          // CR-019: dragging empty space moves the view.
          const element = frameRef.current;
          if (event.target === svgRef.current && event.button === 0 && element) {
            capture(event.pointerId);
            setDrag({
              kind: "pan",
              x: event.clientX,
              y: event.clientY,
              left: element.scrollLeft,
              top: element.scrollTop,
              moved: false,
            });
          }
        }}
      >
        <defs>
          <marker id="wf-edit-arrow" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="7" markerHeight="7" orient="auto">
            <path d="M 0 0 L 10 5 L 0 10 z" className="wf-arrow" />
          </marker>
        </defs>

        {definition.edges.map((edge, index) => {
          const from = geometry.get(edge.from.node);
          const to = geometry.get(edge.to.node);
          if (!from || !to) {
            return null;
          }
          // A class that is gone has no dot: its wire leaves from the step, not from another class.
          const out = from.outputs.indexOf(edge.from.port);
          const y = from.y + (out < 0 ? from.h / 2 : portY(out, from.head));
          const into = Math.max(0, to.inputs.indexOf(edge.to.port));
          const d = curve(from.x + NODE_WIDTH, y, to.x, to.y + portY(into, to.head));
          const selected = selection?.kind === "edge" && selection.index === index;
          return (
            <g key={`${index}-${edge.from.node}-${edge.to.node}`}>
              <path
                d={d}
                className={`wf-edge${selected ? " is-focus" : ""}${problemEdges.has(index) ? " is-problem" : ""}`}
                markerEnd="url(#wf-edit-arrow)"
              />
              <path d={d} className="wf-edge-flow" aria-hidden="true" />
              <path
                d={d}
                className="wf-edge-hit"
                onPointerDown={(event) => {
                  event.stopPropagation();
                  props.onSelect({ kind: "edge", index }, true);
                }}
              >
                <title>
                  {technical
                    ? `${edge.from.node}.${edge.from.port} → ${edge.to.node}.${edge.to.port}`
                    : `${nameOf(edge.from.node)} → ${nameOf(edge.to.node)}`}
                </title>
              </path>
            </g>
          );
        })}

        {definition.nodes.map((node) => {
          const box = geometry.get(node.id);
          const spec = specOf(catalog, node.type);
          if (!box) {
            return null;
          }
          const selected = selection?.kind === "node" && selection.id === node.id;
          const stepRef = stepRefOf(node, node.type);
          const classes = [
            "wf-node",
            "is-editable",
            node.type.startsWith("rule.") ? "is-rule" : "",
            selected ? "is-selected" : "",
            problemNodes.has(node.id) ? "is-problem" : "",
            drag?.kind === "connect" && drag.over?.to.node === node.id ? "is-drop-target" : "",
          ]
            .filter(Boolean)
            .join(" ");
          return (
            <g
              key={node.id}
              className={classes}
              data-family={stepFamily(node.type)}
              data-node-id={node.id}
              transform={`translate(${box.x} ${box.y})`}
              role="button"
              tabIndex={0}
              aria-pressed={selected}
              aria-label={`${technical ? `${spec?.label ?? node.type} (${node.id})` : stepName(node, catalog)}${problemNodes.has(node.id) ? ", có lỗi" : ""}`}
              onPointerDown={(event) => startMove(event, node.id)}
              onKeyDown={(event) => handleNodeKey(event, node.id)}
              onFocus={() => props.onSelect({ kind: "node", id: node.id })}
            >
              <rect width={NODE_WIDTH} height={box.h} rx="6" className="wf-node-box" />
              <rect width="5" height={box.h} rx="2" className="wf-node-band" />
              <text x="16" y="18" className="wf-node-kicker">
                {technical ? node.id : kicker(node)}
              </text>
              <text x="16" y="36" className="wf-node-title">
                {(spec?.label ?? node.type).replace(/^Bước \d · /, "")}
              </text>
              {problemNodes.has(node.id) && <title>{problemNodes.get(node.id)!.join("\n")}</title>}
              {problemNodes.has(node.id) && (
                // WF-133: a red dot and a word, not colour alone.
                <g className="wf-node-alert" aria-hidden="true">
                  <circle cx={NODE_WIDTH - 14} cy="14" r="4" />
                  <text x={NODE_WIDTH - 22} y="18" textAnchor="end">
                    Có lỗi
                  </text>
                </g>
              )}
              {stepRef && <StepBadge y={HEADER - 2} stepRef={stepRef} names={stepNames} />}
              {box.inputs.map((port, index) => (
                <g key={`in-${port}`} data-in-port={port} data-node={node.id} className="wf-port wf-port-in">
                  <circle cx="0" cy={portY(index, box.head)} r="9" className="wf-port-hit" />
                  <circle cx="0" cy={portY(index, box.head)} r="5" className="wf-port-dot" />
                  <text x="10" y={portY(index, box.head) + 3} className="wf-port-label">
                    {technical ? port : portLabel(node, port, catalog)}
                  </text>
                </g>
              ))}
              {box.outputs.map((port, index) => (
                <g key={`out-${port}`} className="wf-port wf-port-out">
                  {technical && (
                    <text x={NODE_WIDTH - 10} y={portY(index, box.head) + 3} className="wf-port-label" textAnchor="end">
                      {port}
                    </text>
                  )}
                  {!technical && box.outputs.length > 1 && (
                    // Two dots out: say which is which, outside the box (owner 11/12/2026).
                    <text x={NODE_WIDTH + 12} y={portY(index, box.head) + 3} className="wf-port-label">
                      {shorten(portLabel(node, port, catalog), 24)}
                    </text>
                  )}
                  <circle
                    cx={NODE_WIDTH}
                    cy={portY(index, box.head)}
                    r="9"
                    className="wf-port-hit"
                    onPointerDown={(event) => startConnect(event, node.id, port, index)}
                  >
                    <title>{`Kéo tới bước khác để nối (${portLabel(node, port, catalog)})`}</title>
                  </circle>
                  <circle cx={NODE_WIDTH} cy={portY(index, box.head)} r="5" className="wf-port-dot" />
                </g>
              ))}
            </g>
          );
        })}

        {drag?.kind === "connect" && (
          <path d={curve(drag.x1, drag.y1, drag.x, drag.y)} className="wf-edge wf-edge-draft" />
        )}
      </svg>
    </div>
  );
});
