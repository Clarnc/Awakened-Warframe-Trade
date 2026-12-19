import { ArrowRightLeft, RefreshCw, Search, Trash2 } from "lucide-react";
import { TradeHistoryEntry } from "../../types/models";
import { formatTradeTimestamp } from "../../utils/dashboardHelpers";

export interface TradeHistoryStats {
  total: number;
  salesCount: number;
  buysCount: number;
  earned: number;
  spent: number;
  net: number;
}

interface TradeHistoryTabProps {
  inTauri: boolean;
  loadingHistory: boolean;
  tradeHistory: TradeHistoryEntry[];
  filteredHistory: TradeHistoryEntry[];
  historyStats: TradeHistoryStats;
  historyFilter: "all" | "sell" | "buy" | "swap";
  historySearch: string;
  confirmClearHistory: boolean;
  onRefresh: () => void;
  onClearAll: () => void;
  onFilterChange: (f: "all" | "sell" | "buy" | "swap") => void;
  onSearchChange: (q: string) => void;
  onDeleteEntry: (id: number) => void;
}

/** Trade History & Platinum Analytics tab. */
export function TradeHistoryTab({
  inTauri,
  loadingHistory,
  tradeHistory,
  filteredHistory,
  historyStats,
  historyFilter,
  historySearch,
  confirmClearHistory,
  onRefresh,
  onClearAll,
  onFilterChange,
  onSearchChange,
  onDeleteEntry,
}: TradeHistoryTabProps) {
  return (
    <div style={{ display: "flex", flexDirection: "column", gap: 14 }}>
      <div className="topbar">
        <div>
          <h1>Trade History &amp; Analytics</h1>
          <p className="muted">
            Automatically recorded from Warframe&apos;s <code>EE.log</code> and manual{" "}
            <strong>Sold -1</strong> order actions
          </p>
        </div>
        <div style={{ display: "flex", gap: 8 }}>
          <button
            type="button"
            className="btn"
            disabled={!inTauri || loadingHistory}
            onClick={onRefresh}
          >
            <RefreshCw size={14} /> Refresh
          </button>
          {tradeHistory.length > 0 && (
            <button
              type="button"
              className={`btn ${confirmClearHistory ? "btn-primary" : ""}`}
              onClick={onClearAll}
              title="Clear all saved trade history entries"
            >
              <Trash2 size={14} />
              {confirmClearHistory ? "Confirm Clear All?" : "Clear All"}
            </button>
          )}
        </div>
      </div>

      <div style={{ display: "grid", gridTemplateColumns: "repeat(4, minmax(0, 1fr))", gap: 10 }}>
        <div className="card" style={{ padding: 12 }}>
          <div className="muted" style={{ fontSize: 11 }}>
            Total Trades
          </div>
          <div style={{ fontSize: 20, fontWeight: 700, marginTop: 4 }}>{historyStats.total}</div>
          <div className="muted" style={{ fontSize: 11, marginTop: 2 }}>
            {historyStats.salesCount} sold • {historyStats.buysCount} bought
          </div>
        </div>
        <div className="card" style={{ padding: 12 }}>
          <div className="muted" style={{ fontSize: 11 }}>
            Platinum Earned
          </div>
          <div style={{ fontSize: 20, fontWeight: 700, color: "#34d399", marginTop: 4 }}>
            +{historyStats.earned.toLocaleString()}p
          </div>
        </div>
        <div className="card" style={{ padding: 12 }}>
          <div className="muted" style={{ fontSize: 11 }}>
            Platinum Spent
          </div>
          <div style={{ fontSize: 20, fontWeight: 700, color: "#f87171", marginTop: 4 }}>
            -{historyStats.spent.toLocaleString()}p
          </div>
        </div>
        <div className="card" style={{ padding: 12 }}>
          <div className="muted" style={{ fontSize: 11 }}>
            Net Platinum
          </div>
          <div
            style={{
              fontSize: 20,
              fontWeight: 700,
              color: historyStats.net >= 0 ? "#d9b566" : "#f87171",
              marginTop: 4,
            }}
          >
            {historyStats.net >= 0 ? "+" : ""}
            {historyStats.net.toLocaleString()}p
          </div>
        </div>
      </div>

      <div className="card" style={{ display: "flex", flexDirection: "column", gap: 12 }}>
        <div
          style={{
            display: "flex",
            alignItems: "center",
            justifyContent: "space-between",
            gap: 10,
            flexWrap: "wrap",
          }}
        >
          <div style={{ display: "flex", gap: 6, flexWrap: "wrap" }}>
            {(["all", "sell", "buy", "swap"] as const).map((kind) => (
              <button
                key={kind}
                type="button"
                className={`btn ${historyFilter === kind ? "btn-primary" : ""}`}
                style={{ padding: "5px 11px", fontSize: 12 }}
                onClick={() => onFilterChange(kind)}
              >
                {kind === "all"
                  ? "All"
                  : kind === "sell"
                    ? "Sold"
                    : kind === "buy"
                      ? "Bought"
                      : "Swaps"}
              </button>
            ))}
          </div>
          <div className="search-bar" style={{ maxWidth: 280, padding: "5px 10px" }}>
            <Search size={14} color="#8b9bb4" />
            <input
              type="text"
              placeholder="Filter item or player IGN..."
              value={historySearch}
              onChange={(e) => onSearchChange(e.target.value)}
              style={{ fontSize: 12 }}
            />
          </div>
        </div>

        {loadingHistory ? (
          <p className="muted">Loading trade history...</p>
        ) : filteredHistory.length === 0 ? (
          <p className="muted">
            {tradeHistory.length === 0
              ? "No trades recorded yet. Complete a trade in Warframe (with EE.log detected) or click Sold -1 on any order in My Orders."
              : "No trades match your current filter."}
          </p>
        ) : (
          <div style={{ display: "flex", flexDirection: "column", gap: 8 }}>
            {filteredHistory.map((entry) => {
              const isSell = entry.tradeType === "sell";
              const isBuy = entry.tradeType === "buy";
              return (
                <div
                  key={entry.id}
                  className="order-row"
                  style={{
                    flexDirection: "column",
                    alignItems: "stretch",
                    gap: 8,
                    padding: "10px 12px",
                  }}
                >
                  <div
                    style={{
                      display: "flex",
                      alignItems: "center",
                      justifyContent: "space-between",
                      gap: 10,
                      flexWrap: "wrap",
                    }}
                  >
                    <div style={{ display: "flex", alignItems: "center", gap: 8, flexWrap: "wrap" }}>
                      <span
                        className={`badge ${isSell ? "ok" : isBuy ? "warn" : ""}`}
                        style={
                          !isSell && !isBuy
                            ? { color: "#c084fc", borderColor: "rgba(192, 132, 252, 0.45)" }
                            : undefined
                        }
                      >
                        {entry.tradeType.toUpperCase()}
                      </span>
                      <strong style={{ fontSize: 13 }}>{entry.itemName}</strong>
                      {entry.quantity > 1 && (
                        <span className="muted" style={{ fontSize: 12 }}>
                          ×{entry.quantity}
                        </span>
                      )}
                      {entry.counterpart && (
                        <span className="muted" style={{ fontSize: 12 }}>
                          • {entry.counterpart}
                        </span>
                      )}
                      <span className="badge" style={{ fontSize: 10 }}>
                        {entry.source === "ee_log" ? "EE.log" : "Manual"}
                      </span>
                      {entry.wfmSynced && (
                        <span className="badge ok" style={{ fontSize: 10 }}>
                          WFM Synced
                        </span>
                      )}
                    </div>

                    <div style={{ display: "flex", alignItems: "center", gap: 10 }}>
                      <span className="muted" style={{ fontSize: 11 }}>
                        {formatTradeTimestamp(entry.tradedAt)}
                      </span>
                      {entry.platinum > 0 ? (
                        <span
                          className="plat"
                          style={{
                            color: isSell ? "#34d399" : isBuy ? "#f87171" : "#d9b566",
                          }}
                        >
                          {isSell ? "+" : isBuy ? "-" : ""}
                          {entry.platinum}p
                        </span>
                      ) : (
                        <span className="muted" style={{ fontSize: 12 }}>
                          Item Swap
                        </span>
                      )}
                      <button
                        type="button"
                        className="btn"
                        style={{ padding: "3px 7px" }}
                        onClick={() => onDeleteEntry(entry.id)}
                        title="Remove trade history entry"
                      >
                        <Trash2 size={12} />
                      </button>
                    </div>
                  </div>

                  {(entry.offeredItems.length > 0 || entry.receivedItems.length > 0) && (
                    <div
                      style={{
                        display: "flex",
                        alignItems: "center",
                        gap: 8,
                        flexWrap: "wrap",
                        fontSize: 11,
                        paddingTop: 4,
                        borderTop: "1px solid rgba(148, 163, 184, 0.12)",
                      }}
                    >
                      <span className="muted">Gave:</span>
                      {entry.offeredItems.length === 0 ? (
                        <span className="muted">—</span>
                      ) : (
                        entry.offeredItems.map((it, idx) => (
                          <span key={`off-${idx}`} className="badge" style={{ fontSize: 11 }}>
                            {it.name}
                            {it.rank != null ? ` R${it.rank}` : ""}
                            {it.subtype ? ` [${it.subtype}]` : ""}
                            {it.quantity > 1 ? ` ×${it.quantity}` : ""}
                          </span>
                        ))
                      )}
                      <ArrowRightLeft size={12} color="#8b9bb4" />
                      <span className="muted">Received:</span>
                      {entry.receivedItems.length === 0 ? (
                        <span className="muted">—</span>
                      ) : (
                        entry.receivedItems.map((it, idx) => (
                          <span
                            key={`rec-${idx}`}
                            className="badge"
                            style={{ fontSize: 11, borderColor: "rgba(52, 211, 153, 0.3)" }}
                          >
                            {it.name}
                            {it.rank != null ? ` R${it.rank}` : ""}
                            {it.subtype ? ` [${it.subtype}]` : ""}
                            {it.quantity > 1 ? ` ×${it.quantity}` : ""}
                          </span>
                        ))
                      )}
                    </div>
                  )}
                </div>
              );
            })}
          </div>
        )}
      </div>
    </div>
  );
}
