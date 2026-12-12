/** WF-163: a canvas shown at a fixed scale, or scaled to fit its frame. */
export type Zoom = number | "fit";

export const ZOOM_STEPS = [0.25, 0.5, 0.75, 1, 1.25, 1.5, 2] as const;

/** The next step in or out; from "fit" it counts from 100 %. `null` = no further step. */
export function zoomStep(zoom: Zoom, direction: 1 | -1): number | null {
  const current = zoom === "fit" ? 1 : zoom;
  const next =
    direction > 0
      ? ZOOM_STEPS.find((step) => step > current)
      : [...ZOOM_STEPS].reverse().find((step) => step < current);
  return next ?? null;
}

/** Width and height of the svg: scaled content, or the whole frame (the viewBox keeps its shape). */
export function svgSize(zoom: Zoom, width: number, height: number) {
  return zoom === "fit" ? { width: "100%", height: "100%" } : { width: width * zoom, height: height * zoom };
}

/** Smallest scale a canvas opens at when its steps do not fit at 50 %. */
export const MIN_FIT_ZOOM = 0.25;

/**
 * The scale that shows the whole content in the frame, never above 100 %
 * (a small diagram is not blown up) and never below MIN_FIT_ZOOM.
 */
export function fitZoom(contentWidth: number, contentHeight: number, frameWidth: number, frameHeight: number): number {
  if (contentWidth <= 0 || contentHeight <= 0 || frameWidth <= 0 || frameHeight <= 0) {
    return 1;
  }
  const scale = Math.min(1, frameWidth / contentWidth, frameHeight / contentHeight);
  return Math.max(MIN_FIT_ZOOM, Math.floor(scale * 100) / 100);
}
