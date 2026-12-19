import { useDebugBorderController } from "../controllers/useDebugBorderController";

export function DebugBorderView() {
  const { info, width: w, height: h } = useDebugBorderController();

  return (
    <div
      style={{
        width: "100vw",
        height: "100vh",
        position: "relative",
        pointerEvents: "none",
        userSelect: "none",
        overflow: "hidden",
      }}
    >
      <svg
        viewBox={`0 0 ${w} ${h}`}
        preserveAspectRatio="none"
        style={{ width: "100%", height: "100%", display: "block" }}
      >
        <rect
          x={2}
          y={2}
          width={w - 4}
          height={h - 4}
          fill="rgba(56, 189, 248, 0.04)"
          stroke="#38bdf8"
          strokeWidth={3}
          strokeDasharray="10 6"
        />

        {info?.detectedBox ? (
          <>
            <rect
              x={info.detectedBox.descBox.x}
              y={info.detectedBox.descBox.y}
              width={info.detectedBox.descBox.w}
              height={info.detectedBox.descBox.h}
              fill={
                info.detectedBox.isRivenBorder
                  ? "rgba(192, 132, 252, 0.08)"
                  : "rgba(52, 211, 153, 0.08)"
              }
              stroke={info.detectedBox.isRivenBorder ? "#c084fc" : "#34d399"}
              strokeWidth={3}
            />
            <rect
              x={info.detectedBox.capacityBox.x}
              y={info.detectedBox.capacityBox.y}
              width={info.detectedBox.capacityBox.w}
              height={info.detectedBox.capacityBox.h}
              fill="rgba(217, 181, 102, 0.08)"
              stroke="#d9b566"
              strokeWidth={2}
              strokeDasharray="4 3"
            />
          </>
        ) : info?.cardCenterX != null ? (
          <>
            <rect
              x={Math.max(0, info.cardCenterX - 105)}
              y={4}
              width={210}
              height={h - 8}
              fill="rgba(52, 211, 153, 0.06)"
              stroke="#34d399"
              strokeWidth={1.5}
              strokeDasharray="6 4"
            />
            <line
              x1={info.cardCenterX}
              y1={4}
              x2={info.cardCenterX}
              y2={h - 4}
              stroke="rgba(52, 211, 153, 0.45)"
              strokeWidth={1}
            />
          </>
        ) : null}

        {info?.footerRect && (
          <rect
            x={info.footerRect.x}
            y={info.footerRect.y}
            width={info.footerRect.w}
            height={info.footerRect.h}
            fill="rgba(192, 132, 252, 0.14)"
            stroke="#c084fc"
            strokeWidth={2}
          />
        )}

        {info && (
          <>
            <line
              x1={info.cursorX - 14}
              y1={info.cursorY}
              x2={info.cursorX + 14}
              y2={info.cursorY}
              stroke="#d9b566"
              strokeWidth={2}
            />
            <line
              x1={info.cursorX}
              y1={info.cursorY - 14}
              x2={info.cursorX}
              y2={info.cursorY + 14}
              stroke="#d9b566"
              strokeWidth={2}
            />
            <circle
              cx={info.cursorX}
              cy={info.cursorY}
              r={5}
              fill="none"
              stroke="#d9b566"
              strokeWidth={2}
            />
          </>
        )}
      </svg>

      <div
        style={{
          position: "absolute",
          top: 8,
          left: 8,
          background: "rgba(11, 14, 20, 0.85)",
          border: "1px solid rgba(56, 189, 248, 0.6)",
          borderRadius: 6,
          padding: "3px 8px",
          fontSize: 11,
          color: "#e7ecf5",
          display: "flex",
          gap: 8,
        }}
      >
        <span style={{ color: "#38bdf8", fontWeight: 600 }}>
          OCR Box {w}×{h}
        </span>
        {info?.ocrPassUsed && <span style={{ color: "#d9b566" }}>{info.ocrPassUsed}</span>}
        {info?.detectedBox ? (
          <span
            style={{
              color: info.detectedBox.isRivenBorder ? "#c084fc" : "#34d399",
              fontWeight: 600,
            }}
          >
            {info.detectedBox.isRivenBorder ? "RIVEN" : "MOD"} LOCKED (
            {Math.round(info.detectedBox.descBox.w)}×{Math.round(info.detectedBox.descBox.h)})
          </span>
        ) : info?.cardCenterX != null ? (
          <span style={{ color: "#34d399" }}>Card X: {Math.round(info.cardCenterX)}</span>
        ) : null}
      </div>
    </div>
  );
}
