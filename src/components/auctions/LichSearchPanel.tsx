import { FormEvent, useMemo } from "react";
import { Copy, MessageSquare, RotateCcw, Search, Sparkles } from "lucide-react";
import { LichWeapon, MarketAuction } from "../../types/models";
import { formatExactDate, formatRelativeTime } from "../../utils/dashboardHelpers";
import { isSameIngameName } from "../../utils/rivenAuctions";
import { OwnListingBadge, StatusPill } from "../common/StatusPill";
import { TraitSelect } from "../common/TraitSelect";

const PROGENITOR_ELEMENTS = [
  "impact",
  "heat",
  "cold",
  "electricity",
  "toxin",
  "magnetic",
  "radiation",
] as const;

interface LichSearchPanelProps {
  inTauri: boolean;
  authIngameName?: string | null;
  auctionType: "lich" | "sister";
  weapons: LichWeapon[];
  loadingWeapons: boolean;
  weaponSlug: string;
  element: string;
  damageMin: string;
  ephemeraFilter: "any" | "yes" | "no";
  buyoutPolicy: string;
  statusFilter: "all" | "online" | "ingame";
  searching: boolean;
  totalCount: number;
  filteredResults: MarketAuction[];
  copiedId: string | null;
  onChangeAuctionType: (type: "lich" | "sister") => void;
  onChangeWeaponSlug: (slug: string) => void;
  onChangeElement: (el: string) => void;
  onChangeDamageMin: (val: string) => void;
  onChangeEphemeraFilter: (val: "any" | "yes" | "no") => void;
  onChangeBuyoutPolicy: (val: string) => void;
  onChangeStatusFilter: (val: "all" | "online" | "ingame") => void;
  onResetFilters: () => void;
  onSubmit: (e: FormEvent) => void;
  onCopyWhisper: (auction: MarketAuction) => void;
  onWhisperOnWfm: (auction: MarketAuction) => void;
}

/** Pure declarative search panel for Kuva Lich & Tenet Sister auctions. */
export function LichSearchPanel({
  inTauri,
  authIngameName,
  auctionType,
  weapons,
  loadingWeapons,
  weaponSlug,
  element,
  damageMin,
  ephemeraFilter,
  buyoutPolicy,
  statusFilter,
  searching,
  totalCount,
  filteredResults,
  copiedId,
  onChangeAuctionType,
  onChangeWeaponSlug,
  onChangeElement,
  onChangeDamageMin,
  onChangeEphemeraFilter,
  onChangeBuyoutPolicy,
  onChangeStatusFilter,
  onResetFilters,
  onSubmit,
  onCopyWhisper,
  onWhisperOnWfm,
}: LichSearchPanelProps) {
  const weaponOptions = useMemo(
    () => [
      { value: "", label: "Any Weapon" },
      ...weapons.map((w) => ({ value: w.urlName, label: w.itemName })),
    ],
    [weapons],
  );

  const weaponNameMap = useMemo(() => {
    const map = new Map<string, string>();
    for (const w of weapons) map.set(w.urlName, w.itemName);
    return map;
  }, [weapons]);

  return (
    <div style={{ display: "flex", flexDirection: "column", gap: 14 }}>
      <form
        className="card"
        onSubmit={onSubmit}
        style={{ display: "flex", flexDirection: "column", gap: 12 }}
      >
        <div style={{ display: "flex", gap: 8, alignItems: "center", flexWrap: "wrap" }}>
          <button
            type="button"
            className={`btn ${auctionType === "lich" ? "btn-primary" : ""}`}
            onClick={() => onChangeAuctionType("lich")}
          >
            Kuva Lich
          </button>
          <button
            type="button"
            className={`btn ${auctionType === "sister" ? "btn-primary" : ""}`}
            onClick={() => onChangeAuctionType("sister")}
          >
            Tenet Sister
          </button>
          {loadingWeapons && (
            <span className="muted" style={{ fontSize: 12 }}>
              Loading {auctionType === "sister" ? "Tenet" : "Kuva"} weapons...
            </span>
          )}
        </div>

        <div className="auction-search-stats-grid">
          <div className="field">
            <label>{auctionType === "sister" ? "Tenet Weapon" : "Kuva Weapon"}</label>
            <TraitSelect
              value={weaponSlug}
              options={weaponOptions}
              placeholder="Filter weapon..."
              onChange={onChangeWeaponSlug}
            />
          </div>

          <div className="field">
            <label>Element</label>
            <select
              className="select"
              value={element}
              onChange={(e) => onChangeElement(e.target.value)}
            >
              <option value="">Any</option>
              {PROGENITOR_ELEMENTS.map((el) => (
                <option key={el} value={el}>
                  {el.charAt(0).toUpperCase() + el.slice(1)}
                </option>
              ))}
            </select>
          </div>

          <div className="field">
            <label>Min Bonus Damage (%)</label>
            <input
              className="input"
              type="number"
              min={25}
              max={60}
              placeholder="25 – 60"
              value={damageMin}
              onChange={(e) => onChangeDamageMin(e.target.value)}
            />
          </div>

          <div className="field">
            <label>Ephemera</label>
            <select
              className="select"
              value={ephemeraFilter}
              onChange={(e) => onChangeEphemeraFilter(e.target.value as "any" | "yes" | "no")}
            >
              <option value="any">Any</option>
              <option value="yes">With Ephemera</option>
              <option value="no">No Ephemera</option>
            </select>
          </div>
        </div>

        <div
          style={{
            display: "flex",
            alignItems: "center",
            justifyContent: "space-between",
            flexWrap: "wrap",
            gap: 10,
          }}
        >
          <div style={{ display: "flex", gap: 8, alignItems: "center", flexWrap: "wrap" }}>
            <select
              className="select"
              style={{ padding: "5px 8px", fontSize: 12 }}
              value={buyoutPolicy}
              onChange={(e) => onChangeBuyoutPolicy(e.target.value)}
            >
              <option value="direct">Direct Sale Only</option>
              <option value="with">With Buyout</option>
              <option value="all">All Listings</option>
            </select>

            <select
              className="select"
              style={{ padding: "5px 8px", fontSize: 12 }}
              value={statusFilter}
              onChange={(e) =>
                onChangeStatusFilter(e.target.value as "all" | "online" | "ingame")
              }
            >
              <option value="ingame">In Game Only</option>
              <option value="online">Online &amp; In Game</option>
              <option value="all">All Sellers</option>
            </select>
          </div>

          <div style={{ display: "flex", gap: 8, alignItems: "center" }}>
            <button
              type="button"
              className="btn"
              onClick={onResetFilters}
              title="Reset all Lich/Sister search filters"
            >
              <RotateCcw size={13} /> Reset Filters
            </button>
            <button className="btn btn-primary" type="submit" disabled={!inTauri || searching}>
              <Search size={14} />
              {searching ? "Searching..." : `Search ${auctionType === "sister" ? "Sisters" : "Liches"}`}
            </button>
          </div>
        </div>
      </form>

      <div className="card" style={{ display: "flex", flexDirection: "column", gap: 10 }}>
        <strong style={{ fontSize: 14 }}>
          Results ({filteredResults.length}
          {filteredResults.length !== totalCount ? ` of ${totalCount}` : ""})
        </strong>
        {filteredResults.length === 0 ? (
          <p className="muted">
            {totalCount > 0
              ? "No Lich/Sister contracts match your current seller status filter."
              : "Pick optional filters and click Search to browse live Kuva Liches & Tenet Sisters."}
          </p>
        ) : (
          filteredResults.map((auction) => {
            const wSlug = auction.item.weapon_url_name ?? "";
            const weaponLabel =
              weaponNameMap.get(wSlug) ??
              wSlug
                .split("_")
                .filter(Boolean)
                .map((s) => s.charAt(0).toUpperCase() + s.slice(1))
                .join(" ");
            const price = auction.buyout_price ?? auction.starting_price;
            const mine = isSameIngameName(auction.owner?.ingame_name, authIngameName);

            return (
              <div
                key={auction.id}
                className="order-row"
                style={{
                  flexDirection: "column",
                  alignItems: "stretch",
                  gap: 6,
                  borderColor: mine ? "rgba(217, 181, 102, 0.65)" : undefined,
                  background: mine ? "rgba(217, 181, 102, 0.08)" : undefined,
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
                    <strong style={{ fontSize: 14 }}>{weaponLabel || "Adversary Contract"}</strong>
                    {auction.item.damage != null && (
                      <span className="badge ok" style={{ fontSize: 11 }}>
                        {auction.item.damage}%{" "}
                        {auction.item.element
                          ? auction.item.element.charAt(0).toUpperCase() +
                            auction.item.element.slice(1)
                          : ""}
                      </span>
                    )}
                    {auction.item.having_ephemera && (
                      <span
                        className="badge"
                        style={{
                          fontSize: 11,
                          color: "#c084fc",
                          borderColor: "rgba(192, 132, 252, 0.5)",
                          background: "rgba(192, 132, 252, 0.14)",
                        }}
                      >
                        <Sparkles size={10} /> {auction.item.ephemera || "Ephemera"}
                      </span>
                    )}
                    {auction.item.quirk && (
                      <span className="badge" style={{ fontSize: 10 }}>
                        {auction.item.quirk.replace(/_/g, " ")}
                      </span>
                    )}
                  </div>

                  <div style={{ display: "flex", alignItems: "center", gap: 12 }}>
                    <span className="plat" style={{ fontSize: 15 }}>
                      {price}p
                    </span>
                    {auction.owner?.ingame_name && (
                      <div
                        style={{
                          display: "flex",
                          flexDirection: "column",
                          alignItems: "flex-end",
                          gap: 6,
                        }}
                      >
                        <div style={{ display: "inline-flex", alignItems: "center", gap: 6 }}>
                          <span style={{ fontSize: 13, fontWeight: 600, color: "var(--text-primary)" }}>
                            {auction.owner.ingame_name}
                          </span>
                          {auction.owner.status && <StatusPill status={auction.owner.status} />}
                        </div>
                        {!mine && (
                          <div style={{ display: "flex", alignItems: "center", gap: 6 }}>
                            <button
                              type="button"
                              className="btn"
                              style={{ padding: "7px 12px", fontSize: 12.5 }}
                              onClick={() => onCopyWhisper(auction)}
                              title="Copy in-game /w whisper"
                            >
                              <Copy size={13} /> {copiedId === auction.id ? "Copied" : "Whisper"}
                            </button>
                            <button
                              type="button"
                              className="btn"
                              style={{ padding: "7px 12px", fontSize: 12.5 }}
                              onClick={() => onWhisperOnWfm(auction)}
                              title="Message on Warframe.market (opens in-app DM or WFM profile & copies message)"
                            >
                              <MessageSquare size={13} />{" "}
                              {copiedId === `wfm-${auction.id}` ? "Opened" : "WFM"}
                            </button>
                          </div>
                        )}
                      </div>
                    )}
                  </div>
                </div>

                <div
                  style={{
                    display: "flex",
                    alignItems: "center",
                    justifyContent: "space-between",
                    gap: 8,
                    fontSize: 12,
                  }}
                >
                  <div style={{ display: "flex", alignItems: "center", gap: 6, flexWrap: "wrap" }}>
                    {auction.owner?.last_seen && (
                      <span
                        className="muted"
                        style={{ fontSize: 11 }}
                        title={`Last seen online: ${formatExactDate(auction.owner.last_seen) ?? auction.owner.last_seen}`}
                      >
                        Seen {formatRelativeTime(auction.owner.last_seen)}
                      </span>
                    )}
                    {auction.created && (
                      <span
                        className="muted"
                        style={{ fontSize: 11 }}
                        title={`Posted: ${formatExactDate(auction.created) ?? auction.created}`}
                      >
                        {auction.owner?.last_seen ? "• " : ""}Posted {formatRelativeTime(auction.created)}
                      </span>
                    )}
                    {mine && <OwnListingBadge />}
                  </div>
                  {auction.note && (
                    <span
                      className="muted"
                      style={{
                        fontSize: 11,
                        maxWidth: 360,
                        overflow: "hidden",
                        textOverflow: "ellipsis",
                        whiteSpace: "nowrap",
                      }}
                    >
                      {auction.note}
                    </span>
                  )}
                </div>
              </div>
            );
          })
        )}
      </div>
    </div>
  );
}
