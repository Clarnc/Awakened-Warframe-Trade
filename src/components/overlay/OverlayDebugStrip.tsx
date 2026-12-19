import { Copy } from "lucide-react";
import { CachedItem, OverlayPriceCheckPayload } from "../../types/models";
import { RivenWeaponKind } from "../../utils/rivenGrading";

interface OverlayDebugStripProps {
  payload: OverlayPriceCheckPayload;
  debugMode: boolean;
  debugShowRawOcr: boolean;
  debugShowDiagnostics: boolean;
  isRivenMode: boolean;
  selectedItem: CachedItem | null;
  activeWeaponKind: RivenWeaponKind | null;
  rivenRank: number | null;
  posCount: number;
  negCount: number;
  showRawOcr: boolean;
  copiedId: string | null;
  onToggleRawOcr: () => void;
  onCopyBugSnapshot: () => void;
}

/** Collapsible developer diagnostics & raw OCR text footer (hidden when Debug Mode is off). */
export function OverlayDebugStrip({
  payload,
  debugMode,
  debugShowRawOcr,
  debugShowDiagnostics,
  isRivenMode,
  selectedItem,
  activeWeaponKind,
  rivenRank,
  posCount,
  negCount,
  showRawOcr,
  copiedId,
  onToggleRawOcr,
  onCopyBugSnapshot,
}: OverlayDebugStripProps) {
  if (!debugMode || (!debugShowRawOcr && !debugShowDiagnostics)) {
    return null;
  }

  return (
    <div
      style={{
        marginTop: 6,
        paddingTop: 6,
        borderTop: "1px dashed rgba(251, 191, 36, 0.35)",
        display: "flex",
        flexDirection: "column",
        gap: 5,
      }}
    >
      {debugShowDiagnostics && (
        <div
          style={{
            display: "flex",
            alignItems: "center",
            justifyContent: "space-between",
            gap: 6,
            flexWrap: "wrap",
            fontSize: 10,
            color: "#fbbf24",
          }}
        >
          <span style={{ fontFamily: "ui-monospace, monospace" }}>
            {payload.ocrPassUsed ?? "ocr"} • {payload.elapsedMs}ms
            {isRivenMode
              ? ` • ${activeWeaponKind ?? "?"} • R${rivenRank ?? "?"} • ${posCount}p${negCount}n`
              : selectedItem
                ? ` • ${selectedItem.slug}${payload.parsedCard?.detectedRank != null ? ` R${payload.parsedCard.detectedRank}` : ""}`
                : " • no match"}
          </span>
          <button
            type="button"
            className="btn"
            style={{ padding: "2px 6px", fontSize: 10 }}
            onClick={onCopyBugSnapshot}
          >
            <Copy size={10} /> {copiedId === "debug-snapshot" ? "Copied" : "Copy Bug Info"}
          </button>
        </div>
      )}

      {debugShowRawOcr && (
        <>
          <button
            type="button"
            className="muted"
            onClick={onToggleRawOcr}
            style={{
              background: "none",
              border: "none",
              cursor: "pointer",
              textAlign: "left",
              fontSize: 11,
              padding: 0,
            }}
          >
            {showRawOcr ? "Hide raw OCR text" : "Show raw OCR text"}
          </button>
          {showRawOcr && (
            <div className="card" style={{ padding: 8, fontSize: 10, fontFamily: "ui-monospace, monospace" }}>
              {payload.ocrLines.length > 0 ? payload.ocrLines.join(" | ") : "(empty OCR output)"}
            </div>
          )}
        </>
      )}
    </div>
  );
}
