import type { WorkflowState } from "@orbit/contracts/tasks";
import {
  Ban,
  Circle,
  CircleAlert,
  CircleCheck,
  CircleDashed,
  CircleDot,
  CircleEllipsis,
  CirclePause,
  CirclePlay,
  Flag,
  Timer,
} from "lucide-react";

const iconKey = (state: Pick<WorkflowState, "name" | "symbol"> | undefined): string => {
  const symbol = state?.symbol?.trim() ?? "";
  if (
    [
      "circle",
      "circle-dot",
      "circle-half",
      "circle-dashed",
      "circle-ellipsis",
      "circle-check",
      "timer",
      "flag",
      "circle-alert",
      "circle-pause",
      "circle-play",
      "circle-check-filled",
      "ban",
    ].includes(symbol)
  ) {
    return symbol;
  }
  if (symbol === "◌" || state?.name === "Backlog") return "circle-dashed";
  if (symbol === "◐" || state?.name === "In progress") return "circle-half";
  if (symbol === "◉" || state?.name === "Review") return "circle-check";
  if (symbol === "✓" || state?.name === "Done") return "circle-check-filled";
  return "circle";
};

export function StatusIcon({
  state,
  iconOverride,
  colorOverride,
  size = 15,
}: {
  state?: Pick<WorkflowState, "name" | "color" | "symbol"> | undefined;
  iconOverride?: string;
  colorOverride?: string;
  size?: number;
}) {
  const color = colorOverride ?? state?.color ?? "var(--color-muted)";
  const key = iconOverride ?? iconKey(state);
  const style = { color, width: size, height: size, flex: "none" as const };

  switch (key) {
    case "circle-half":
      return (
        <svg
          viewBox="0 0 24 24"
          fill="none"
          stroke={color}
          strokeWidth="2.2"
          style={style}
          aria-hidden="true"
        >
          <circle cx="12" cy="12" r="9" />
          <path d="M12 3v9" strokeLinecap="round" />
        </svg>
      );
    case "circle-check-filled":
      return (
        <svg viewBox="0 0 24 24" style={style} aria-hidden="true">
          <circle cx="12" cy="12" r="10" fill={color} />
          <path
            d="M8 12.5l2.7 2.7L16.2 9.5"
            fill="none"
            stroke="#181818"
            strokeWidth="2.3"
            strokeLinecap="round"
            strokeLinejoin="round"
          />
        </svg>
      );
    case "circle-dot":
      return <CircleDot style={style} />;
    case "circle-dashed":
      return <CircleDashed style={style} />;
    case "circle-ellipsis":
      return <CircleEllipsis style={style} />;
    case "circle-check":
      return <CircleCheck style={style} />;
    case "timer":
      return <Timer style={style} />;
    case "flag":
      return <Flag style={style} />;
    case "circle-alert":
      return <CircleAlert style={style} />;
    case "circle-pause":
      return <CirclePause style={style} />;
    case "circle-play":
      return <CirclePlay style={style} />;
    case "ban":
      return <Ban style={style} />;
    case "circle":
    default:
      return <Circle style={style} />;
  }
}
