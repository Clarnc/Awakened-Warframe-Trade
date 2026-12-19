import { Copy, Gamepad2, Globe, MessageSquare, Star } from "lucide-react";
import type { DmHistoryEntry } from "../../../types/models";
import { formatExactDate, formatRelativeTime } from "../../../utils/dashboardHelpers";

interface DmHistoryPanelProps {
  dmHistory: DmHistoryEntry[];
  favSet: Set<string>;
  copiedId: string | null;
  onToggleFavorite: (nickname: string) => void;
  onCopyWhisper: (nickname: string) => void;
  onWhisperOnWfm: (nickname: string, message?: string, feedbackKey?: string) => void;
}

export function DmHistoryPanel({
  dmHistory,
  favSet,
  copiedId,
  onToggleFavorite,
  onCopyWhisper,
  onWhisperOnWfm,
}: DmHistoryPanelProps) {
  return (
    <div className="card section-stack">
      <div className="section-header-row">
        <strong style={{ fontSize: 13 }}>Recent Conversations &amp; In-Game Whispers</strong>
        <span className="muted" style={{ fontSize: 11 }}>
          Stores nicknames &amp; last contact date only
        </span>
      </div>

      {dmHistory.length === 0 ? (
        <p className="muted">
          No recent contacts yet. In-game whispers and Warframe.market DMs will appear here
          automatically.
        </p>
      ) : (
        <div style={{ display: "flex", flexDirection: "column", gap: 6 }}>
          {dmHistory.map((entry) => {
            const isIngame = entry.source === "ingame";
            const isFav = favSet.has(entry.nickname.toLowerCase()) || entry.isFavorite;
            const copyKey = `dm-w-${entry.nickname.toLowerCase()}`;
            const wfmKey = `wfm-hist-${entry.source}-${entry.nickname}`;
            return (
              <div
                key={`${entry.source}-${entry.nickname.toLowerCase()}`}
                className="order-row"
                style={{
                  borderLeft: isIngame
                    ? "3px solid var(--accent-cyan)"
                    : "3px solid var(--accent-primary)",
                }}
              >
                <div style={{ display: "flex", alignItems: "center", gap: 8, flexWrap: "wrap" }}>
                  <button
                    type="button"
                    className="icon-ghost-btn"
                    title={isFav ? "Remove from favorites" : "Add to favorites"}
                    onClick={() => onToggleFavorite(entry.nickname)}
                  >
                    <Star
                      size={14}
                      color={isFav ? "#fbbf24" : "var(--text-muted)"}
                      fill={isFav ? "#fbbf24" : "none"}
                    />
                  </button>
                  <strong style={{ fontSize: 13 }}>{entry.nickname}</strong>
                  <span
                    className="badge"
                    style={{
                      display: "inline-flex",
                      alignItems: "center",
                      gap: 4,
                    }}
                  >
                    {isIngame ? (
                      <>
                        <Gamepad2 size={10} /> In-Game Whisper
                      </>
                    ) : (
                      <>
                        <Globe size={10} /> Warframe.market
                      </>
                    )}
                  </span>
                </div>

                <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
                  <span
                    className="muted"
                    style={{ fontSize: 11 }}
                    title={formatExactDate(entry.lastUpdated)}
                  >
                    {formatRelativeTime(entry.lastUpdated) ?? entry.lastUpdated}
                  </span>
                  <button
                    type="button"
                    className="btn"
                    style={{ padding: "3px 8px", fontSize: 11 }}
                    onClick={() => onCopyWhisper(entry.nickname)}
                    title={`Copy /w ${entry.nickname}`}
                  >
                    <Copy size={11} /> {copiedId === copyKey ? "Copied" : "/w"}
                  </button>
                  <button
                    type="button"
                    className="btn"
                    style={{ padding: "3px 8px", fontSize: 11 }}
                    onClick={() => onWhisperOnWfm(entry.nickname, undefined, wfmKey)}
                    title="Message on Warframe.market in-app"
                  >
                    <MessageSquare size={11} /> {copiedId === wfmKey ? "Opened" : "WFM"}
                  </button>
                </div>
              </div>
            );
          })}
        </div>
      )}
    </div>
  );
}
