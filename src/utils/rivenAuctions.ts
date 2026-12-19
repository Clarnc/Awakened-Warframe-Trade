import {
  AuctionRivenAttribute,
  CachedRivenAttribute,
  CachedRivenWeapon,
  MarketAuction,
} from "../api/tauri";
import {
  PositiveGradeSummary,
  RivenWeaponKind,
  StatGradeResult,
  gradeRivenStat,
  resolveWeaponKind,
  summarizePositiveGrades,
} from "./rivenGrading";

export interface EvaluatedAuctionGrades {
  statGrades: (StatGradeResult | null)[];
  posSummary: PositiveGradeSummary;
}

export interface FormattedRivenStat {
  sign: string;
  valueText: string;
  unit: string;
  label: string;
  fullText: string;
}

export type PlayerStatusKind = "ingame" | "online" | "offline";

export interface PlayerStatusMeta {
  kind: PlayerStatusKind;
  label: string;
}

/** Normalizes a Warframe.market user status string into a consistent display descriptor. */
export function resolvePlayerStatus(status?: string | null): PlayerStatusMeta {
  const normalized = (status ?? "offline").trim().toLowerCase();
  if (normalized === "ingame") {
    return { kind: "ingame", label: "In Game" };
  }
  if (normalized === "online") {
    return { kind: "online", label: "Online" };
  }
  return { kind: "offline", label: "Offline" };
}

/** Formats a Warframe.market Riven attribute value (including faction damage `x` multipliers). */
export function formatRivenStatDisplay(
  attr: AuctionRivenAttribute,
  attrMeta?: CachedRivenAttribute,
): FormattedRivenStat {
  const label = attrMeta?.name ?? attr.url_name.replace(/_/g, " ");
  const mag = Math.abs(attr.value || 0);
  const isMultDisplay =
    (attrMeta?.unit === "multiply" || attr.url_name.includes("damage_vs_")) &&
    mag > 0 &&
    mag <= 2.5;
  const sign = isMultDisplay ? "x" : attr.value > 0 ? "+" : "";
  const unit = isMultDisplay ? "" : attrMeta?.unit === "percent" ? "%" : "";
  const valueText = `${sign}${attr.value}${unit}`;
  return {
    sign,
    valueText,
    unit,
    label,
    fullText: `${valueText} ${label}`,
  };
}

/**
 * Evaluates per-stat grades and the combined positive-stat summary for a live Riven auction.
 * Shared across both the Dashboard Auctions tab and the Overlay quick-check cards.
 */
export function evaluateAuctionGrades(
  auction: MarketAuction,
  weaponMap: Map<string, CachedRivenWeapon>,
  attrMap: Map<string, CachedRivenAttribute>,
  fallbackWeaponKind?: RivenWeaponKind | null,
  fallbackWeaponSlug?: string,
): EvaluatedAuctionGrades {
  if (auction.item.attributes.length === 0) {
    return { statGrades: [], posSummary: { allGraded: false, gradedCount: 0 } };
  }

  const weapon = auction.item.weapon_url_name
    ? weaponMap.get(auction.item.weapon_url_name)
    : undefined;
  const weaponKind =
    resolveWeaponKind(
      weapon?.rivenType,
      weapon?.slug ?? auction.item.weapon_url_name ?? fallbackWeaponSlug,
      weapon?.name ?? auction.item.weapon_url_name,
    ) ??
    fallbackWeaponKind ??
    null;

  const rank =
    auction.item.mod_rank != null &&
    Number.isInteger(auction.item.mod_rank) &&
    auction.item.mod_rank >= 0 &&
    auction.item.mod_rank <= 8
      ? auction.item.mod_rank
      : null;

  const posCount = auction.item.attributes.filter((at) => at.positive).length;
  const hasNeg = auction.item.attributes.some((at) => !at.positive);

  const statGrades = auction.item.attributes.map((attr) => {
    if (!weaponKind) return null;
    const meta = attrMap.get(attr.url_name);
    const mag = Math.abs(attr.value || 0);
    const isMultDisplay =
      (meta?.unit === "multiply" || attr.url_name.includes("damage_vs_")) &&
      mag > 0 &&
      mag <= 2.5;
    return gradeRivenStat({
      slug: attr.url_name,
      name: meta?.name,
      positive: attr.positive,
      magnitude: mag,
      unit: isMultDisplay ? "x" : meta?.unit === "percent" ? "%" : null,
      positiveCount: posCount,
      hasNegative: hasNeg,
      weaponKind,
      rank,
    });
  });

  const posGrades = auction.item.attributes
    .map((attr, idx) => (attr.positive ? statGrades[idx] : null))
    .filter((g): g is StatGradeResult => g !== null);

  return {
    statGrades,
    posSummary: summarizePositiveGrades(posGrades),
  };
}

/** Builds a Warframe in-game `/w` whisper message for a Riven auction. */
export function buildRivenWhisper(
  auction: MarketAuction,
  weaponMap: Map<string, CachedRivenWeapon>,
): string | null {
  const seller = auction.owner?.ingame_name;
  if (!seller) return null;
  const weaponName =
    (auction.item.weapon_url_name
      ? weaponMap.get(auction.item.weapon_url_name)?.name
      : undefined) ??
    auction.item.weapon_url_name ??
    "Riven";
  const full = auction.item.name ? `${weaponName} ${auction.item.name}` : weaponName;
  const price = auction.buyout_price ?? auction.starting_price;
  return `/w ${seller} Hi! I would like to buy your ${full} riven for ${price} platinum. (warframe.market)`;
}

/** Case-insensitive check for whether a seller IGN belongs to the signed-in user. */
export function isSameIngameName(a?: string | null, b?: string | null): boolean {
  if (!a || !b) return false;
  return a.trim().toLowerCase() === b.trim().toLowerCase();
}
