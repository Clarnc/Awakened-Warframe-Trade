import { ArrowUpRight, CheckSquare, Copy, MessageSquare, Search, Sparkles, Square } from "lucide-react";
import {
  CachedRivenAttribute,
  CachedRivenWeapon,
  MarketAuction,
  OverlayPriceCheckPayload,
  RivenDetectedStat,
} from "../../types/models";
import {
  evaluateAuctionGrades,
  formatRivenStatDisplay,
  isSameIngameName,
} from "../../utils/rivenAuctions";
import { RivenWeaponKind, StatGradeResult } from "../../utils/rivenGrading";
import { AvgGradeBadge, GradeTile } from "../common/GradeTile";
import { OwnListingBadge, StatusPill } from "../common/StatusPill";

export interface ToggleableStat extends RivenDetectedStat {
  enabled: boolean;
  /** User-editable numeric target for auction similarity filtering ("0" = match any value). */
  valueInput: string;
}

interface OverlayRivenPanelProps {
  payload: OverlayPriceCheckPayload;
  rivenWeapons: CachedRivenWeapon[];
  weaponMap: Map<string, CachedRivenWeapon>;
  attrMap: Map<string, CachedRivenAttribute>;
  activeWeaponKind: RivenWeaponKind | null;
  rivenWeaponSlug: string;
  rivenNameInput: string;
  rivenRank: number | null;
  rivenStats: ToggleableStat[];
  statGrades: (StatGradeResult | null)[];
  hasActiveValueFilter: boolean;
  rivenStatusFilter: "ingame" | "online" | "all";
  rivenPolicy: "direct" | "with" | "all";
  valueTolerancePct: number;
  searchingRivens: boolean;
  rivenAuctions: MarketAuction[];
  filteredRivenAuctions: MarketAuction[];
  copiedId: string | null;
  authIngameName?: string | null;
  onChangeRank: (rank: number | null) => void;
  onChangeWeapon: (slug: string) => void;
  onChangeName: (name: string) => void;
  onDecodeName: () => void;
  onSendToCreateAuction: () => void;
  onToggleStat: (idx: number) => void;
  onUpdateStatValue: (idx: number, raw: string) => void;
  onZeroAllValues: () => void;
  onChangeStatusFilter: (status: "ingame" | "online" | "all") => void;
  onChangePolicy: (policy: "direct" | "with" | "all") => void;
  onChangeTolerance: (pct: number) => void;
  onSearch: () => void;
  onCopyRivenWhisper: (auction: MarketAuction) => void;
  onWhisperRivenOnWfm: (auction: MarketAuction) => void;
}

/** Interactive Riven stat grader & live Warframe.market auction matcher inside the Overlay. */
export function OverlayRivenPanel({
  payload,
  rivenWeapons,
  weaponMap,
  attrMap,
  activeWeaponKind,
  rivenWeaponSlug,
  rivenNameInput,
  rivenRank,
  rivenStats,
  statGrades,
  hasActiveValueFilter,
  rivenStatusFilter,
  rivenPolicy,
  valueTolerancePct,
  searchingRivens,
  rivenAuctions,
  filteredRivenAuctions,
  copiedId,
  authIngameName,
  onChangeRank,
  onChangeWeapon,
  onChangeName,
  onDecodeName,
  onSendToCreateAuction,
  onToggleStat,
  onUpdateStatValue,
  onZeroAllValues,
  onChangeStatusFilter,
  onChangePolicy,
  onChangeTolerance,
  onSearch,
  onCopyRivenWhisper,
  onWhisperRivenOnWfm,
}: OverlayRivenPanelProps) {
  return (
    <div style={{ display: "flex", flexDirection: "column", gap: 10 }}>
      {/* Scanned Riven Header + Editable Stat Grader */}
      <div
        className="card"
        style={{
          padding: 10,
          borderColor: "rgba(192, 132, 252, 0.55)",
          background: "rgba(192, 132, 252, 0.08)",
          display: "flex",
          flexDirection: "column",
          gap: 8,
        }}
      >
        <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: 6 }}>
          <div style={{ display: "flex", alignItems: "center", gap: 5, flexWrap: "wrap" }}>
            <Sparkles size={14} color="#c084fc" />
            <strong style={{ fontSize: 13, color: "#e9d5ff" }}>Riven Auction Check</strong>
            <select
              aria-label="Riven Mod Rank"
              title={
                rivenRank != null
                  ? `Detected Riven Rank R${rivenRank} (click to adjust)`
                  : "Riven rank unreadable — select R0–R8 to grade stat tiers"
              }
              value={rivenRank == null ? "" : String(rivenRank)}
              onChange={(e) => {
                const v = e.target.value;
                onChangeRank(v === "" ? null : Number(v));
              }}
              style={{
                padding: "1px 5px",
                fontSize: 11,
                fontWeight: 600,
                borderRadius: 999,
                cursor: "pointer",
                background:
                  rivenRank != null
                    ? "rgba(52, 211, 153, 0.16)"
                    : "rgba(251, 191, 36, 0.16)",
                color: rivenRank != null ? "#34d399" : "#fbbf24",
                border:
                  rivenRank != null
                    ? "1px solid rgba(52, 211, 153, 0.45)"
                    : "1px solid rgba(251, 191, 36, 0.45)",
              }}
            >
              <option value="" style={{ background: "#141822", color: "#fbbf24" }}>
                R?
              </option>
              {[8, 7, 6, 5, 4, 3, 2, 1, 0].map((r) => (
                <option key={r} value={String(r)} style={{ background: "#141822", color: "#e7ecf5" }}>
                  R{r}
                </option>
              ))}
            </select>
            {payload.parsedCard?.riven?.masteryRank != null && (
              <span className="badge">MR {payload.parsedCard.riven.masteryRank}</span>
            )}
            {payload.parsedCard?.riven?.reRolls != null && (
              <span className="badge">↻ {payload.parsedCard.riven.reRolls}</span>
            )}
          </div>
          <button
            type="button"
            className="btn btn-primary"
            style={{ padding: "3px 8px", fontSize: 11, flexShrink: 0 }}
            onClick={onSendToCreateAuction}
            title="Open Create Riven Auction pre-filled with these stats"
          >
            Create Offer <ArrowUpRight size={12} />
          </button>
        </div>

        {/* Weapon & Name Decoder */}
        <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr auto", gap: 6 }}>
          <select
            className="select"
            style={{ padding: "5px 7px", fontSize: 11 }}
            value={rivenWeaponSlug}
            onChange={(e) => onChangeWeapon(e.target.value)}
          >
            <option value="">Select weapon...</option>
            {rivenWeaponSlug && !rivenWeapons.some((w) => w.slug === rivenWeaponSlug) && (
              <option value={rivenWeaponSlug}>
                {payload.parsedCard?.riven?.weaponName ?? rivenWeaponSlug}
              </option>
            )}
            {rivenWeapons.map((w) => (
              <option key={w.id} value={w.slug}>
                {w.name}
              </option>
            ))}
          </select>
          <input
            className="input"
            style={{ padding: "5px 7px", fontSize: 11 }}
            value={rivenNameInput}
            onChange={(e) => onChangeName(e.target.value)}
            placeholder="Riven name (e.g. Sati-toxiata)"
          />
          <button
            type="button"
            className="btn"
            style={{ padding: "4px 8px", fontSize: 11 }}
            onClick={onDecodeName}
            title="Decode positive stats from Riven name"
          >
            Decode
          </button>
        </div>

        {/* Stat Checkboxes + Value Inputs + Grades */}
        <div style={{ display: "flex", flexDirection: "column", gap: 6 }}>
          <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center" }}>
            <span className="muted" style={{ fontSize: 11 }}>
              Stats &amp; target values (<code>0</code> = any value):
            </span>
            {hasActiveValueFilter && (
              <button
                type="button"
                className="btn"
                style={{ padding: "2px 6px", fontSize: 10 }}
                onClick={onZeroAllValues}
                title="Set all stat value filters to 0 (match any value)"
              >
                Set all 0
              </button>
            )}
          </div>

          {rivenStats.length === 0 ? (
            <span className="muted" style={{ fontSize: 11 }}>
              No stats detected yet — type the Riven name above and click Decode.
            </span>
          ) : (
            <div style={{ display: "flex", flexDirection: "column", gap: 5 }}>
              {rivenStats.map((st, idx) => (
                <div
                  key={`${st.slug}-${st.positive}-${idx}`}
                  style={{
                    display: "grid",
                    gridTemplateColumns: "1fr 72px 14px 40px",
                    alignItems: "center",
                    gap: 5,
                    opacity: st.enabled ? 1 : 0.45,
                  }}
                >
                  <button
                    type="button"
                    onClick={() => onToggleStat(idx)}
                    className="btn"
                    style={{
                      justifyContent: "flex-start",
                      padding: "5px 8px",
                      fontSize: 11,
                      borderColor: st.enabled
                        ? st.positive
                          ? "rgba(52, 211, 153, 0.5)"
                          : "rgba(248, 113, 113, 0.5)"
                        : "var(--border)",
                      color: st.positive ? "#34d399" : "#f87171",
                    }}
                  >
                    {st.enabled ? <CheckSquare size={12} /> : <Square size={12} />}
                    <span style={{ overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
                      {st.positive ? "+" : "-"} {st.name}
                    </span>
                  </button>

                  <input
                    className="input"
                    type="number"
                    step="0.1"
                    min={0}
                    disabled={!st.enabled}
                    value={st.valueInput}
                    onChange={(e) => onUpdateStatValue(idx, e.target.value)}
                    title="Target value (0 = ignore value, non-zero = match similar values)"
                    style={{ padding: "4px 6px", fontSize: 11, textAlign: "right" }}
                  />

                  <span className="muted" style={{ fontSize: 11, textAlign: "left" }}>
                    {st.unit ?? ""}
                  </span>

                  <GradeTile
                    gradeRes={statGrades[idx] ?? null}
                    size="large"
                    rankUnknown={rivenRank == null}
                  />
                </div>
              ))}
            </div>
          )}
        </div>
      </div>

      {/* Filter & Search Bar */}
      <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: 6, flexWrap: "wrap" }}>
        <div style={{ display: "flex", gap: 5, flexWrap: "wrap" }}>
          <select
            className="select"
            style={{ padding: "4px 6px", fontSize: 11 }}
            value={rivenStatusFilter}
            onChange={(e) =>
              onChangeStatusFilter(e.target.value as "ingame" | "online" | "all")
            }
          >
            <option value="ingame">In Game</option>
            <option value="online">Online &amp; In Game</option>
            <option value="all">All</option>
          </select>
          <select
            className="select"
            style={{ padding: "4px 6px", fontSize: 11 }}
            value={rivenPolicy}
            onChange={(e) =>
              onChangePolicy(e.target.value as "direct" | "with" | "all")
            }
          >
            <option value="direct">Direct Sale</option>
            <option value="with">With Buyout</option>
            <option value="all">All</option>
          </select>
          <select
            className="select"
            style={{ padding: "4px 6px", fontSize: 11 }}
            value={valueTolerancePct}
            onChange={(e) => onChangeTolerance(Number(e.target.value))}
            title="Similarity range for non-zero stat values"
          >
            <option value={15}>±15% val</option>
            <option value={25}>±25% val</option>
            <option value={40}>±40% val</option>
          </select>
        </div>
        <button
          type="button"
          className="btn"
          style={{ padding: "4px 8px", fontSize: 11 }}
          disabled={!rivenWeaponSlug || searchingRivens}
          onClick={onSearch}
        >
          <Search size={11} /> {searchingRivens ? "..." : "Search"}
        </button>
      </div>

      {/* Matching Riven Auctions List */}
      <div style={{ display: "flex", flexDirection: "column", gap: 6 }}>
        <strong style={{ fontSize: 12, color: "#c084fc" }}>
          Matching Auctions ({filteredRivenAuctions.length}
          {filteredRivenAuctions.length !== rivenAuctions.length
            ? ` of ${rivenAuctions.length}`
            : ""}
          )
        </strong>

        {!rivenWeaponSlug ? (
          <span className="muted" style={{ fontSize: 11 }}>
            Select the Riven&apos;s weapon above to search live auctions.
          </span>
        ) : searchingRivens ? (
          <span className="muted" style={{ fontSize: 11 }}>
            Searching Warframe.market auctions...
          </span>
        ) : filteredRivenAuctions.length === 0 ? (
          <span className="muted" style={{ fontSize: 11 }}>
            No matching auctions found. Try setting values to <code>0</code>, widening ±% range,
            disabling a stat, or switching Seller Status to &quot;All&quot;.
          </span>
        ) : (
          filteredRivenAuctions.slice(0, 12).map((auction) => {
            const mine = isSameIngameName(auction.owner?.ingame_name, authIngameName);
            const { statGrades: aStatGrades, posSummary } = evaluateAuctionGrades(
              auction,
              weaponMap,
              attrMap,
              activeWeaponKind,
              rivenWeaponSlug,
            );

            return (
              <div
                key={auction.id}
                className="card"
                style={{
                  padding: 8,
                  display: "flex",
                  flexDirection: "column",
                  gap: 6,
                  borderColor: mine ? "rgba(217, 181, 102, 0.65)" : undefined,
                  background: mine ? "rgba(217, 181, 102, 0.1)" : undefined,
                }}
              >
                <div
                  style={{
                    display: "flex",
                    justifyContent: "space-between",
                    alignItems: "flex-start",
                    gap: 6,
                  }}
                >
                  <div style={{ minWidth: 0, display: "flex", flexDirection: "column", gap: 3 }}>
                    <div style={{ fontSize: 12, display: "flex", alignItems: "center", gap: 5, flexWrap: "wrap" }}>
                      <strong>{auction.item.name ?? "Riven"}</strong>
                      <span className="muted" style={{ fontSize: 10.5 }}>
                        {auction.item.mod_rank != null ? `R${auction.item.mod_rank}` : ""}
                        {auction.item.mod_rank != null && auction.item.re_rolls != null ? " • " : ""}
                        {auction.item.re_rolls != null ? `${auction.item.re_rolls}r` : ""}
                      </span>
                      {mine && <OwnListingBadge />}
                    </div>
                    <div style={{ display: "flex", alignItems: "center", gap: 5, flexWrap: "wrap" }}>
                      <span className="muted" style={{ fontSize: 11 }}>
                        {auction.owner?.ingame_name ?? "Unknown"}
                      </span>
                      <StatusPill status={auction.owner?.status} />
                    </div>
                  </div>

                  <div style={{ display: "flex", alignItems: "center", gap: 5, flexShrink: 0 }}>
                    <AvgGradeBadge summary={posSummary} compact />
                    <span className="plat" style={{ fontSize: 12 }}>
                      {auction.buyout_price ?? auction.starting_price}p
                    </span>
                    {auction.owner?.ingame_name && !mine && (
                      <>
                        <button
                          type="button"
                          className="btn"
                          style={{ padding: "2px 6px", fontSize: 10 }}
                          title="Copy in-game /w whisper"
                          onClick={() => onCopyRivenWhisper(auction)}
                        >
                          <Copy size={10} /> {copiedId === auction.id ? "✓" : "W"}
                        </button>
                        <button
                          type="button"
                          className="btn"
                          style={{ padding: "2px 6px", fontSize: 10 }}
                          title="Message on Warframe.market"
                          onClick={() => onWhisperRivenOnWfm(auction)}
                        >
                          <MessageSquare size={10} />{" "}
                          {copiedId === `wfm-${auction.id}` ? "✓" : "WFM"}
                        </button>
                      </>
                    )}
                  </div>
                </div>

                <div className="overlay-riven-stats-grid">
                  {auction.item.attributes.map((attr, idx) => {
                    const fmt = formatRivenStatDisplay(attr, attrMap.get(attr.url_name));
                    const gradeRes = aStatGrades[idx] ?? null;
                    return (
                      <div
                        key={`${attr.url_name}-${idx}`}
                        className={`overlay-riven-stat-row ${attr.positive ? "pos" : "neg"}`}
                        title={gradeRes?.tooltip ?? fmt.fullText}
                      >
                        <span className="riven-stat-text">
                          <strong>{fmt.valueText}</strong> {fmt.label}
                        </span>
                        <GradeTile gradeRes={gradeRes} size="compact" />
                      </div>
                    );
                  })}
                </div>
              </div>
            );
          })
        )}
      </div>
    </div>
  );
}
