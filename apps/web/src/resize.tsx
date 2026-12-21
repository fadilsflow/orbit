import type { KeyboardEvent, PointerEvent } from "react";
import { useRef } from "react";

export function ResizeHandle({
  axis,
  label,
  value,
  min,
  max,
  step,
  onPreview,
  onCommit,
  onReset,
}: {
  axis: "x" | "y";
  label: string;
  value: number;
  min: number;
  max: number;
  step: number;
  onPreview: (amount: number, element: HTMLElement) => void;
  onCommit: (amount: number) => void;
  onReset: () => void;
}) {
  const drag = useRef<{ pointer: number; start: number; value: number; scale: number } | null>(
    null,
  );
  const end = (event: PointerEvent<HTMLDivElement>, cancel = false) => {
    const current = drag.current;
    if (!current || current.pointer !== event.pointerId) return;
    drag.current = null;
    delete event.currentTarget.dataset.dragging;
    if (cancel) onPreview(value, event.currentTarget);
    else onCommit(current.value);
  };
  const keydown = (event: KeyboardEvent<HTMLDivElement>) => {
    const key = event.key;
    const minus = axis === "x" ? "ArrowLeft" : "ArrowUp";
    const plus = axis === "x" ? "ArrowRight" : "ArrowDown";
    if (![minus, plus, "Home", "End", "Enter"].includes(key)) return;
    event.preventDefault();
    if (key === "Enter") onReset();
    else
      onCommit(
        key === "Home"
          ? min
          : key === "End"
            ? max
            : Math.min(
                max,
                Math.max(min, value + (key === minus ? -step : step) * (event.shiftKey ? 5 : 1)),
              ),
      );
  };
  const point = (event: PointerEvent<HTMLDivElement>) =>
    axis === "x" ? event.clientX : event.clientY;
  return (
    <div
      className={"resize-seam resize-" + axis}
      role="separator"
      tabIndex={0}
      aria-label={label}
      aria-orientation={axis === "x" ? "vertical" : "horizontal"}
      aria-valuenow={Math.round(value * (max <= 1 ? 100 : 1))}
      aria-valuemin={Math.round(min * (max <= 1 ? 100 : 1))}
      aria-valuemax={Math.round(max * (max <= 1 ? 100 : 1))}
      onDoubleClick={onReset}
      onKeyDown={keydown}
      onPointerDown={(event) => {
        if (event.button !== 0 || drag.current) return;
        const bounds = event.currentTarget.parentElement?.getBoundingClientRect();
        if (!bounds) return;
        event.preventDefault();
        drag.current = {
          pointer: event.pointerId,
          start: point(event),
          value,
          scale: max <= 1 ? (axis === "x" ? bounds.width : bounds.height) : 1,
        };
        event.currentTarget.dataset.dragging = "true";
        event.currentTarget.setPointerCapture(event.pointerId);
      }}
      onPointerMove={(event) => {
        const current = drag.current;
        if (!current || current.pointer !== event.pointerId) return;
        current.value = Math.min(
          max,
          Math.max(min, value + (point(event) - current.start) / current.scale),
        );
        onPreview(current.value, event.currentTarget);
      }}
      onPointerUp={(event) => end(event)}
      onPointerCancel={(event) => end(event, true)}
      onLostPointerCapture={(event) => end(event, true)}
    >
      <span />
    </div>
  );
}
