import { Bell, Copy, X } from "lucide-react";
import { IngameWhisperEvent } from "../../types/models";

interface WhisperToastStackProps {
  toasts: IngameWhisperEvent[];
  copiedId: string | null;
  onDismiss: (id: string) => void;
  onCopyReply: (whisper: IngameWhisperEvent) => void;
}

/** Floating bottom-right notification stack for incoming in-game Warframe whispers. */
export function WhisperToastStack({
  toasts,
  copiedId,
  onDismiss,
  onCopyReply,
}: WhisperToastStackProps) {
  if (toasts.length === 0) return null;

  return (
    <div className="toast-stack">
      {toasts.map((w) => (
        <div className="whisper-toast" key={w.id}>
          <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: 8 }}>
            <span
              style={{
                display: "inline-flex",
                alignItems: "center",
                gap: 6,
                fontSize: 12,
                fontWeight: 600,
                color: "#38bdf8",
              }}
            >
              <Bell size={13} /> Whisper from {w.sender}
            </span>
            <button
              type="button"
              style={{
                background: "none",
                border: "none",
                color: "var(--text-muted)",
                cursor: "pointer",
              }}
              onClick={() => onDismiss(w.id)}
            >
              <X size={13} />
            </button>
          </div>
          <div style={{ fontSize: 12, color: "var(--text-primary)" }}>{w.message}</div>
          <div style={{ display: "flex", justifyContent: "flex-end" }}>
            <button
              type="button"
              className="btn"
              style={{ padding: "3px 8px", fontSize: 11 }}
              onClick={() => onCopyReply(w)}
            >
              <Copy size={11} /> {copiedId === w.id ? "Copied /w" : `Copy /w ${w.sender}`}
            </button>
          </div>
        </div>
      ))}
    </div>
  );
}
