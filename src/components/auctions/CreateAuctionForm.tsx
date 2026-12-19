import { FormEvent, useMemo } from "react";
import { Plus, Sparkles, X } from "lucide-react";
import {
  AuctionRivenAttribute,
  CachedRivenAttribute,
  CachedRivenWeapon,
} from "../../types/models";
import {
  buildAttributeOptions,
  evaluateFormRivenGrades,
  filterRivenWeapons,
  RIVEN_POLARITIES,
} from "../../utils/auctionFormHelpers";
import { AvgGradeBadge, GradeTile } from "../common/GradeTile";
import { TraitSelect } from "../common/TraitSelect";

interface CreateAuctionFormProps {
  inTauri: boolean;
  weapons: CachedRivenWeapon[];
  attributes: CachedRivenAttribute[];
  attrMap: Map<string, CachedRivenAttribute>;
  weaponQuery: string;
  selectedWeapon: CachedRivenWeapon | null;
  rivenName: string;
  masteryLevel: string;
  modRank: string;
  reRolls: string;
  polarity: string;
  directSale: boolean;
  startingPrice: string;
  buyoutPrice: string;
  note: string;
  rivenAttrs: AuctionRivenAttribute[];
  posting: boolean;
  onWeaponQueryChange: (q: string) => void;
  onSelectWeapon: (w: CachedRivenWeapon | null) => void;
  onRivenNameChange: (v: string) => void;
  onDecodeName: () => void;
  onMasteryChange: (v: string) => void;
  onModRankChange: (v: string) => void;
  onReRollsChange: (v: string) => void;
  onPolarityChange: (v: string) => void;
  onDirectSaleChange: (v: boolean) => void;
  onStartingPriceChange: (v: string) => void;
  onBuyoutPriceChange: (v: string) => void;
  onNoteChange: (v: string) => void;
  onAttrsChange: (updater: (prev: AuctionRivenAttribute[]) => AuctionRivenAttribute[]) => void;
  onSubmit: (e: FormEvent) => void;
}

/** Form for composing and posting a new Riven auction with live per-stat & average grades. */
export function CreateAuctionForm({
  inTauri,
  weapons,
  attributes,
  attrMap,
  weaponQuery,
  selectedWeapon,
  rivenName,
  masteryLevel,
  modRank,
  reRolls,
  polarity,
  directSale,
  startingPrice,
  buyoutPrice,
  note,
  rivenAttrs,
  posting,
  onWeaponQueryChange,
  onSelectWeapon,
  onRivenNameChange,
  onDecodeName,
  onMasteryChange,
  onModRankChange,
  onReRollsChange,
  onPolarityChange,
  onDirectSaleChange,
  onStartingPriceChange,
  onBuyoutPriceChange,
  onNoteChange,
  onAttrsChange,
  onSubmit,
}: CreateAuctionFormProps) {
  const attributeOptions = useMemo(() => buildAttributeOptions(attributes), [attributes]);
  const filteredWeapons = useMemo(
    () => filterRivenWeapons(weapons, weaponQuery, selectedWeapon),
    [weaponQuery, selectedWeapon, weapons],
  );
  const { statGrades, posSummary } = useMemo(
    () => evaluateFormRivenGrades(rivenAttrs, modRank, attrMap, selectedWeapon, weaponQuery),
    [rivenAttrs, modRank, attrMap, selectedWeapon, weaponQuery],
  );

  return (
    <form onSubmit={onSubmit} style={{ display: "flex", flexDirection: "column", gap: 14 }}>
      <div className="inline-fields" style={{ gridTemplateColumns: "1fr 1fr" }}>
        <div className="field">
          <label>Weapon</label>
          <input
            className="input"
            type="text"
            placeholder="Search weapon (e.g. Torid, Rubico, Glaive)..."
            value={weaponQuery}
            onChange={(e) => {
              onWeaponQueryChange(e.target.value);
              onSelectWeapon(null);
            }}
          />
          {filteredWeapons.length > 0 && (
            <div className="item-list" style={{ maxHeight: 150, marginTop: 4 }}>
              {filteredWeapons.map((w) => (
                <button
                  type="button"
                  key={w.id}
                  className="item-row"
                  onClick={() => {
                    onSelectWeapon(w);
                    onWeaponQueryChange(w.name);
                  }}
                >
                  <span>{w.name}</span>
                  {w.rivenType && <span className="badge">{w.rivenType}</span>}
                </button>
              ))}
            </div>
          )}
        </div>

        <div className="field">
          <label>Riven Name (suffix, e.g. Sati-toxiata or Critatis)</label>
          <div style={{ display: "flex", gap: 6 }}>
            <input
              className="input"
              style={{ flex: 1 }}
              type="text"
              required
              value={rivenName}
              onChange={(e) => onRivenNameChange(e.target.value)}
              placeholder="e.g. Critatis"
            />
            <button
              type="button"
              className="btn"
              onClick={onDecodeName}
              disabled={!inTauri || !rivenName.trim()}
              title="Generate positive stats automatically from Riven name"
            >
              <Sparkles size={13} /> Decode Name
            </button>
          </div>
        </div>
      </div>

      <div className="inline-fields">
        <div className="field">
          <label>Mastery Rank (8–16)</label>
          <input
            className="input"
            type="number"
            min={8}
            max={16}
            value={masteryLevel}
            onChange={(e) => onMasteryChange(e.target.value)}
          />
        </div>
        <div className="field">
          <label>Mod Rank (0–8)</label>
          <input
            className="input"
            type="number"
            min={0}
            max={8}
            value={modRank}
            onChange={(e) => onModRankChange(e.target.value)}
          />
        </div>
        <div className="field">
          <label>Re-rolls</label>
          <input
            className="input"
            type="number"
            min={0}
            value={reRolls}
            onChange={(e) => onReRollsChange(e.target.value)}
          />
        </div>
        <div className="field">
          <label>Polarity</label>
          <select
            className="select"
            value={polarity}
            onChange={(e) => onPolarityChange(e.target.value)}
          >
            {RIVEN_POLARITIES.map((p) => (
              <option key={p} value={p}>
                {p}
              </option>
            ))}
          </select>
        </div>
      </div>

      <div style={{ display: "flex", flexDirection: "column", gap: 8 }}>
        <div className="topbar">
          <div style={{ display: "flex", alignItems: "center", gap: 8, flexWrap: "wrap" }}>
            <strong style={{ fontSize: 13 }}>Riven Attributes (2–3 positive, 0–1 negative)</strong>
            <AvgGradeBadge summary={posSummary} compact />
          </div>
          {rivenAttrs.length < 4 && (
            <button
              type="button"
              className="btn"
              style={{ padding: "4px 10px", fontSize: 12 }}
              onClick={() =>
                onAttrsChange((prev) => [
                  ...prev,
                  { url_name: "", value: 0, positive: prev.length < 3 },
                ])
              }
            >
              <Plus size={13} /> Add Stat
            </button>
          )}
        </div>

        {rivenAttrs.map((attr, idx) => (
          <div
            key={idx}
            style={{
              display: "grid",
              gridTemplateColumns: "minmax(0, 1fr) 96px 102px 40px 34px",
              alignItems: "center",
              gap: 8,
            }}
          >
            <TraitSelect
              value={attr.url_name}
              options={attributeOptions}
              placeholder="Filter attribute..."
              onChange={(nextSlug) =>
                onAttrsChange((prev) =>
                  prev.map((a, i) => (i === idx ? { ...a, url_name: nextSlug } : a)),
                )
              }
            />
            <input
              className="input"
              type="number"
              step="0.1"
              placeholder="Value"
              value={attr.value || ""}
              onChange={(e) =>
                onAttrsChange((prev) =>
                  prev.map((a, i) => (i === idx ? { ...a, value: Number(e.target.value) } : a)),
                )
              }
            />
            <select
              className="select"
              value={attr.positive ? "pos" : "neg"}
              onChange={(e) =>
                onAttrsChange((prev) =>
                  prev.map((a, i) =>
                    i === idx ? { ...a, positive: e.target.value === "pos" } : a,
                  ),
                )
              }
            >
              <option value="pos">Positive</option>
              <option value="neg">Negative</option>
            </select>
            <GradeTile gradeRes={statGrades[idx] ?? null} size="large" />
            <button
              type="button"
              className="btn"
              style={{ padding: 0, height: 34 }}
              disabled={rivenAttrs.length <= 2}
              onClick={() => onAttrsChange((prev) => prev.filter((_, i) => i !== idx))}
            >
              <X size={14} />
            </button>
          </div>
        ))}
      </div>

      <div className="inline-fields" style={{ gridTemplateColumns: "160px 1fr 1fr" }}>
        <div className="field">
          <label>Listing Mode</label>
          <select
            className="select"
            value={directSale ? "direct" : "auction"}
            onChange={(e) => onDirectSaleChange(e.target.value === "direct")}
          >
            <option value="direct">Direct Sale</option>
            <option value="auction">Auction</option>
          </select>
        </div>
        <div className="field">
          <label>{directSale ? "Price (Platinum)" : "Starting Price"}</label>
          <input
            className="input"
            type="number"
            min={1}
            value={startingPrice}
            onChange={(e) => onStartingPriceChange(e.target.value)}
          />
        </div>
        {!directSale && (
          <div className="field">
            <label>Buyout Price (blank = no buyout)</label>
            <input
              className="input"
              type="number"
              min={1}
              value={buyoutPrice}
              onChange={(e) => onBuyoutPriceChange(e.target.value)}
            />
          </div>
        )}
      </div>

      <div className="field">
        <label>Note (optional)</label>
        <input
          className="input"
          type="text"
          maxLength={200}
          value={note}
          onChange={(e) => onNoteChange(e.target.value)}
          placeholder="Optional seller note..."
        />
      </div>

      <div>
        <button
          className="btn btn-primary"
          type="submit"
          disabled={posting || !selectedWeapon}
        >
          <Plus size={15} />
          {posting ? "Creating Auction..." : "Post Riven Auction"}
        </button>
      </div>
    </form>
  );
}
