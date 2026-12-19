/**
 * Warframe 2026 Riven Stat Tier grading engine (ported from remesis/RivenLens `native/grading.py`).
 *
 * Uses the unified 2026 disposition (1.2), official attenuation/curse-boost model,
 * and all 7 weapon class baseline tables (including 2026 Riven Splicing stats).
 */

import rawBaselines from "../data/rivenBaselines.json";

export type RivenWeaponKind =
  | "Rifle"
  | "Shotgun"
  | "Pistol"
  | "Melee"
  | "Kitgun"
  | "Zaw"
  | "Archgun";

export type RivenGrade =
  | "S"
  | "A+"
  | "A"
  | "A-"
  | "B+"
  | "B"
  | "B-"
  | "C+"
  | "C"
  | "C-"
  | "F";

interface TraitBaseline {
  v: number;
  u: string;
  rev: boolean;
  step: number;
  fl: boolean;
  pos: boolean;
  neg: boolean;
  sp?: boolean;
}

type BaselinesByKind = Record<RivenWeaponKind, Record<string, TraitBaseline>>;
const BASELINES = rawBaselines as unknown as BaselinesByKind;

/** Warframe 2026 unified Riven disposition multiplier (RivenLens `catalog.py`). */
export const RIVEN_DISPOSITION = 1.2;

const RANGE_MODEL = {
  maxRank: 8,
  strength: 10,
  variation: [0.9, 1.1] as const,
  specificFit: 1.5,
  buffAttenuation: [0, 1, 0.66, 0.5, 0.4, 0.35],
  curseByBuffCount: [0, 1, 0.33, 0.5, 1.25, 1.5],
  curseBoost: 1.25,
};

export const GRADES: ReadonlyArray<readonly [RivenGrade, number, number]> = [
  ["S", 9.5, 10],
  ["A+", 7.5, 9.5],
  ["A", 5.5, 7.5],
  ["A-", 3.5, 5.5],
  ["B+", 1.5, 3.5],
  ["B", -1.5, 1.5],
  ["B-", -3.5, -1.5],
  ["C+", -5.5, -3.5],
  ["C", -7.5, -5.5],
  ["C-", -9.5, -7.5],
  ["F", -10, -9.5],
];

export const GRADE_COLORS: Record<RivenGrade, string> = {
  S: "#39ff14",
  "A+": "#55ff00",
  A: "#83ff00",
  "A-": "#b5ff00",
  "B+": "#eaff00",
  B: "#ffe000",
  "B-": "#ffc400",
  "C+": "#ff9a00",
  C: "#ff6b00",
  "C-": "#ff3b00",
  F: "#ff1744",
};

export const NEGATIVE_GRADE_NOTE =
  "Higher negative grades mean a stronger penalty, not a better negative.";

export interface TraitRange {
  low: number;
  high: number;
  mean: number;
  unit: string;
  precision: number;
}

export interface StatGradeResult {
  grade?: RivenGrade;
  color?: string;
  /** Roll quality relative to mean in [-10, +10] percent. */
  quality?: number;
  boundary?: boolean;
  range?: TraitRange;
  rangeText?: string;
  tooltip: string;
  status: "graded" | "invalid" | "unknown";
}

/**
 * Authoritative Warframe weapon-class overrides for weapons that Warframe.market v2 classifies
 * under `"rifle"` / `"primary"` / `"sentinel"` even though Warframe uses Archgun / Shotgun /
 * Pistol / Melee Riven baseline tables for them.
 */
const ARCHGUN_KEYS = new Set([
  "arbucep",
  "ayanga",
  "cortege",
  "corvas",
  "corvasprime",
  "cyngas",
  "dualdecurion",
  "dualdecurions",
  "fluctus",
  "grattler",
  "imperator",
  "imperatorvandal",
  "kuvaayanga",
  "kuvagrattler",
  "larkspur",
  "larkspurprime",
  "mandonel",
  "mausolon",
  "morgha",
  "phaedra",
  "prismadualdecurion",
  "prismadualdecurions",
  "velocitus",
]);

const SHOTGUN_KEYS = new Set([
  "arcaplasmor",
  "astilla",
  "astillaprime",
  "bassocyst",
  "boar",
  "boarprime",
  "bubonico",
  "cedo",
  "cedoprime",
  "codabassocyst",
  "convectrix",
  "corinth",
  "corinthprime",
  "drakgoon",
  "exergis",
  "felarx",
  "hek",
  "kohm",
  "kuvadrakgoon",
  "kuvahek",
  "kuvakohm",
  "kuvasobek",
  "mk1boar",
  "mk1strun",
  "phage",
  "phantasma",
  "phantasmaprime",
  "sanctitigris",
  "sobek",
  "steflos",
  "strun",
  "strunprime",
  "strunwraith",
  "sweeper",
  "sweeperprime",
  "tenetarcaplasmor",
  "tigris",
  "tigrisprime",
  "vaykorhek",
]);

const PISTOL_OVERRIDE_KEYS = new Set([
  "burstlaser",
  "burstlaserprime",
  "prismaburstlaser",
]);

const MELEE_OVERRIDE_KEYS = new Set([
  "deconstructor",
  "deconstructorprime",
]);

/** Resolves Warframe.market `rivenType` + weapon name/slug to one of the 7 RivenLens weapon classes. */
export function resolveWeaponKind(
  rivenType?: string | null,
  weaponSlug?: string | null,
  weaponName?: string | null,
): RivenWeaponKind | null {
  const candidates = [weaponSlug, weaponName]
    .filter((v): v is string => Boolean(v && v.trim()))
    .map((v) => v.toLowerCase().replace(/[^a-z0-9]/g, ""));

  for (const key of candidates) {
    if (ARCHGUN_KEYS.has(key)) return "Archgun";
    if (SHOTGUN_KEYS.has(key)) return "Shotgun";
    if (MELEE_OVERRIDE_KEYS.has(key)) return "Melee";
    if (PISTOL_OVERRIDE_KEYS.has(key)) return "Pistol";
  }

  const rt = (rivenType ?? "").trim().toLowerCase();
  const rtCompact = rt.replace(/[-_\s]/g, "");
  if (rtCompact === "archgun") return "Archgun";
  if (rt === "shotgun") return "Shotgun";
  if (rt === "pistol" || rt === "secondary") return "Pistol";
  if (rt === "melee") return "Melee";
  if (rt === "kitgun") return "Kitgun";
  if (rt === "zaw") return "Zaw";
  if (rt === "rifle" || rt === "bow" || rt === "sniper" || rt === "sentinel") return "Rifle";
  return null;
}

/** Maps a Warframe.market attribute slug or display name to candidate RivenLens baseline IDs. */
function candidateTraitIds(slug: string, name: string | undefined, kind: RivenWeaponKind): string[] {
  const s = slug.trim().toLowerCase();
  const n = (name ?? "").trim().toLowerCase();
  const isMelee = kind === "Melee" || kind === "Zaw";

  const mapped: string[] = [];
  const push = (id: string) => {
    if (!mapped.includes(id)) mapped.push(id);
  };

  if (s === "base_damage_/_melee_damage" || s === "damage" || s === "melee_damage" || n === "damage" || n === "melee damage") {
    if (isMelee) push("melee-damage");
    push("damage");
  } else if (s === "fire_rate_/_attack_speed" || s === "fire_rate" || s === "attack_speed") {
    push("fire-rate-attack-speed");
  } else if (s === "electric_damage" || s === "electricity") {
    push("electricity");
  } else if (s === "heat_damage" || s === "heat") {
    push("heat");
  } else if (s === "cold_damage" || s === "cold") {
    push("cold");
  } else if (s === "toxin_damage" || s === "toxin") {
    push("toxin");
  } else if (s === "impact_damage" || s === "impact") {
    push("impact");
  } else if (s === "puncture_damage" || s === "puncture") {
    push("puncture");
  } else if (s === "slash_damage" || s === "slash") {
    push("slash");
  } else if (s === "recoil" || s === "weapon_recoil") {
    push("weapon-recoil");
  } else if (s === "damage_vs_grineer" || s === "damage_to_grineer") {
    push("damage-to-grineer");
  } else if (s === "damage_vs_corpus" || s === "damage_to_corpus") {
    push("damage-to-corpus");
  } else if (s === "damage_vs_infested" || s === "damage_to_infested") {
    push("damage-to-infested");
  } else if (s === "damage_vs_orokin" || s === "damage_to_orokin") {
    push("damage-to-orokin");
  } else if (s === "damage_vs_techrot" || s === "damage_to_techrot") {
    push("damage-to-techrot");
  } else if (s === "damage_vs_scaldra" || s === "damage_to_scaldra") {
    push("damage-to-scaldra");
  } else if (s === "channeling_damage" || s === "initial_combo") {
    push("initial-combo");
  } else if (s === "channeling_efficiency" || s === "heavy_attack_efficiency") {
    push("heavy-attack-efficiency");
  } else if (
    s === "chance_to_gain_combo_count" ||
    s === "additional_combo_count_chance" ||
    s === "chance_to_gain_extra_combo_count"
  ) {
    push("additional-combo-count-chance");
    push("chance-to-gain-combo-count");
  } else if (
    s === "critical_chance_on_slide_attack" ||
    s === "critical_chance_for_slide_attack"
  ) {
    push("critical-chance-for-slide-attack");
  } else if (s === "weak_point_damage" || s === "weakpoint_damage") {
    push("weakpoint-damage");
  } else if (s === "weak_point_critical_chance" || s === "weakpoint_critical_chance") {
    push("weakpoint-critical-chance");
  } else if (s === "viral_damage" || s === "viral") {
    push("viral");
  } else if (s === "corrosive_damage" || s === "corrosive") {
    push("corrosive");
  } else if (s === "blast_damage" || s === "blast") {
    push("blast");
  } else if (s === "gas_damage" || s === "gas") {
    push("gas");
  } else if (s === "magnetic_damage" || s === "magnetic") {
    push("magnetic");
  } else if (s === "radiation_damage" || s === "radiation") {
    push("radiation");
  }

  // Generic hyphenated slug + name fallbacks
  push(s.replace(/_/g, "-"));
  if (n) {
    push(n.replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, ""));
  }
  return mapped;
}

function lookupBaseline(
  kind: RivenWeaponKind,
  slug: string,
  name: string | undefined,
  positive: boolean,
): TraitBaseline | null {
  const table = BASELINES[kind];
  if (!table) return null;
  let fallback: TraitBaseline | null = null;
  for (const id of candidateTraitIds(slug, name, kind)) {
    const entry = table[id];
    if (!entry) continue;
    if (positive ? entry.pos : entry.neg) {
      return entry;
    }
    if (!fallback) fallback = entry;
  }
  return fallback;
}

function roundWithMode(value: number, step: number, floorMode: boolean, precision: number): number {
  const scaled = value / step;
  const integral = floorMode
    ? Math.floor(scaled + 1e-8)
    : Math.sign(scaled) * Math.floor(Math.abs(scaled) + 0.5 + 1e-8);
  const factor = Math.pow(10, precision);
  return Math.round(integral * step * factor) / factor;
}

export function formatRange(range: TraitRange): string {
  const { precision, unit, low, high } = range;
  const show = (n: number) =>
    unit === "x"
      ? n.toFixed(precision)
      : `${n < 0 ? "−" : "+"}${Math.abs(n).toFixed(precision)}`;
  const suffix = unit === "x" ? "×" : unit === "%" ? "%" : unit ? ` ${unit}` : "";
  return `${show(low)} to ${show(high)}${suffix}`;
}

function findGrade(quality: number): RivenGrade {
  const clamped = Math.max(-10, Math.min(10, quality));
  for (const [name, lo] of GRADES) {
    if (clamped >= lo) return name;
  }
  return "F";
}

export const GRADE_TIERS: ReadonlyArray<RivenGrade> = [
  "S",
  "A+",
  "A",
  "A-",
  "B+",
  "B",
  "B-",
  "C+",
  "C",
  "C-",
  "F",
];

/** Returns true if `actual` is equal to or higher than `minimum` (e.g. `A+` >= `B+`). */
export function gradeMeetsMinimum(actual: RivenGrade, minimum: RivenGrade): boolean {
  const actualIdx = GRADE_TIERS.indexOf(actual);
  const minIdx = GRADE_TIERS.indexOf(minimum);
  if (actualIdx === -1 || minIdx === -1) return false;
  return actualIdx <= minIdx;
}

export interface PositiveGradeSummary {
  allGraded: boolean;
  gradedCount: number;
  minGrade?: RivenGrade;
  bestGrade?: RivenGrade;
  avgGrade?: RivenGrade;
  avgColor?: string;
  avgQuality?: number;
  tooltip?: string;
}

/** Summarizes the positive-stat grades on a Riven card (min, best, and combined average grade). */
export function summarizePositiveGrades(
  positiveResults: StatGradeResult[],
): PositiveGradeSummary {
  const graded = positiveResults.filter(
    (r): r is StatGradeResult & { grade: RivenGrade; quality: number } =>
      r.status === "graded" && Boolean(r.grade) && Number.isFinite(r.quality),
  );
  if (graded.length === 0) {
    return { allGraded: false, gradedCount: 0 };
  }
  const allGraded = graded.length === positiveResults.length && positiveResults.length >= 2;
  let minIdx = -1;
  let bestIdx = GRADE_TIERS.length;
  let sumQ = 0;

  for (const g of graded) {
    const idx = GRADE_TIERS.indexOf(g.grade);
    if (idx > minIdx) minIdx = idx;
    if (idx < bestIdx) bestIdx = idx;
    sumQ += g.quality;
  }

  const avgQuality = sumQ / graded.length;
  const avgGrade = findGrade(avgQuality);
  const minGrade = GRADE_TIERS[minIdx];
  const bestGrade = GRADE_TIERS[bestIdx];
  const qStr = `${avgQuality >= 0 ? "+" : ""}${avgQuality.toFixed(1)}%`;

  return {
    allGraded,
    gradedCount: graded.length,
    minGrade,
    bestGrade,
    avgGrade,
    avgColor: GRADE_COLORS[avgGrade],
    avgQuality,
    tooltip: `Average positive grade: ${avgGrade} (${qStr} mean across ${graded.length} positive stats • Best: ${bestGrade}, Lowest: ${minGrade})`,
  };
}

export interface GradeStatInput {
  slug: string;
  name?: string;
  positive: boolean;
  /** Unsigned user/OCR value magnitude (e.g. `172.5`, `109.2`, `0.6`, `3.1`). */
  magnitude: number;
  unit?: string | null;
  /** Number of positive traits on the Riven card (2 or 3). */
  positiveCount: number;
  /** Whether the Riven card has a negative curse trait. */
  hasNegative: boolean;
  weaponKind: RivenWeaponKind | null;
  /** Mod rank (0..=8) or null if unknown. */
  rank: number | null;
  disposition?: number;
}

export function gradeRivenStat(input: GradeStatInput): StatGradeResult {
  const {
    slug,
    name,
    positive,
    magnitude,
    unit,
    positiveCount,
    hasNegative,
    weaponKind,
    rank,
    disposition = RIVEN_DISPOSITION,
  } = input;

  if (!Number.isFinite(magnitude) || magnitude <= 0) {
    return { status: "unknown", tooltip: "Enter a non-zero stat value to grade" };
  }
  if (!weaponKind) {
    return { status: "unknown", tooltip: "Select weapon to grade stats" };
  }
  if (rank == null || !Number.isInteger(rank) || rank < 0 || rank > RANGE_MODEL.maxRank) {
    return { status: "unknown", tooltip: "Rank unreadable — select R0–R8 above to grade" };
  }
  if (positiveCount < 2 || positiveCount > 3) {
    return { status: "unknown", tooltip: "Need 2 or 3 positive stats to determine roll layout" };
  }

  const trait = lookupBaseline(weaponKind, slug, name, positive);
  if (!trait || !Number.isFinite(trait.v)) {
    return { status: "unknown", tooltip: `No baseline table for this stat on ${weaponKind}` };
  }

  const negative = !positive;
  if ((positive && !trait.pos) || (negative && (!trait.neg || !hasNegative))) {
    return { status: "unknown", tooltip: "Check stat polarity or layout" };
  }

  const attenuation = negative
    ? RANGE_MODEL.curseByBuffCount[positiveCount]
    : RANGE_MODEL.buffAttenuation[positiveCount] * (hasNegative ? RANGE_MODEL.curseBoost : 1);

  const meanDelta =
    trait.v *
    RANGE_MODEL.strength *
    (rank + 1) *
    disposition *
    RANGE_MODEL.specificFit *
    attenuation *
    (trait.u === "%" ? 100 : 1) *
    (negative ? -1 : 1) *
    (trait.rev ? -1 : 1);

  const shift = trait.u === "x" ? 1 : 0;
  const step = trait.step || 0.1;
  const precision = Math.max(0, -Math.round(Math.log10(step)));
  const [loMult, hiMult] = RANGE_MODEL.variation;

  const range: TraitRange = {
    low: roundWithMode(shift + meanDelta * loMult, step, trait.fl, precision),
    high: roundWithMode(shift + meanDelta * hiMult, step, trait.fl, precision),
    mean: shift + meanDelta,
    unit: trait.u,
    precision,
  };
  const rangeText = formatRange(range);

  // Convert unsigned UI magnitude into Warframe's signed displayed value.
  // Inverted stats (e.g. Weapon Recoil: v < 0, rev = false) display negative for buffs & positive for curses.
  const invertSign = (trait.v < 0) !== trait.rev;
  let displayed: number;
  if (trait.u === "x") {
    if (unit === "%" || magnitude > 2.5) {
      displayed = 1 + (positive ? magnitude : -magnitude) / 100;
    } else {
      displayed = magnitude;
    }
  } else if (invertSign) {
    displayed = positive ? -magnitude : magnitude;
  } else {
    displayed = positive ? magnitude : -magnitude;
  }

  const quality = ((displayed - shift) / meanDelta - 1) * 100;
  const lower = trait.fl ? displayed : displayed - step / 2;
  const upper = trait.fl ? displayed + step : displayed + step / 2;
  const e1 = ((lower - shift) / meanDelta - 1) * 100;
  const e2 = ((upper - shift) / meanDelta - 1) * 100;
  const loQ = Math.min(e1, e2);
  const hiQ = Math.max(e1, e2);

  if (loQ > 10 + 1e-7 || hiQ < -10 - 1e-7 || !Number.isFinite(quality)) {
    return {
      status: "invalid",
      range,
      rangeText,
      quality,
      tooltip: `Outside R${rank} range (${rangeText}). Check OCR value, weapon, or rank.`,
    };
  }

  const grade = findGrade(quality);
  const lowGrade = findGrade(loQ + 1e-7);
  const highGrade = findGrade(hiQ - 1e-7);
  const boundary = lowGrade !== highGrade;

  const qStr = `${quality >= 0 ? "+" : ""}${quality.toFixed(1)}%`;
  const parts: string[] = [
    `Tier ${grade} (${qStr} vs mean)`,
    `R${rank} range: ${rangeText}`,
  ];
  if (boundary) {
    parts.push(`Rounding boundary between ${highGrade} and ${lowGrade}`);
  }
  if (negative) {
    parts.push(NEGATIVE_GRADE_NOTE);
  }

  return {
    status: "graded",
    grade,
    color: GRADE_COLORS[grade],
    quality,
    boundary,
    range,
    rangeText,
    tooltip: parts.join("\n"),
  };
}
