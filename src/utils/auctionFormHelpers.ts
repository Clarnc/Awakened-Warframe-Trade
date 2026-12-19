import type {
  AuctionRivenAttribute,
  CachedRivenAttribute,
  CachedRivenWeapon,
} from "../types/models";
import {
  gradeRivenStat,
  resolveWeaponKind,
  summarizePositiveGrades,
  type StatGradeResult,
} from "./rivenGrading";

export const RIVEN_POLARITIES = ["madurai", "vazarin", "naramon", "zenurik"] as const;

export function buildAttributeOptions(attributes: CachedRivenAttribute[]) {
  return [
    { value: "", label: "Select attribute..." },
    ...attributes.map((a) => ({ value: a.slug, label: a.name })),
  ];
}

export function filterRivenWeapons(
  weapons: CachedRivenWeapon[],
  weaponQuery: string,
  selectedWeapon: CachedRivenWeapon | null,
): CachedRivenWeapon[] {
  const q = weaponQuery.trim().toLowerCase();
  if (!q || (selectedWeapon && q === selectedWeapon.name.toLowerCase())) return [];
  return weapons.filter((w) => w.name.toLowerCase().includes(q)).slice(0, 8);
}

export function evaluateFormRivenGrades(
  rivenAttrs: AuctionRivenAttribute[],
  modRank: string,
  attrMap: Map<string, CachedRivenAttribute>,
  selectedWeapon: CachedRivenWeapon | null,
  weaponQuery: string,
) {
  const weaponKind = resolveWeaponKind(
    selectedWeapon?.rivenType,
    selectedWeapon?.slug,
    selectedWeapon?.name ?? weaponQuery,
  );
  const parsedRank = Number(modRank);
  const rankVal =
    modRank.trim() !== "" && Number.isInteger(parsedRank) && parsedRank >= 0 && parsedRank <= 8
      ? parsedRank
      : null;
  const validAttrs = rivenAttrs.filter((a) => Boolean(a.url_name));
  const posCount = validAttrs.filter((a) => a.positive).length;
  const hasNeg = validAttrs.some((a) => !a.positive);

  const statGrades: StatGradeResult[] = rivenAttrs.map((attr) => {
    if (!attr.url_name) {
      return { status: "unknown", tooltip: "Select an attribute to grade" };
    }
    const meta = attrMap.get(attr.url_name);
    const mag = Math.abs(attr.value || 0);
    const unitHint =
      meta?.unit === "multiply" || (attr.url_name.includes("damage_vs_") && mag <= 2.5)
        ? "x"
        : meta?.unit === "percent"
          ? "%"
          : null;
    return gradeRivenStat({
      slug: attr.url_name,
      name: meta?.name,
      positive: attr.positive,
      magnitude: mag,
      unit: unitHint,
      positiveCount: posCount,
      hasNegative: hasNeg,
      weaponKind,
      rank: rankVal,
    });
  });

  const posSummary = summarizePositiveGrades(
    rivenAttrs
      .map((a, i) => (a.positive ? statGrades[i] : null))
      .filter((g): g is StatGradeResult => g !== null),
  );

  return { weaponKind, statGrades, posSummary };
}
