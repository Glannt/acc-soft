import { Maximize, Minus, Plus } from "lucide-react";
import { useEffect, useRef } from "react";
import type { RefObject } from "react";

import { zoomStep } from "../lib/zoom";
import { Button } from "./ui/button";
import type { Zoom } from "../lib/zoom";

/** WF-163: −, scale, +, fit; floats over the corner of a canvas. */
export function ZoomControls({ zoom, onChange }: { zoom: Zoom; onChange: (zoom: Zoom) => void }) {
  const out = zoomStep(zoom, -1);
  const into = zoomStep(zoom, 1);
  return (
    <div className="wf-zoom" role="group" aria-label="Thu phóng sơ đồ">
      <Button variant="ghost" size="icon-sm" aria-label="Thu nhỏ" title="Thu nhỏ" disabled={out === null} onClick={() => out && onChange(out)}>
        <Minus aria-hidden />
      </Button>
      <span className="wf-zoom-level" aria-live="polite">
        {zoom === "fit" ? "Vừa khung" : `${Math.round(zoom * 100)} %`}
      </span>
      <Button variant="ghost" size="icon-sm" aria-label="Phóng to" title="Phóng to" disabled={into === null} onClick={() => into && onChange(into)}>
        <Plus aria-hidden />
      </Button>
      <Button
        variant="ghost"
        size="icon-sm"
        className="aria-pressed:bg-accent aria-pressed:text-primary"
        aria-label="Vừa khung"
        title="Vừa khung"
        aria-pressed={zoom === "fit"}
        onClick={() => onChange(zoom === "fit" ? 1 : "fit")}
      >
        <Maximize aria-hidden />
      </Button>
    </div>
  );
}

/** Where a zoom asked from the keyboard or the wheel should stay put: a point of the frame, in pixels. */
export interface ZoomAnchor {
  ox: number;
  oy: number;
}

function typing(target: EventTarget | null): boolean {
  return target instanceof HTMLElement && (target.isContentEditable || /^(INPUT|TEXTAREA|SELECT)$/.test(target.tagName));
}

/**
 * CR-019: Ctrl + wheel zooms around the pointer; Ctrl + = / − zoom in and out,
 * Ctrl + 0 fits. Any wheel, key or pointer on the frame counts as the user
 * taking over the view (`onTouch`). Returns the point the next zoom keeps still.
 */
export function useCanvasZoom(
  frameRef: RefObject<HTMLElement | null>,
  zoom: Zoom,
  onChange: ((zoom: Zoom) => void) | undefined,
  onTouch?: () => void,
) {
  const anchor = useRef<ZoomAnchor | null>(null);
  const latest = useRef({ zoom, onChange, onTouch });
  latest.current = { zoom, onChange, onTouch };

  useEffect(() => {
    const frame = frameRef.current;
    if (!frame) {
      return;
    }
    const step = (direction: 1 | -1, at: ZoomAnchor | null) => {
      const next = zoomStep(latest.current.zoom, direction);
      if (next !== null && latest.current.onChange) {
        anchor.current = at;
        latest.current.onChange(next);
      }
    };
    const wheel = (event: WheelEvent) => {
      latest.current.onTouch?.();
      if (!event.ctrlKey && !event.metaKey) {
        return;
      }
      // Without this the webview zooms the whole page.
      event.preventDefault();
      const rect = frame.getBoundingClientRect();
      step(event.deltaY < 0 ? 1 : -1, { ox: event.clientX - rect.left, oy: event.clientY - rect.top });
    };
    const key = (event: KeyboardEvent) => {
      if (!(event.ctrlKey || event.metaKey) || event.altKey || typing(event.target) || !frame.isConnected) {
        return;
      }
      if (event.key === "=" || event.key === "+") {
        event.preventDefault();
        latest.current.onTouch?.();
        step(1, null);
      } else if (event.key === "-") {
        event.preventDefault();
        latest.current.onTouch?.();
        step(-1, null);
      } else if (event.key === "0" && latest.current.onChange) {
        event.preventDefault();
        anchor.current = null;
        latest.current.onChange("fit");
      }
    };
    const touch = () => latest.current.onTouch?.();
    frame.addEventListener("wheel", wheel, { passive: false });
    frame.addEventListener("pointerdown", touch, true);
    frame.addEventListener("dragenter", touch);
    window.addEventListener("keydown", key);
    return () => {
      frame.removeEventListener("wheel", wheel);
      frame.removeEventListener("pointerdown", touch, true);
      frame.removeEventListener("dragenter", touch);
      window.removeEventListener("keydown", key);
    };
  }, [frameRef]);

  return anchor;
}
