import { Coins, Sparkles, Star } from "lucide-react";
import { useRelicOverlayController } from "../controllers/useRelicOverlayController";

export function RelicOverlayView() {
  const { payload } = useRelicOverlayController();

  if (!payload || payload.rewards.length === 0) {
    return null;
  }

  return (
    <div
      style={{
        width: "100vw",
        height: "100vh",
        padding: 8,
        display: "flex",
        flexDirection: "column",
        gap: 6,
        background: "rgba(11, 14, 20, 0.92)",
        border: "1px solid rgba(217, 181, 102, 0.45)",
        borderRadius: 12,
        boxSizing: "border-box",
        pointerEvents: "none",
        userSelect: "none",
        overflow: "hidden",
      }}
    >
      <div
        style={{
          display: "flex",
          alignItems: "center",
          justifyContent: "space-between",
          fontSize: 11,
          padding: "0 4px",
        }}
      >
        <span
          style={{
            display: "inline-flex",
            alignItems: "center",
            gap: 5,
            color: "#e2e8f0",
            fontWeight: 700,
          }}
        >
          <Sparkles size={12} color="#7dd3fc" /> Relic Reward SMA &amp; Ducats
          {payload.isTest && (
            <span className="badge warn" style={{ fontSize: 9, padding: "1px 5px" }}>
              PREVIEW
            </span>
          )}
        </span>
        <span className="muted" style={{ fontSize: 10 }}>
          {payload.isTest ? "Auto-hides in 6s" : `Click-through • ${payload.elapsedMs}ms`}
        </span>
      </div>

      <div
        style={{
          display: "grid",
          gridTemplateColumns: `repeat(${Math.min(4, Math.max(1, payload.rewards.length))}, minmax(0, 1fr))`,
          gap: 8,
          flex: 1,
          minHeight: 0,
        }}
      >
        {payload.rewards.map((card, idx) => {
          const isBoth = card.isBest && card.isBestDucats;
          const isBestPlatOnly = card.isBest && !card.isBestDucats;
          const isBestDucatsOnly = card.isBestDucats && !card.isBest;

          const cardBackground = isBoth
            ? "linear-gradient(135deg, rgba(125, 211, 252, 0.22) 0%, rgba(226, 232, 240, 0.14) 48%, rgba(217, 181, 102, 0.24) 100%)"
            : isBestPlatOnly
              ? "linear-gradient(180deg, rgba(186, 230, 253, 0.2), rgba(125, 211, 252, 0.06))"
              : isBestDucatsOnly
                ? "linear-gradient(180deg, rgba(217, 181, 102, 0.2), rgba(217, 181, 102, 0.06))"
                : "rgba(24, 30, 44, 0.85)";

          const cardBorder = isBoth
            ? "1.5px solid #e2c77d"
            : isBestPlatOnly
              ? "1.5px solid rgba(186, 230, 253, 0.8)"
              : isBestDucatsOnly
                ? "1.5px solid rgba(217, 181, 102, 0.8)"
                : "1px solid rgba(148, 163, 184, 0.22)";

          const cardShadow = isBoth
            ? "inset 0 0 0 1px rgba(125, 211, 252, 0.45)"
            : undefined;

          return (
            <div
              key={`${card.slug}-${idx}`}
              style={{
                display: "flex",
                flexDirection: "column",
                justifyContent: "space-between",
                padding: "8px 10px",
                borderRadius: 9,
                background: cardBackground,
                border: cardBorder,
                boxShadow: cardShadow,
                overflow: "hidden",
              }}
            >
              <div
                style={{
                  display: "flex",
                  alignItems: "flex-start",
                  justifyContent: "space-between",
                  gap: 4,
                }}
              >
                <div
                  style={{
                    fontSize: 12,
                    fontWeight: 600,
                    color: card.isForma ? "#94a3b8" : "#f1f5f9",
                    lineHeight: 1.25,
                    overflow: "hidden",
                    display: "-webkit-box",
                    WebkitLineClamp: 2,
                    WebkitBoxOrient: "vertical",
                  }}
                >
                  {card.name}
                </div>
                {isBoth ? (
                  <span
                    style={{
                      display: "inline-flex",
                      alignItems: "center",
                      gap: 2,
                      fontSize: 8.5,
                      fontWeight: 800,
                      padding: "2px 5px",
                      borderRadius: 999,
                      color: "#0b0e14",
                      background: "linear-gradient(90deg, #bae6fd 0%, #e2e8f0 45%, #f5d78e 100%)",
                      flexShrink: 0,
                      whiteSpace: "nowrap",
                    }}
                  >
                    <Star size={8} fill="#0b0e14" /> BEST
                  </span>
                ) : isBestPlatOnly ? (
                  <span
                    style={{
                      display: "inline-flex",
                      alignItems: "center",
                      gap: 2,
                      fontSize: 8.5,
                      fontWeight: 800,
                      padding: "2px 5px",
                      borderRadius: 999,
                      color: "#0b0e14",
                      background: "linear-gradient(90deg, #e2e8f0, #bae6fd)",
                      flexShrink: 0,
                      whiteSpace: "nowrap",
                    }}
                  >
                    <Star size={8} fill="#0b0e14" /> PLAT
                  </span>
                ) : isBestDucatsOnly ? (
                  <span
                    style={{
                      display: "inline-flex",
                      alignItems: "center",
                      gap: 2,
                      fontSize: 8.5,
                      fontWeight: 800,
                      padding: "2px 5px",
                      borderRadius: 999,
                      color: "#0b0e14",
                      background: "#d9b566",
                      flexShrink: 0,
                      whiteSpace: "nowrap",
                    }}
                  >
                    <Coins size={8} /> DUCATS
                  </span>
                ) : null}
              </div>

              <div
                style={{
                  display: "flex",
                  alignItems: "center",
                  justifyContent: "space-between",
                  gap: 6,
                  marginTop: 5,
                }}
              >
                {card.isForma ? (
                  <span className="muted" style={{ fontSize: 11 }}>
                    Untradable
                  </span>
                ) : card.loading ? (
                  <span className="muted" style={{ fontSize: 11 }}>
                    Fetching SMA...
                  </span>
                ) : card.smaPlatinum != null ? (
                  <span style={{ display: "inline-flex", alignItems: "baseline", gap: 3 }}>
                    <span
                      style={{
                        fontSize: 19,
                        fontWeight: 800,
                        color: card.isBest ? "#e0f2fe" : "#cbd5e1",
                        textShadow: card.isBest ? "0 0 8px rgba(125, 211, 252, 0.55)" : undefined,
                        lineHeight: 1,
                      }}
                    >
                      {Math.round(card.smaPlatinum)}p
                    </span>
                    <span className="muted" style={{ fontSize: 9.5 }}>
                      SMA
                    </span>
                  </span>
                ) : (
                  <span className="muted" style={{ fontSize: 11 }}>
                    No SMA
                  </span>
                )}

                <div style={{ display: "flex", alignItems: "center", gap: 4 }}>
                  {card.vaulted && (
                    <span className="badge warn" style={{ fontSize: 9, padding: "1px 4px" }}>
                      V
                    </span>
                  )}
                  {card.ducats != null && card.ducats > 0 && (
                    <span
                      style={{
                        display: "inline-flex",
                        alignItems: "center",
                        gap: 2,
                        fontSize: 12.5,
                        fontWeight: 800,
                        color: card.isBestDucats ? "#fef08a" : "#f5d78e",
                        background: card.isBestDucats
                          ? "rgba(217, 181, 102, 0.3)"
                          : "rgba(217, 181, 102, 0.14)",
                        border: card.isBestDucats
                          ? "1px solid rgba(245, 215, 142, 0.8)"
                          : "1px solid rgba(217, 181, 102, 0.35)",
                        borderRadius: 6,
                        padding: "1px 6px",
                        lineHeight: 1.2,
                      }}
                    >
                      {card.ducats}d
                    </span>
                  )}
                </div>
              </div>
            </div>
          );
        })}
      </div>
    </div>
  );
}
