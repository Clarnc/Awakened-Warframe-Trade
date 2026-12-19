import { Ban } from "lucide-react";
import { OverlayPriceCheckPayload } from "../../types/models";

interface OverlayUntradablePanelProps {
  payload: OverlayPriceCheckPayload;
}

/** Displays a clear warning card when the hovered mod/item cannot be traded on Warframe.market. */
export function OverlayUntradablePanel({ payload }: OverlayUntradablePanelProps) {
  return (
    <div
      className="card"
      style={{
        borderColor: "rgba(248, 113, 113, 0.55)",
        background: "rgba(248, 113, 113, 0.1)",
        display: "flex",
        flexDirection: "column",
        gap: 6,
      }}
    >
      <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
        <Ban size={16} color="#f87171" />
        <strong style={{ fontSize: 14, color: "#fca5a5" }}>{payload.untradableName}</strong>
      </div>

      <div style={{ display: "flex", gap: 6, alignItems: "center" }}>
        <span
          className="badge"
          style={{ color: "#f87171", borderColor: "rgba(248, 113, 113, 0.45)" }}
        >
          UNTRADABLE
        </span>
        {payload.parsedCard?.category && (
          <span className="badge">{payload.parsedCard.category}</span>
        )}
      </div>

      <p className="muted" style={{ fontSize: 12, color: "#e7ecf5" }}>
        {payload.untradableReason ?? "This item cannot be traded on Warframe.market."}
      </p>

      {payload.parsedCard && payload.parsedCard.stats.length > 0 && (
        <div style={{ display: "flex", flexWrap: "wrap", gap: 5, marginTop: 4 }}>
          {payload.parsedCard.stats.map((stat, idx) => (
            <span key={idx} className="badge" style={{ color: "#e7ecf5" }}>
              {stat.positive ? "+" : ""}
              {stat.value}
              {stat.unit ?? ""} {stat.rawLabel}
            </span>
          ))}
        </div>
      )}
    </div>
  );
}
