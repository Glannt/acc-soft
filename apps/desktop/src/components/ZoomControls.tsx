import { Maximize, Minus, Plus } from "lucide-react";

import { zoomStep } from "../lib/zoom";
import type { Zoom } from "../lib/zoom";

/** WF-163: −, scale, +, fit; floats over the corner of a canvas. */
export function ZoomControls({ zoom, onChange }: { zoom: Zoom; onChange: (zoom: Zoom) => void }) {
  const out = zoomStep(zoom, -1);
  const into = zoomStep(zoom, 1);
  return (
    <div className="wf-zoom" role="group" aria-label="Thu phóng sơ đồ">
      <button type="button" aria-label="Thu nhỏ" title="Thu nhỏ" disabled={out === null} onClick={() => out && onChange(out)}>
        <Minus size={15} aria-hidden />
      </button>
      <span className="wf-zoom-level" aria-live="polite">
        {zoom === "fit" ? "Vừa khung" : `${Math.round(zoom * 100)} %`}
      </span>
      <button type="button" aria-label="Phóng to" title="Phóng to" disabled={into === null} onClick={() => into && onChange(into)}>
        <Plus size={15} aria-hidden />
      </button>
      <button
        type="button"
        aria-label="Vừa khung"
        title="Vừa khung"
        aria-pressed={zoom === "fit"}
        onClick={() => onChange(zoom === "fit" ? 1 : "fit")}
      >
        <Maximize size={15} aria-hidden />
      </button>
    </div>
  );
}
