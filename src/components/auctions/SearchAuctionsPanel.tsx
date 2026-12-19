import { FormEvent, ReactNode, useMemo } from "react";
import { RotateCcw, Search } from "lucide-react";
import { CachedRivenAttribute, CachedRivenWeapon, MarketAuction } from "../../types/models";
import { GRADE_TIERS, RivenGrade } from "../../utils/rivenGrading";
import { TraitSelect } from "../common/TraitSelect";

export type RollLayoutFilter = "all" | "3p1n" | "2p1n" | "3p0n" | "2p0n";

interface SearchAuctionsPanelProps {
  inTauri: boolean;
  weapons: CachedRivenWeapon[];
  attributes: CachedRivenAttribute[];
  searchWeaponQuery: string;
  searchWeapon: CachedRivenWeapon | null;
  searchPos1: string;
  searchPos2: string;
  searchPos3: string;
  searchNeg: string;
  rollFilter: RollLayoutFilter;
  minAllPosGrade: RivenGrade | "";
  minAvgPosGrade: RivenGrade | "";
  minBestPosGrade: RivenGrade | "";
  searchPolicy: string;
  statusFilter: "all" | "online" | "ingame";
  searching: boolean;
  totalCount: number;
  filteredResults: MarketAuction[];
  onWeaponQueryChange: (q: string) => void;
  onSelectWeapon: (w: CachedRivenWeapon | null) => void;
  onPos1Change: (v: string) => void;
  onPos2Change: (v: string) => void;
  onPos3Change: (v: string) => void;
  onNegChange: (v: string) => void;
  onRollFilterChange: (v: RollLayoutFilter) => void;
  onMinAllPosGradeChange: (v: RivenGrade | "") => void;
  onMinAvgPosGradeChange: (v: RivenGrade | "") => void;
  onMinBestPosGradeChange: (v: RivenGrade | "") => void;
  onClearGrades: () => void;
  onResetFilters: () => void;
  onPolicyChange: (v: string) => void;
  onStatusFilterChange: (v: "all" | "online" | "ingame") => void;
  onSubmit: (e: FormEvent) => void;
  renderResultCard: (auction: MarketAuction) => ReactNode;
}

/** Riven market search form with roll layout, seller status, and positive-stat grade filters. */
export function SearchAuctionsPanel({
  inTauri,
  weapons,
  attributes,
  searchWeaponQuery,
  searchWeapon,
  searchPos1,
  searchPos2,
  searchPos3,
  searchNeg,
  rollFilter,
  minAllPosGrade,
  minAvgPosGrade,
  minBestPosGrade,
  searchPolicy,
  statusFilter,
  searching,
  totalCount,
  filteredResults,
  onWeaponQueryChange,
  onSelectWeapon,
  onPos1Change,
  onPos2Change,
  onPos3Change,
  onNegChange,
  onRollFilterChange,
  onMinAllPosGradeChange,
  onMinAvgPosGradeChange,
  onMinBestPosGradeChange,
  onClearGrades,
  onResetFilters,
  onPolicyChange,
  onStatusFilterChange,
  onSubmit,
  renderResultCard,
}: SearchAuctionsPanelProps) {
  const filteredWeapons = useMemo(() => {
    const q = searchWeaponQuery.trim().toLowerCase();
    if (!q || (searchWeapon && q === searchWeapon.name.toLowerCase())) return [];
    return weapons.filter((w) => w.name.toLowerCase().includes(q)).slice(0, 8);
  }, [searchWeaponQuery, searchWeapon, weapons]);

  const hasGradeFilter = Boolean(minAllPosGrade || minAvgPosGrade || minBestPosGrade);

  const pos12Options = useMemo(
    () => [
      { value: "", label: "Any" },
      ...attributes.map((a) => ({ value: a.slug, label: a.name })),
    ],
    [attributes],
  );

  const pos3Options = useMemo(
    () => [
      { value: "", label: "Any" },
      { value: "__none__", label: "(No trait)" },
      ...attributes.map((a) => ({ value: a.slug, label: a.name })),
    ],
    [attributes],
  );

  const negOptions = useMemo(
    () => [
      { value: "", label: "Any" },
      { value: "none", label: "(No trait)" },
      { value: "has", label: "Has any negative" },
      ...attributes.map((a) => ({ value: a.slug, label: a.name })),
    ],
    [attributes],
  );

  return (
    <div style={{ display: "flex", flexDirection: "column", gap: 14 }}>
      <form
        className="card"
        onSubmit={onSubmit}
        style={{ display: "flex", flexDirection: "column", gap: 12 }}
      >
        <div className="field">
          <label>Weapon</label>
          <input
            className="input"
            type="text"
            placeholder="Search weapon (e.g. Torid, Rubico, Felarx)..."
            value={searchWeaponQuery}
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
                </button>
              ))}
            </div>
          )}
        </div>

        <div className="auction-search-stats-grid">
          <div className="field">
            <label>Positive Stat 1</label>
            <TraitSelect
              value={searchPos1}
              options={pos12Options}
              placeholder="Filter trait..."
              onChange={onPos1Change}
            />
          </div>

          <div className="field">
            <label>Positive Stat 2</label>
            <TraitSelect
              value={searchPos2}
              options={pos12Options}
              placeholder="Filter trait..."
              onChange={onPos2Change}
            />
          </div>

          <div className="field">
            <label>Positive Stat 3</label>
            <TraitSelect
              value={searchPos3}
              options={pos3Options}
              placeholder="Filter trait..."
              onChange={onPos3Change}
            />
          </div>

          <div className="field">
            <label>Negative Stat</label>
            <TraitSelect
              value={searchNeg}
              options={negOptions}
              placeholder="Filter trait..."
              onChange={onNegChange}
            />
          </div>
        </div>

        <div className="grade-filter-panel">
          <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: 8 }}>
            <strong style={{ fontSize: 12, color: "#c084fc" }}>Positive Stat Grade Filters</strong>
            {hasGradeFilter && (
              <button
                type="button"
                className="btn"
                style={{ padding: "2px 8px", fontSize: 11 }}
                onClick={onClearGrades}
              >
                Clear Grades
              </button>
            )}
          </div>
          <div className="grade-filter-grid">
            <div className="field">
              <label title="Every positive stat on the Riven must be at least this grade">
                All Positives ≥
              </label>
              <select
                className="select"
                style={{ padding: "6px 8px", fontSize: 12 }}
                value={minAllPosGrade}
                onChange={(e) => onMinAllPosGradeChange(e.target.value as RivenGrade | "")}
              >
                <option value="">Any</option>
                {GRADE_TIERS.map((g) => (
                  <option key={g} value={g}>
                    {g} or better
                  </option>
                ))}
              </select>
              <span className="muted" style={{ fontSize: 10 }}>
                Every positive stat must meet this grade
              </span>
            </div>

            <div className="field">
              <label title="Combined average roll tier across all positive stats">
                Average Positive ≥
              </label>
              <select
                className="select"
                style={{ padding: "6px 8px", fontSize: 12 }}
                value={minAvgPosGrade}
                onChange={(e) => onMinAvgPosGradeChange(e.target.value as RivenGrade | "")}
              >
                <option value="">Any</option>
                {GRADE_TIERS.map((g) => (
                  <option key={g} value={g}>
                    {g} or better
                  </option>
                ))}
              </select>
              <span className="muted" style={{ fontSize: 10 }}>
                Combined average across positive stats
              </span>
            </div>

            <div className="field">
              <label title="At least one positive stat on the Riven must reach this grade">
                At Least 1 Positive ≥
              </label>
              <select
                className="select"
                style={{ padding: "6px 8px", fontSize: 12 }}
                value={minBestPosGrade}
                onChange={(e) => onMinBestPosGradeChange(e.target.value as RivenGrade | "")}
              >
                <option value="">Any</option>
                {GRADE_TIERS.map((g) => (
                  <option key={g} value={g}>
                    {g} or better
                  </option>
                ))}
              </select>
              <span className="muted" style={{ fontSize: 10 }}>
                Must have ≥1 positive at or above this tier
              </span>
            </div>
          </div>
        </div>

        <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", flexWrap: "wrap", gap: 10 }}>
          <div style={{ display: "flex", gap: 10, alignItems: "center", flexWrap: "wrap" }}>
            <div style={{ display: "flex", gap: 4, alignItems: "center", flexWrap: "wrap" }}>
              <span className="muted" style={{ fontSize: 12 }}>Roll:</span>
              {(["all", "3p1n", "2p1n", "3p0n", "2p0n"] as const).map((rf) => (
                <button
                  key={rf}
                  type="button"
                  className={`btn ${rollFilter === rf ? "btn-primary" : ""}`}
                  style={{ padding: "4px 8px", fontSize: 11 }}
                  onClick={() => onRollFilterChange(rf)}
                >
                  {rf === "all" ? "All" : rf}
                </button>
              ))}
            </div>

            <select
              className="select"
              style={{ padding: "5px 8px", fontSize: 12 }}
              value={searchPolicy}
              onChange={(e) => onPolicyChange(e.target.value)}
              title="Listing buyout policy"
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
                onStatusFilterChange(e.target.value as "all" | "online" | "ingame")
              }
              title="Seller online status"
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
              title="Reset all search filters"
            >
              <RotateCcw size={13} /> Reset Filters
            </button>
            <button
              className="btn btn-primary"
              type="submit"
              disabled={!inTauri || searching || !searchWeapon}
            >
              <Search size={14} />
              {searching ? "Searching..." : "Search Auctions"}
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
              ? "No auctions match your current grade, roll layout, or seller status filters."
              : "Pick a weapon and click Search Auctions to view live Rivens."}
          </p>
        ) : (
          filteredResults.map((a) => renderResultCard(a))
        )}
      </div>
    </div>
  );
}
