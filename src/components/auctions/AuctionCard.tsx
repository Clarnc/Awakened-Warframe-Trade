import { FormEvent, memo, useMemo } from "react";
import { Check, Copy, Eye, EyeOff, MessageSquare, Pencil, Trash2, X } from "lucide-react";
import {
  CachedRivenAttribute,
  CachedRivenWeapon,
  MarketAuction,
  itemThumbUrl,
} from "../../types/models";
import {
  evaluateAuctionGrades,
  formatRivenStatDisplay,
  isSameIngameName,
} from "../../utils/rivenAuctions";
import { formatExactDate, formatRelativeTime, stripHtmlToText } from "../../utils/dashboardHelpers";
import { AvgGradeBadge, GradeTile } from "../common/GradeTile";
import { OwnListingBadge, StatusPill } from "../common/StatusPill";

export interface AuctionEditState {
  directSale: boolean;
  startPrice: string;
  buyoutPrice: string;
  note: string;
}

interface AuctionCardProps {
  auction: MarketAuction;
  isMine: boolean;
  authIngameName?: string | null;
  weaponMap: Map<string, CachedRivenWeapon>;
  attrMap: Map<string, CachedRivenAttribute>;
  isEditing: boolean;
  editState: AuctionEditState;
  saving: boolean;
  bulkVisBusy: boolean;
  copied: boolean;
  wfmCopied?: boolean;
  onToggleVisibility: (auction: MarketAuction) => void;
  onStartEdit: (auction: MarketAuction) => void;
  onCancelEdit: () => void;
  onChangeEdit: (patch: Partial<AuctionEditState>) => void;
  onSaveEdit: (e: FormEvent, auction: MarketAuction) => void;
  onCloseAuction: (id: string) => void;
  onCopyWhisper: (auction: MarketAuction) => void;
  onWhisperOnWfm?: (auction: MarketAuction) => void;
}

/** Renders a single Riven/Lich auction card with grades, seller status, and inline edit controls. */
export const AuctionCard = memo(function AuctionCard({
  auction,
  isMine,
  authIngameName,
  weaponMap,
  attrMap,
  isEditing,
  editState,
  saving,
  bulkVisBusy,
  copied,
  wfmCopied,
  onToggleVisibility,
  onStartEdit,
  onCancelEdit,
  onChangeEdit,
  onSaveEdit,
  onCloseAuction,
  onCopyWhisper,
  onWhisperOnWfm,
}: AuctionCardProps) {
  const weapon = auction.item.weapon_url_name
    ? weaponMap.get(auction.item.weapon_url_name)
    : undefined;
  const thumb = itemThumbUrl(weapon?.thumb);
  const weaponName = weapon?.name ?? auction.item.weapon_url_name ?? auction.item.type;
  const title = auction.item.name ? `${weaponName} ${auction.item.name}` : weaponName;
  const isHidden = isMine && auction.visible === false;
  const isOwnSearchResult = !isMine && isSameIngameName(auction.owner?.ingame_name, authIngameName);

  const posCount = auction.item.attributes.filter((at) => at.positive).length;
  const negCount = auction.item.attributes.filter((at) => !at.positive).length;
  const rollTag =
    auction.item.type === "riven" && posCount > 0 ? `${posCount}p${negCount}n` : null;

  const { statGrades, posSummary } = useMemo(
    () =>
      auction.item.type === "riven"
        ? evaluateAuctionGrades(auction, weaponMap, attrMap)
        : { statGrades: [], posSummary: { allGraded: false, gradedCount: 0 } },
    [auction, weaponMap, attrMap],
  );

  return (
    <div
      className="auction-card"
      style={{
        background: isOwnSearchResult ? "rgba(217, 181, 102, 0.1)" : undefined,
        borderColor: isOwnSearchResult ? "rgba(217, 181, 102, 0.65)" : undefined,
        opacity: isHidden && !isEditing ? 0.62 : 1,
      }}
    >
      <div className="auction-card-header">
        <div style={{ display: "flex", alignItems: "center", gap: 10, minWidth: 0, flex: "1 1 260px" }}>
          {thumb && (
            <img
              src={thumb}
              alt=""
              width={34}
              height={34}
              style={{ objectFit: "contain", borderRadius: 5, flexShrink: 0 }}
            />
          )}
          <div style={{ minWidth: 0 }}>
            <div style={{ display: "flex", alignItems: "center", gap: 6, flexWrap: "wrap" }}>
              <strong style={{ fontSize: 14, color: "var(--text-primary)" }}>{title}</strong>
              {rollTag && (
                <span
                  className="badge"
                  style={{
                    color: "#c084fc",
                    borderColor: "rgba(192, 132, 252, 0.4)",
                    fontSize: 10,
                  }}
                >
                  {rollTag}
                </span>
              )}
              {isHidden && <span className="badge">Hidden</span>}
              {auction.closed && <span className="badge">Closed</span>}
              {isOwnSearchResult && <OwnListingBadge />}
            </div>

            <div
              className="muted"
              style={{
                fontSize: 11,
                display: "flex",
                alignItems: "center",
                gap: 6,
                flexWrap: "wrap",
                marginTop: 2,
              }}
            >
              <span>
                {auction.item.mastery_level != null && `MR ${auction.item.mastery_level}`}
                {auction.item.mod_rank != null && ` • R${auction.item.mod_rank}`}
                {auction.item.re_rolls != null && ` • ${auction.item.re_rolls} rolls`}
                {auction.item.polarity && ` • ${auction.item.polarity}`}
              </span>
            </div>
          </div>
        </div>

        <div style={{ display: "flex", alignItems: "center", gap: 12, flexShrink: 0 }}>
          <AvgGradeBadge summary={posSummary} />

          <div style={{ textAlign: "right", minWidth: 68 }}>
            <div className="plat" style={{ fontSize: 15 }}>
              {auction.buyout_price ?? auction.starting_price}p
            </div>
            <div className="muted" style={{ fontSize: 10.5 }}>
              {auction.buyout_price != null
                ? auction.top_bid != null
                  ? `Bid ${auction.top_bid}p`
                  : "Buyout"
                : auction.top_bid != null
                  ? `Bid ${auction.top_bid}p`
                  : "Start"}
            </div>
          </div>

          {isMine ? (
            <div style={{ display: "flex", gap: 5 }}>
              {!auction.closed && (
                <button
                  type="button"
                  className="btn"
                  style={{ padding: "5px 8px" }}
                  disabled={saving || bulkVisBusy}
                  onClick={() => onToggleVisibility(auction)}
                  title={
                    isHidden
                      ? "Show auction on Warframe.market"
                      : "Hide auction on Warframe.market"
                  }
                >
                  {isHidden ? <EyeOff size={13} /> : <Eye size={13} />}
                </button>
              )}
              {!auction.closed && (
                <button
                  type="button"
                  className={`btn ${isEditing ? "btn-primary" : ""}`}
                  style={{ padding: "5px 8px" }}
                  disabled={saving}
                  onClick={() => (isEditing ? onCancelEdit() : onStartEdit(auction))}
                  title="Edit auction price or note"
                >
                  <Pencil size={13} />
                </button>
              )}
              <button
                type="button"
                className="btn"
                style={{ padding: "5px 8px" }}
                disabled={saving}
                onClick={() => onCloseAuction(auction.id)}
                title="Close auction"
              >
                <Trash2 size={13} />
              </button>
            </div>
          ) : (
            auction.owner?.ingame_name && (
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
                {!isOwnSearchResult && (
                  <div style={{ display: "flex", alignItems: "center", gap: 6 }}>
                    <button
                      type="button"
                      className="btn"
                      style={{ padding: "7px 12px", fontSize: 12.5 }}
                      onClick={() => onCopyWhisper(auction)}
                      title="Copy in-game /w whisper"
                    >
                      <Copy size={13} />
                      {copied ? "Copied" : "Whisper"}
                    </button>
                    {onWhisperOnWfm && (
                      <button
                        type="button"
                        className="btn"
                        style={{ padding: "7px 12px", fontSize: 12.5 }}
                        onClick={() => onWhisperOnWfm(auction)}
                        title="Message on Warframe.market (opens in-app DM or WFM profile & copies message)"
                      >
                        <MessageSquare size={13} />
                        {wfmCopied ? "Opened" : "WFM"}
                      </button>
                    )}
                  </div>
                )}
              </div>
            )
          )}
        </div>
      </div>

      {auction.item.attributes.length > 0 && (
        <div className="riven-stats-grid">
          {auction.item.attributes.map((attr, idx) => {
            const fmt = formatRivenStatDisplay(attr, attrMap.get(attr.url_name));
            const gradeRes = statGrades[idx] ?? null;
            return (
              <div
                key={`${attr.url_name}-${idx}`}
                className={`riven-stat-row ${attr.positive ? "pos" : "neg"}`}
                title={gradeRes?.tooltip ?? fmt.fullText}
              >
                <span className="riven-stat-text">
                  <strong>{fmt.valueText}</strong> {fmt.label}
                </span>
                {gradeRes && gradeRes.status !== "unknown" && <GradeTile gradeRes={gradeRes} />}
              </div>
            );
          })}
        </div>
      )}

      {((!isMine && auction.owner?.last_seen) || auction.created || (auction.note && !isEditing)) && (
        <div
          className="muted"
          style={{
            fontSize: 11.5,
            display: "flex",
            alignItems: "center",
            justifyContent: "space-between",
            gap: 10,
            flexWrap: "wrap",
          }}
        >
          <div style={{ display: "flex", alignItems: "center", gap: 6, flexWrap: "wrap" }}>
            {!isMine && auction.owner?.last_seen && (
              <span
                title={`Last seen online: ${formatExactDate(auction.owner.last_seen) ?? auction.owner.last_seen}`}
              >
                Seen {formatRelativeTime(auction.owner.last_seen)}
              </span>
            )}
            {auction.created && (
              <span
                title={`Posted: ${formatExactDate(auction.created) ?? auction.created}`}
              >
                {!isMine && auction.owner?.last_seen ? "• " : ""}
                Posted {formatRelativeTime(auction.created)}
              </span>
            )}
          </div>
          {auction.note && !isEditing && (
            <span style={{ fontSize: 12 }}>Note: {stripHtmlToText(auction.note)}</span>
          )}
        </div>
      )}

      {isMine && isEditing && (
        <form
          onSubmit={(e) => onSaveEdit(e, auction)}
          style={{
            display: "flex",
            flexDirection: "column",
            gap: 8,
            paddingTop: 10,
            borderTop: "1px solid var(--border)",
          }}
        >
          <div style={{ display: "flex", alignItems: "flex-end", gap: 8, flexWrap: "wrap" }}>
            <label
              style={{
                display: "inline-flex",
                alignItems: "center",
                gap: 6,
                fontSize: 12,
                cursor: "pointer",
                paddingBottom: 6,
              }}
            >
              <input
                type="checkbox"
                checked={editState.directSale}
                onChange={(e) => onChangeEdit({ directSale: e.target.checked })}
              />
              Direct Sale
            </label>

            <div className="field" style={{ width: 110 }}>
              <label style={{ fontSize: 11 }}>
                {editState.directSale ? "Price (p)" : "Starting (p)"}
              </label>
              <input
                className="input"
                type="number"
                min={1}
                required
                value={editState.startPrice}
                onChange={(e) => onChangeEdit({ startPrice: e.target.value })}
                style={{ padding: "5px 8px", fontSize: 12 }}
              />
            </div>

            {!editState.directSale && (
              <div className="field" style={{ width: 115 }}>
                <label style={{ fontSize: 11 }}>Buyout (opt.)</label>
                <input
                  className="input"
                  type="number"
                  min={1}
                  placeholder="None"
                  value={editState.buyoutPrice}
                  onChange={(e) => onChangeEdit({ buyoutPrice: e.target.value })}
                  style={{ padding: "5px 8px", fontSize: 12 }}
                />
              </div>
            )}

            <div className="field" style={{ flex: 1, minWidth: 160 }}>
              <label style={{ fontSize: 11 }}>Note</label>
              <input
                className="input"
                type="text"
                placeholder="Optional seller note..."
                value={editState.note}
                onChange={(e) => onChangeEdit({ note: e.target.value })}
                style={{ padding: "5px 8px", fontSize: 12 }}
              />
            </div>

            <div style={{ display: "flex", gap: 6 }}>
              <button
                type="submit"
                className="btn btn-primary"
                style={{ padding: "5px 11px", fontSize: 12 }}
                disabled={saving}
              >
                <Check size={13} /> {saving ? "Saving..." : "Update"}
              </button>
              <button
                type="button"
                className="btn"
                style={{ padding: "5px 9px", fontSize: 12 }}
                disabled={saving}
                onClick={onCancelEdit}
              >
                <X size={13} /> Cancel
              </button>
            </div>
          </div>
        </form>
      )}
    </div>
  );
});
