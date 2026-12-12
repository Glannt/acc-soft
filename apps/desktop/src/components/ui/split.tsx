import { useRef, useState } from "react";
import type { HTMLAttributes, PointerEvent as ReactPointerEvent } from "react";

/**
 * CR-019: two panes side by side with a handle between them. `share` is the
 * first pane's percentage, kept in localStorage under `key`; the handle drags,
 * takes ← / →, and a double click restores `initial`.
 */
export function useSplit(key: string, initial: number, min = 25, max = 75) {
  const [share, setShare] = useState(() => Number(localStorage.getItem(key)) || initial);
  const frameRef = useRef<HTMLDivElement>(null);
  const keep = (next: number) => {
    const clamped = Math.min(max, Math.max(min, Math.round(next)));
    setShare(clamped);
    localStorage.setItem(key, String(clamped));
  };
  const drag = (event: ReactPointerEvent<HTMLDivElement>) => {
    const box = frameRef.current?.getBoundingClientRect();
    if (!box || event.button !== 0) {
      return;
    }
    event.preventDefault();
    const move = (e: PointerEvent) => keep(((e.clientX - box.left) / box.width) * 100);
    const stop = () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", stop);
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", stop);
  };
  const handleProps: HTMLAttributes<HTMLDivElement> = {
    className: "dialog-split-handle",
    role: "separator",
    "aria-orientation": "vertical",
    "aria-label": "Kéo để đổi độ rộng hai khung",
    "aria-valuenow": share,
    "aria-valuemin": min,
    "aria-valuemax": max,
    tabIndex: 0,
    onPointerDown: drag,
    onDoubleClick: () => keep(initial),
    onKeyDown: (event) => {
      if (event.key === "ArrowLeft" || event.key === "ArrowRight") {
        event.preventDefault();
        keep(share + (event.key === "ArrowLeft" ? -5 : 5));
      }
    },
  };
  const columns = `minmax(0, ${share}fr) 8px minmax(0, ${100 - share}fr)`;
  return { share, frameRef, handleProps, columns };
}
