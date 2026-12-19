import { ArrowUpRight, Copy, MessageSquare } from "lucide-react";
import {
  CachedItem,
  ItemSalesSummary,
  OverlayPriceCheckPayload,
  TopOrders,
  itemThumbUrl,
} from "../../types/models";
import { isSameIngameName } from "../../utils/rivenAuctions";
import { OwnListingBadge, StatusPill } from "../common/StatusPill";

interface OverlayItemPanelProps {
  payload: OverlayPriceCheckPayload;
  selectedItem: CachedItem;
  relatedItems: CachedItem[];
  topOrders: TopOrders | null;
  salesSummary: ItemSalesSummary | null;
  maxRankOnly: boolean;
  loading: boolean;
  copiedId: string | null;
  authIngameName?: string | null;
  onToggleMaxRank: () => void;
  onCreateOffer: () => void;
  onCopyWhisper: (orderId: string, seller: string, platinum: number) => void;
  onWhisperOnWfm: (
    orderId: string,
    seller: string,
    platinum: number,
    userId?: string | null,
  ) => void;
  onSelectMatch: (item: CachedItem) => void;
}

/** Price-check panel for standard tradeable Warframe items, mods, arcanes, and Prime parts. */
export function OverlayItemPanel({
  payload,
  selectedItem,
  relatedItems,
  topOrders,
  salesSummary,
  maxRankOnly,
  loading,
  copiedId,
  authIngameName,
  onToggleMaxRank,
  onCreateOffer,
  onCopyWhisper,
  onWhisperOnWfm,
  onSelectMatch,
}: OverlayItemPanelProps) {
  const thumb = itemThumbUrl(selectedItem.thumb);

  const bottomItems: CachedItem[] = [];
  const seen = new Set<string>();
  for (const item of [...relatedItems, ...payload.matches]) {
    if (!seen.has(item.id)) {
      seen.add(item.id);
      bottomItems.push(item);
    }
  }

  return (
    <>
      <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: 8 }}>
        <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
          {thumb && (
            <img
              src={thumb}
              alt=""
              width={30}
              height={30}
              style={{ objectFit: "contain", borderRadius: 4 }}
            />
          )}
          <div>
            <div style={{ display: "flex", alignItems: "center", gap: 6 }}>
              <strong style={{ fontSize: 14 }}>{selectedItem.name}</strong>
              {payload.parsedCard?.detectedRank != null && (
                <span className="badge ok">R{payload.parsedCard.detectedRank}</span>
              )}
            </div>
            {selectedItem.ducats ? (
              <div className="muted" style={{ fontSize: 11 }}>
                {selectedItem.ducats} Ducats
              </div>
            ) : null}
          </div>
        </div>

        <div style={{ display: "flex", alignItems: "center", gap: 6, flexShrink: 0 }}>
          {selectedItem.maxRank != null && (
            <button
              type="button"
              className={`btn ${maxRankOnly ? "btn-primary" : ""}`}
              style={{ padding: "3px 8px", fontSize: 11 }}
              onClick={onToggleMaxRank}
              disabled={loading}
            >
              {maxRankOnly ? "★ " : ""}Max R{selectedItem.maxRank}
            </button>
          )}
          <button
            type="button"
            className="btn btn-primary"
            style={{ padding: "3px 8px", fontSize: 11 }}
            onClick={onCreateOffer}
            title="Open Create Order in Dashboard pre-filled with this item"
          >
            Create Offer <ArrowUpRight size={12} />
          </button>
        </div>
      </div>

      {salesSummary && (
        <div
          className="order-row"
          style={{ padding: "6px 10px", fontSize: 12, background: "var(--bg-elevated)" }}
        >
          <span>
            <strong>
              Sold{salesSummary.modRank != null ? ` (R${salesSummary.modRank})` : ""}:
            </strong>{" "}
            <span style={{ color: "#34d399", fontWeight: 600 }}>{salesSummary.soldToday}</span> today
            • <span style={{ color: "#38bdf8", fontWeight: 600 }}>{salesSummary.soldWeek}</span> wk •{" "}
            <span style={{ color: "#d9b566", fontWeight: 600 }}>{salesSummary.soldMonth}</span> mo
          </span>
          {salesSummary.avgPrice24h != null && (
            <span className="plat">
              {salesSummary.avgPrice24h}p{" "}
              {salesSummary.avgPricePeriod && salesSummary.avgPricePeriod !== "24h"
                ? `${salesSummary.avgPricePeriod} avg`
                : "avg"}
            </span>
          )}
        </div>
      )}

      {topOrders && (
        <div style={{ display: "flex", flexDirection: "column", gap: 6 }}>
          <strong style={{ fontSize: 12, color: "#34d399" }}>Lowest Sellers</strong>
          {topOrders.sell.length === 0 ? (
            <span className="muted" style={{ fontSize: 12 }}>
              No online sellers{maxRankOnly ? " at Max Rank" : ""}.
            </span>
          ) : (
            topOrders.sell.slice(0, 5).map((order) => {
              const mine = isSameIngameName(order.user?.ingameName, authIngameName);
              return (
                <div
                  className="order-row"
                  key={order.id}
                  style={{
                    padding: "6px 8px",
                    fontSize: 12,
                    borderColor: mine ? "rgba(217, 181, 102, 0.65)" : undefined,
                    background: mine ? "rgba(217, 181, 102, 0.1)" : undefined,
                  }}
                >
                  <span style={{ display: "inline-flex", alignItems: "center", gap: 5, flexWrap: "wrap" }}>
                    <span style={{ fontWeight: mine ? 600 : 400 }}>
                      {order.user?.ingameName ?? "Unknown"}
                    </span>
                    {order.user?.status && <StatusPill status={order.user.status} />}
                    {mine && <OwnListingBadge />}
                    <span className="muted">
                      • x{order.quantity}
                      {order.rank != null ? ` R${order.rank}` : ""}
                    </span>
                  </span>
                  <div style={{ display: "flex", alignItems: "center", gap: 6 }}>
                    <span className="plat">{order.platinum}p</span>
                    {order.user?.ingameName && !mine && (
                      <>
                        <button
                          type="button"
                          className="btn"
                          style={{ padding: "2px 6px", fontSize: 11 }}
                          title="Copy in-game /w whisper"
                          onClick={() =>
                            onCopyWhisper(order.id, order.user!.ingameName, order.platinum)
                          }
                        >
                          <Copy size={11} /> {copiedId === order.id ? "✓" : "W"}
                        </button>
                        <button
                          type="button"
                          className="btn"
                          style={{ padding: "2px 6px", fontSize: 11 }}
                          title="Message on Warframe.market in-app"
                          onClick={() =>
                            onWhisperOnWfm(
                              order.id,
                              order.user!.ingameName,
                              order.platinum,
                              order.user?.id ?? null,
                            )
                          }
                        >
                          <MessageSquare size={11} />{" "}
                          {copiedId === `wfm-${order.id}` ? "✓" : "WFM"}
                        </button>
                      </>
                    )}
                  </div>
                </div>
              );
            })
          )}
        </div>
      )}

      {bottomItems.length > 1 && (
        <div style={{ display: "flex", flexWrap: "wrap", gap: 5, marginTop: 4 }}>
          {bottomItems.map((m) => (
            <button
              key={m.id}
              type="button"
              className={`btn ${selectedItem.id === m.id ? "btn-primary" : ""}`}
              style={{ padding: "3px 8px", fontSize: 11 }}
              onClick={() => onSelectMatch(m)}
            >
              {m.name}
            </button>
          ))}
        </div>
      )}
    </>
  );
}
