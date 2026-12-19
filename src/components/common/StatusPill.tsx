import { resolvePlayerStatus } from "../../utils/rivenAuctions";

interface StatusPillProps {
  status?: string | null;
}

/** Compact color-coded player availability badge (`In Game`, `Online`, `Offline`). */
export function StatusPill({ status }: StatusPillProps) {
  const { kind, label } = resolvePlayerStatus(status);
  return (
    <span className={`status-pill ${kind}`} title={`Seller status: ${label}`}>
      <span className="status-dot" />
      {label}
    </span>
  );
}

/** Subtle gold badge marking listings that belong to the signed-in player. */
export function OwnListingBadge() {
  return <span className="you-badge">YOU</span>;
}
