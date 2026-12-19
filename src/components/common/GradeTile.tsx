import { PositiveGradeSummary, StatGradeResult } from "../../utils/rivenGrading";

interface GradeTileProps {
  gradeRes: StatGradeResult | null;
  size?: "compact" | "standard" | "large";
  rankUnknown?: boolean;
}

/** Reusable color-coded Riven stat grade badge (`S`–`F`, `!`, or `—`). */
export function GradeTile({ gradeRes, size = "standard", rankUnknown = false }: GradeTileProps) {
  const baseClass = size === "compact" ? "overlay-grade-tile" : "grade-tile";
  const largeStyle = size === "large" ? { width: 40, height: 24, fontSize: 12 } : undefined;

  if (gradeRes?.status === "graded" && gradeRes.grade) {
    return (
      <span
        className={baseClass}
        title={gradeRes.tooltip}
        style={{
          ...largeStyle,
          color: gradeRes.color,
          border: `1px solid ${gradeRes.color}66`,
        }}
      >
        {gradeRes.grade}
      </span>
    );
  }

  if (gradeRes?.status === "invalid") {
    return (
      <span
        className={baseClass}
        title={gradeRes.tooltip}
        style={{
          ...largeStyle,
          color: "#fbbf24",
          background: "rgba(251, 191, 36, 0.12)",
          border: "1px solid rgba(251, 191, 36, 0.45)",
        }}
      >
        !
      </span>
    );
  }

  return (
    <span
      className={baseClass}
      title={gradeRes?.tooltip ?? "Stat tier unavailable"}
      style={{
        ...largeStyle,
        color: "var(--text-muted)",
        border: "1px solid rgba(148, 163, 184, 0.22)",
      }}
    >
      {rankUnknown ? "R?" : "—"}
    </span>
  );
}

interface AvgGradeBadgeProps {
  summary: PositiveGradeSummary;
  compact?: boolean;
}

/** Displays the combined average positive grade (`AVG A+`) for a Riven card. */
export function AvgGradeBadge({ summary, compact = false }: AvgGradeBadgeProps) {
  if (!summary.avgGrade) return null;
  return (
    <span
      className={compact ? "overlay-grade-tile" : "grade-tile"}
      title={summary.tooltip}
      style={{
        height: compact ? 20 : 26,
        padding: compact ? "0 5px" : "0 8px",
        fontSize: compact ? 10 : 11,
        color: summary.avgColor,
        border: `1px solid ${summary.avgColor}66`,
        gap: compact ? 3 : 4,
      }}
    >
      <span style={{ opacity: 0.7, fontWeight: 600, fontSize: compact ? 8.5 : 9 }}>AVG</span>
      {summary.avgGrade}
    </span>
  );
}
