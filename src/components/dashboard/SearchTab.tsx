import { ArrowUpRight, Copy, MessageSquare, RefreshCw, Search } from "lucide-react";
import { CachedItem, ItemSalesSummary, TopOrders, itemThumbUrl } from "../../types/models";
import { formatExactDate, formatRelativeTime } from "../../utils/dashboardHelpers";
import { isSameIngameName } from "../../utils/rivenAuctions";
import { OwnListingBadge, StatusPill } from "../common/StatusPill";

interface SearchTabProps {
  inTauri: boolean;
  syncing: boolean;
  query: string;
  results: CachedItem[];
  selectedItem: CachedItem | null;
  topOrders: TopOrders | null;
  salesSummary: ItemSalesSummary | null;
  maxRankOnly: boolean;
  orderLimit: number;
  loadingOrders: boolean;
  copiedId: string | null;
  authIngameName?: string | null;
  onSync: () => void;
  onQueryChange: (q: string) => void;
  onSelectItem: (item: CachedItem) => void;
  onToggleMaxRank: () => void;
  onChangeOrderLimit: (limit: number) => void;
  onCreateOffer: () => void;
  onCopyWhisper: (
    orderId: string,
    seller: string,
    itemName: string,
    platinum: number,
    isBuyFromSeller: boolean,
  ) => void;
  onWhisperOnWfm: (
    username: string,
    message?: string,
    feedbackKey?: string,
    userId?: string | null,
  ) => void;
}

/** Price Check tab: local catalog search + live Warframe.market v2 top sell/buy orders. */
export function SearchTab({
  inTauri,
  syncing,
  query,
  results,
  selectedItem,
  topOrders,
  salesSummary,
  maxRankOnly,
  orderLimit,
  loadingOrders,
  copiedId,
  authIngameName,
  onSync,
  onQueryChange,
  onSelectItem,
  onToggleMaxRank,
  onChangeOrderLimit,
  onCreateOffer,
  onCopyWhisper,
  onWhisperOnWfm,
}: SearchTabProps) {
  return (
    <>
      <div className="topbar">
        <div>
          <h1>Items</h1>
          <p className="muted">Instant item search with live Warframe.market v2 orders</p>
        </div>
        <button
          className="btn btn-primary"
          disabled={!inTauri || syncing}
          onClick={onSync}
        >
          <RefreshCw size={15} />
          {syncing ? "Syncing Catalog..." : "Sync Warframe.market Items"}
        </button>
      </div>

      <div className="search-bar">
        <Search size={16} color="#8b9bb4" />
        <input
          type="text"
          placeholder="Search items (e.g. Nikana Prime Set, Primed Continuity, Arcane Energize)..."
          value={query}
          onChange={(e) => onQueryChange(e.target.value)}
        />
      </div>

      <div className="split-grid">
        <div className="card">
          <div style={{ display: "flex", justifyContent: "space-between", marginBottom: 10 }}>
            <strong style={{ fontSize: 13 }}>Matches</strong>
            <span className="muted">{results.length} shown</span>
          </div>
          <div className="item-list">
            {results.length === 0 ? (
              <p className="muted">
                Type an item name to search Warframe.market items (click Sync above if searching for
                the first time).
              </p>
            ) : (
              results.map((item) => {
                const thumb = itemThumbUrl(item.thumb);
                return (
                  <button
                    key={item.id}
                    className={`item-row ${selectedItem?.id === item.id ? "selected" : ""}`}
                    onClick={() => onSelectItem(item)}
                  >
                    <span style={{ display: "flex", alignItems: "center", gap: 8 }}>
                      {thumb && (
                        <img
                          src={thumb}
                          alt=""
                          width={24}
                          height={24}
                          style={{ objectFit: "contain", borderRadius: 4 }}
                        />
                      )}
                      {item.name}
                    </span>
                    {item.ducats ? <span className="badge">{item.ducats}d</span> : null}
                  </button>
                );
              })
            )}
          </div>
        </div>

        <div className="card">
          {!selectedItem ? (
            <p className="muted">
              Select an item on the left to fetch live top sell &amp; buy orders.
            </p>
          ) : (
            <div style={{ display: "flex", flexDirection: "column", gap: 14 }}>
              <div className="topbar">
                <div>
                  <h2 style={{ fontSize: 17 }}>{selectedItem.name}</h2>
                  <span className="muted">slug: {selectedItem.slug}</span>
                </div>
                <div style={{ display: "flex", gap: 6, alignItems: "center" }}>
                  {selectedItem.vaulted && <span className="badge warn">Vaulted</span>}
                  {selectedItem.maxRank != null && (
                    <button
                      type="button"
                      className={`btn ${maxRankOnly ? "btn-primary" : ""}`}
                      style={{ padding: "5px 11px", fontSize: 12 }}
                      onClick={onToggleMaxRank}
                      disabled={loadingOrders}
                      title="Toggle to show only Max Rank offers and recently sold stats"
                    >
                      {maxRankOnly ? "★ " : ""}Max Rank {selectedItem.maxRank}
                    </button>
                  )}
                  <button
                    type="button"
                    className="btn btn-primary"
                    style={{ padding: "5px 11px", fontSize: 12 }}
                    onClick={onCreateOffer}
                    title="Pre-fill a new Warframe.market order for this item"
                  >
                    Create Offer <ArrowUpRight size={13} />
                  </button>
                </div>
              </div>

              {salesSummary && (
                <div
                  className="order-row"
                  style={{ background: "var(--bg-elevated)", padding: "8px 12px" }}
                >
                  <span style={{ fontSize: 13 }}>
                    <strong>
                      Sold{salesSummary.modRank != null ? ` (R${salesSummary.modRank})` : ""}:
                    </strong>{" "}
                    <span style={{ color: "#34d399", fontWeight: 600 }}>
                      {salesSummary.soldToday.toLocaleString()}
                    </span>{" "}
                    today •{" "}
                    <span style={{ color: "#38bdf8", fontWeight: 600 }}>
                      {salesSummary.soldWeek.toLocaleString()}
                    </span>{" "}
                    week •{" "}
                    <span style={{ color: "#d9b566", fontWeight: 600 }}>
                      {salesSummary.soldMonth.toLocaleString()}
                    </span>{" "}
                    month
                  </span>
                  {salesSummary.avgPrice24h != null && (
                    <span className="muted">
                      {salesSummary.avgPricePeriod ?? "24h"} Avg:{" "}
                      <span className="plat">{salesSummary.avgPrice24h}p</span>
                    </span>
                  )}
                </div>
              )}

              {loadingOrders ? (
                <p className="muted">Fetching orders from Warframe.market...</p>
              ) : topOrders ? (
                <>
                  <div
                    style={{
                      display: "flex",
                      alignItems: "center",
                      justifyContent: "space-between",
                      gap: 8,
                    }}
                  >
                    <span className="muted" style={{ fontSize: 11 }}>
                      Showing up to {orderLimit} sellers &amp; {orderLimit} buyers
                    </span>
                    <div style={{ display: "flex", gap: 4 }}>
                      {[5, 15, 30].map((lim) => (
                        <button
                          key={lim}
                          type="button"
                          className={`btn ${orderLimit === lim ? "btn-primary" : ""}`}
                          style={{ padding: "3px 8px", fontSize: 11 }}
                          disabled={loadingOrders}
                          onClick={() => onChangeOrderLimit(lim)}
                        >
                          Top {lim}
                        </button>
                      ))}
                    </div>
                  </div>
                  <div className="orders-grid">
                  {(
                    [
                      {
                        title: "Top Sellers (Lowest)",
                        color: "#34d399",
                        empty: "No active sellers online.",
                        list: topOrders.sell,
                        isBuyFromSeller: true,
                      },
                      {
                        title: "Top Buyers (Highest)",
                        color: "#38bdf8",
                        empty: "No active buyers online.",
                        list: topOrders.buy,
                        isBuyFromSeller: false,
                      },
                    ] as const
                  ).map((col) => (
                    <div key={col.title} style={{ display: "flex", flexDirection: "column", gap: 8 }}>
                      <strong style={{ fontSize: 13, color: col.color }}>{col.title}</strong>
                      {col.list.length === 0 ? (
                        <p className="muted">{col.empty}</p>
                      ) : (
                        col.list.map((order) => {
                          const mine = isSameIngameName(order.user?.ingameName, authIngameName);
                          return (
                            <div
                              className="order-row"
                              key={order.id}
                              style={{
                                borderColor: mine ? "rgba(217, 181, 102, 0.65)" : undefined,
                                background: mine ? "rgba(217, 181, 102, 0.1)" : undefined,
                              }}
                            >
                              <div>
                                <div style={{ display: "flex", alignItems: "center", gap: 6, flexWrap: "wrap" }}>
                                  <span style={{ fontWeight: mine ? 600 : 400 }}>
                                    {order.user?.ingameName ?? "Unknown"}
                                  </span>
                                  {order.user?.status && <StatusPill status={order.user.status} />}
                                  {mine && <OwnListingBadge />}
                                </div>
                                <span className="muted">
                                  Qty {order.quantity}
                                  {order.rank != null ? ` • R${order.rank}` : ""}
                                  {order.user?.lastSeen && (
                                    <span
                                      title={`Last seen online: ${formatExactDate(order.user.lastSeen) ?? order.user.lastSeen}`}
                                    >
                                      {` • Seen ${formatRelativeTime(order.user.lastSeen)}`}
                                    </span>
                                  )}
                                </span>
                              </div>
                              <div style={{ display: "flex", alignItems: "center", gap: 6 }}>
                                <span className="plat">{order.platinum}p</span>
                                {order.user?.ingameName && !mine && (
                                  <>
                                    <button
                                      type="button"
                                      className="btn"
                                      style={{ padding: "4px 8px" }}
                                      title="Copy in-game /w whisper"
                                      onClick={() =>
                                        onCopyWhisper(
                                          order.id,
                                          order.user!.ingameName,
                                          selectedItem.name,
                                          order.platinum,
                                          col.isBuyFromSeller,
                                        )
                                      }
                                    >
                                      <Copy size={13} />
                                      {copiedId === order.id ? "Copied" : "W"}
                                    </button>
                                    <button
                                      type="button"
                                      className="btn"
                                      style={{ padding: "4px 8px" }}
                                      title="Message on Warframe.market (opens in-app DM or WFM profile & copies message)"
                                      onClick={() => {
                                        const action = col.isBuyFromSeller ? "buy" : "sell";
                                        const msg = `Hi! I want to ${action}: "${selectedItem.name}" for ${order.platinum} platinum. (warframe.market)`;
                                        onWhisperOnWfm(
                                          order.user!.ingameName,
                                          msg,
                                          `wfm-${order.id}`,
                                          order.user?.id ?? null,
                                        );
                                      }}
                                    >
                                      <MessageSquare size={13} />
                                      {copiedId === `wfm-${order.id}` ? "Opened" : "WFM"}
                                    </button>
                                  </>
                                )}
                              </div>
                            </div>
                          );
                        })
                      )}
                    </div>
                  ))}
                  </div>
                </>
              ) : null}
            </div>
          )}
        </div>
      </div>
    </>
  );
}
