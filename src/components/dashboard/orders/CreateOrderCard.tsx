import { FormEvent } from "react";
import { Activity, Plus, TrendingDown } from "lucide-react";
import type { AppSettings, CachedItem } from "../../../types/models";

interface CreateOrderCardProps {
  inTauri: boolean;
  appSettings: AppSettings;
  offerQuery: string;
  offerMatches: CachedItem[];
  offerItem: CachedItem | null;
  offerType: "sell" | "buy";
  offerPlatinum: string;
  offerQuantity: string;
  offerRank: string;
  creatingOrder: boolean;
  autoPricingMode: "undercut" | "sma" | null;
  autoPriceNote: string | null;
  smaOffsetSuffix: string;
  onOfferQueryChange: (q: string) => void;
  onSelectOfferItem: (item: CachedItem) => void;
  onOfferTypeChange: (t: "sell" | "buy") => void;
  onOfferPlatinumChange: (v: string) => void;
  onOfferQuantityChange: (v: string) => void;
  onOfferRankChange: (v: string) => void;
  onCreateOrder: (e: FormEvent) => void;
  onAutoPriceNewOrder: (mode: "undercut" | "sma") => void;
  onChangeSmaOffset: (offset: number) => void;
}

export function CreateOrderCard({
  inTauri,
  appSettings,
  offerQuery,
  offerMatches,
  offerItem,
  offerType,
  offerPlatinum,
  offerQuantity,
  offerRank,
  creatingOrder,
  autoPricingMode,
  autoPriceNote,
  smaOffsetSuffix,
  onOfferQueryChange,
  onSelectOfferItem,
  onOfferTypeChange,
  onOfferPlatinumChange,
  onOfferQuantityChange,
  onOfferRankChange,
  onCreateOrder,
  onAutoPriceNewOrder,
  onChangeSmaOffset,
}: CreateOrderCardProps) {
  return (
    <div className="card">
      <strong style={{ display: "block", marginBottom: 10, fontSize: 14 }}>Create New Order</strong>
      <form onSubmit={onCreateOrder} style={{ display: "flex", flexDirection: "column", gap: 10 }}>
        <div className="field">
          <label>Item (search local cache)</label>
          <input
            className="input"
            type="text"
            placeholder="Type item name (sync catalog first)..."
            value={offerQuery}
            onChange={(e) => onOfferQueryChange(e.target.value)}
          />
          {offerMatches.length > 0 && (
            <div className="item-list" style={{ maxHeight: 160, marginTop: 4 }}>
              {offerMatches.map((m) => (
                <button
                  type="button"
                  key={m.id}
                  className="item-row"
                  onClick={() => onSelectOfferItem(m)}
                >
                  <span>{m.name}</span>
                  <span className="muted">{m.slug}</span>
                </button>
              ))}
            </div>
          )}
        </div>

        <div className="inline-fields">
          <div className="field">
            <label>Type</label>
            <select
              className="select"
              value={offerType}
              onChange={(e) => onOfferTypeChange(e.target.value as "sell" | "buy")}
            >
              <option value="sell">Sell</option>
              <option value="buy">Buy</option>
            </select>
          </div>
          <div className="field">
            <label>Platinum</label>
            <input
              className="input"
              type="number"
              min={1}
              value={offerPlatinum}
              onChange={(e) => onOfferPlatinumChange(e.target.value)}
            />
          </div>
          <div className="field">
            <label>Quantity</label>
            <input
              className="input"
              type="number"
              min={1}
              value={offerQuantity}
              onChange={(e) => onOfferQuantityChange(e.target.value)}
            />
          </div>
          <div className="field">
            <label>Rank (optional)</label>
            <input
              className="input"
              type="number"
              min={0}
              placeholder="e.g. 0 or 10"
              value={offerRank}
              onChange={(e) => onOfferRankChange(e.target.value)}
            />
          </div>
        </div>

        <div
          style={{
            display: "flex",
            alignItems: "center",
            justifyContent: "space-between",
            gap: 8,
            flexWrap: "wrap",
          }}
        >
          <div style={{ display: "flex", alignItems: "center", gap: 6, flexWrap: "wrap" }}>
            <button
              className="btn btn-primary"
              type="submit"
              disabled={creatingOrder || !offerItem}
            >
              <Plus size={15} />
              {creatingOrder ? "Posting..." : "Post Order"}
            </button>
            <button
              type="button"
              className="btn"
              style={{ padding: "6px 10px", fontSize: 12 }}
              disabled={!inTauri || !offerItem || autoPricingMode !== null}
              onClick={() => onAutoPriceNewOrder("undercut")}
              title="Auto-fill platinum to match the lowest competing seller (or highest competing buyer)"
            >
              <TrendingDown size={13} />
              {autoPricingMode === "undercut" ? "Checking..." : "Auto: Undercut"}
            </button>
            <button
              type="button"
              className="btn"
              style={{ padding: "6px 10px", fontSize: 12 }}
              disabled={!inTauri || !offerItem || autoPricingMode !== null}
              onClick={() => onAutoPriceNewOrder("sma")}
              title={`Auto-fill platinum from Warframe.market's closed-trade SMA${smaOffsetSuffix}`}
            >
              <Activity size={13} />
              {autoPricingMode === "sma" ? "Checking..." : `Auto: SMA${smaOffsetSuffix}`}
            </button>
            <label
              style={{
                display: "inline-flex",
                alignItems: "center",
                gap: 5,
                fontSize: 11,
                color: "var(--text-muted)",
                background: "var(--bg-base)",
                border: "1px solid var(--border)",
                borderRadius: 8,
                padding: "3px 7px",
              }}
              title="SMA platinum adjustment (e.g. -2 to list 2p below SMA, +3 to list 3p above SMA)"
            >
              SMA ±
              <input
                className="input"
                type="number"
                min={-500}
                max={500}
                value={appSettings.smaPriceOffset}
                onChange={(e) => onChangeSmaOffset(Number(e.target.value))}
                style={{
                  width: 54,
                  padding: "2px 5px",
                  fontSize: 11,
                  textAlign: "right",
                }}
              />
              p
            </label>
          </div>
          {autoPriceNote && (
            <span className="badge ok" style={{ fontSize: 11 }}>
              {autoPriceNote}
            </span>
          )}
        </div>
      </form>
    </div>
  );
}
