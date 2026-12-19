import { useEffect, useMemo, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import {
  decodeRivenName,
  getAppSettings,
  getAuthUser,
  getItemSalesSummary,
  getRelatedItems,
  getRivenCatalog,
  getTopOrders,
  hideOverlayWindow,
  isTauriRuntime,
  openWfmDmInDashboard,
  scanScreenPriceCheck,
  searchRivenAuctions,
  sendItemToDashboard,
  sendRivenToDashboard,
} from "../api/tauri";
import type { ToggleableStat } from "../components/overlay/OverlayRivenPanel";
import type {
  AppSettings,
  AuthUser,
  CachedItem,
  CachedRivenAttribute,
  CachedRivenWeapon,
  IngameWhisperEvent,
  ItemSalesSummary,
  MarketAuction,
  OverlayPriceCheckPayload,
  ParsedRiven,
  TopOrders,
} from "../types/models";
import { applyAppTheme } from "../utils/dashboardHelpers";
import { buildRivenWhisper } from "../utils/rivenAuctions";
import { gradeRivenStat, resolveWeaponKind } from "../utils/rivenGrading";

/** Pure TypeScript controller for the in-game Price Check & Riven Auction Overlay (`#overlay`). */
export function useOverlayController() {
  const [payload, setPayload] = useState<OverlayPriceCheckPayload | null>(null);
  const [selectedItem, setSelectedItem] = useState<CachedItem | null>(null);
  const [relatedItems, setRelatedItems] = useState<CachedItem[]>([]);
  const [topOrders, setTopOrders] = useState<TopOrders | null>(null);
  const [salesSummary, setSalesSummary] = useState<ItemSalesSummary | null>(null);
  const [maxRankOnly, setMaxRankOnly] = useState(false);

  const [rivenWeapons, setRivenWeapons] = useState<CachedRivenWeapon[]>([]);
  const [rivenAttrs, setRivenAttrs] = useState<CachedRivenAttribute[]>([]);
  const [rivenWeaponSlug, setRivenWeaponSlug] = useState("");
  const [rivenNameInput, setRivenNameInput] = useState("");
  const [rivenRank, setRivenRank] = useState<number | null>(null);
  const [rivenStats, setRivenStats] = useState<ToggleableStat[]>([]);
  const [rivenAuctions, setRivenAuctions] = useState<MarketAuction[]>([]);
  const [rivenStatusFilter, setRivenStatusFilter] = useState<"ingame" | "online" | "all">("online");
  const [rivenPolicy, setRivenPolicy] = useState<"direct" | "with" | "all">("direct");
  const [valueTolerancePct, setValueTolerancePct] = useState<number>(25);
  const [searchingRivens, setSearchingRivens] = useState(false);

  const [loading, setLoading] = useState(false);
  const [copiedId, setCopiedId] = useState<string | null>(null);
  const [showRawOcr, setShowRawOcr] = useState(false);
  const [hotkeyLabel, setHotkeyLabel] = useState("Alt+D");
  const [debugMode, setDebugMode] = useState(false);
  const [debugShowRawOcr, setDebugShowRawOcr] = useState(false);
  const [debugShowDiagnostics, setDebugShowDiagnostics] = useState(false);
  const [recentWhisper, setRecentWhisper] = useState<IngameWhisperEvent | null>(null);
  const [authUser, setAuthUser] = useState<AuthUser | null>(null);

  const inTauri = isTauriRuntime();

  const weaponMap = useMemo(() => {
    const map = new Map<string, CachedRivenWeapon>();
    for (const w of rivenWeapons) map.set(w.slug, w);
    return map;
  }, [rivenWeapons]);

  const attrMap = useMemo(() => {
    const map = new Map<string, CachedRivenAttribute>();
    for (const a of rivenAttrs) map.set(a.slug, a);
    return map;
  }, [rivenAttrs]);

  useEffect(() => {
    document.documentElement.classList.add("overlay-mode");
    document.body.classList.add("overlay-mode");
    return () => {
      document.documentElement.classList.remove("overlay-mode");
      document.body.classList.remove("overlay-mode");
    };
  }, []);

  useEffect(() => {
    if (!inTauri) return;
    getAppSettings()
      .then((s) => {
        setHotkeyLabel(s.priceCheckHotkey || "Alt+D");
        setDebugMode(Boolean(s.debugMode));
        setDebugShowRawOcr(Boolean(s.debugShowRawOcr));
        setDebugShowDiagnostics(Boolean(s.debugShowDiagnostics));
        applyAppTheme(s.theme, { bg: s.customThemeBg, accent: s.customThemeAccent });
      })
      .catch(() => {});
    getAuthUser().then(setAuthUser).catch(() => {});
    getRivenCatalog()
      .then((cat) => {
        setRivenWeapons(cat.weapons);
        setRivenAttrs(cat.attributes);
      })
      .catch(() => {});
  }, [inTauri]);

  const applyPayload = (data: OverlayPriceCheckPayload) => {
    setPayload(data);
    setSelectedItem(data.selectedItem);
    setRelatedItems(data.relatedItems ?? []);
    setTopOrders(data.topOrders);
    setSalesSummary(data.salesSummary);
    setMaxRankOnly(Boolean(data.autoMaxRank));

    const parsedRiven = data.parsedCard?.riven;
    if (parsedRiven) {
      setRivenWeaponSlug(parsedRiven.weaponSlug ?? "");
      setRivenNameInput(parsedRiven.rivenName ?? "");
      setRivenRank(parsedRiven.modRank ?? data.parsedCard?.detectedRank ?? null);
      setRivenStats(
        parsedRiven.stats.map((s) => ({
          ...s,
          enabled: true,
          valueInput: s.value != null ? String(Math.abs(s.value)) : "0",
        })),
      );
      setRivenAuctions(data.rivenAuctions ?? []);
    } else {
      setRivenRank(null);
      setRivenStats([]);
      setRivenAuctions([]);
    }
  };

  useEffect(() => {
    if (!inTauri) return;
    const unlistenPrice = listen<OverlayPriceCheckPayload>("overlay:price-check", (event) => {
      applyPayload(event.payload);
      getAuthUser().then(setAuthUser).catch(() => {});
      if (event.payload.parsedCard?.riven) {
        setRivenWeapons((cur) => {
          if (cur.length === 0) {
            getRivenCatalog()
              .then((cat) => {
                setRivenWeapons(cat.weapons);
                setRivenAttrs(cat.attributes);
              })
              .catch(() => {});
          }
          return cur;
        });
      }
    });
    const unlistenCatalog = listen("riven-catalog:synced", () => {
      getRivenCatalog()
        .then((cat) => {
          setRivenWeapons(cat.weapons);
          setRivenAttrs(cat.attributes);
        })
        .catch(() => {});
    });
    const unlistenSettings = listen<AppSettings>("settings:updated", (event) => {
      if (event.payload.priceCheckHotkey) setHotkeyLabel(event.payload.priceCheckHotkey);
      setDebugMode(Boolean(event.payload.debugMode));
      setDebugShowRawOcr(Boolean(event.payload.debugShowRawOcr));
      setDebugShowDiagnostics(Boolean(event.payload.debugShowDiagnostics));
      applyAppTheme(event.payload.theme, {
        bg: event.payload.customThemeBg,
        accent: event.payload.customThemeAccent,
      });
    });
    const unlistenWhisper = listen<IngameWhisperEvent>("eelog:whisper", (event) => {
      setRecentWhisper(event.payload);
      const id = event.payload.id;
      setTimeout(() => {
        setRecentWhisper((cur) => (cur?.id === id ? null : cur));
      }, 10000);
    });

    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") hideOverlayWindow().catch(() => {});
    };
    window.addEventListener("keydown", onKeyDown);

    return () => {
      unlistenPrice.then((fn) => fn());
      unlistenCatalog.then((fn) => fn());
      unlistenSettings.then((fn) => fn());
      unlistenWhisper.then((fn) => fn());
      window.removeEventListener("keydown", onKeyDown);
    };
  }, [inTauri]);

  const markCopied = (id: string) => {
    setCopiedId(id);
    setTimeout(() => setCopiedId((cur) => (cur === id ? null : cur)), 1500);
  };

  const runRivenSearch = async (
    weaponSlug: string,
    stats: ToggleableStat[],
    policy: "direct" | "with" | "all",
  ) => {
    if (!inTauri || !weaponSlug) return;
    setSearchingRivens(true);
    try {
      const pos = stats
        .filter((s) => s.enabled && s.positive)
        .map((s) => s.slug)
        .slice(0, 3);
      const neg = stats.find((s) => s.enabled && !s.positive)?.slug ?? null;
      const list = await searchRivenAuctions({
        weaponUrlName: weaponSlug,
        positiveStats: pos,
        negativeStats: neg,
        buyoutPolicy: policy,
        sortBy: "price_asc",
      });
      setRivenAuctions(list);
    } finally {
      setSearchingRivens(false);
    }
  };

  const handleToggleRivenStat = (idx: number) => {
    const next = rivenStats.map((s, i) => (i === idx ? { ...s, enabled: !s.enabled } : s));
    setRivenStats(next);
    if (rivenWeaponSlug) runRivenSearch(rivenWeaponSlug, next, rivenPolicy);
  };

  const handleUpdateStatValue = (idx: number, raw: string) => {
    setRivenStats((prev) => prev.map((s, i) => (i === idx ? { ...s, valueInput: raw } : s)));
  };

  const handleZeroAllValues = () => {
    setRivenStats((prev) => prev.map((s) => ({ ...s, valueInput: "0" })));
  };

  const handleDecodeFromName = async () => {
    if (!inTauri || !rivenNameInput.trim()) return;
    const decoded = await decodeRivenName(rivenNameInput.trim(), rivenWeaponSlug || null);
    const next: ToggleableStat[] = decoded.slice(0, 3).map((d) => {
      const prev = rivenStats.find((s) => s.slug === d.slug && s.positive);
      const val = prev?.value ?? null;
      return {
        ...d,
        value: val,
        unit: prev?.unit ?? null,
        source: val != null ? "both" : "name",
        enabled: true,
        valueInput: prev ? prev.valueInput : "0",
      };
    });
    const neg = rivenStats.find((s) => !s.positive);
    if (neg) next.push(neg);
    setRivenStats(next);
    if (rivenWeaponSlug) runRivenSearch(rivenWeaponSlug, next, rivenPolicy);
  };

  const handleSendToCreateAuction = async () => {
    if (!inTauri) return;
    const weapon = weaponMap.get(rivenWeaponSlug);
    const riven: ParsedRiven = {
      weaponSlug: rivenWeaponSlug || null,
      weaponName: weapon?.name ?? payload?.parsedCard?.riven?.weaponName ?? null,
      rivenName: rivenNameInput.trim() || payload?.parsedCard?.riven?.rivenName || "",
      masteryRank: payload?.parsedCard?.riven?.masteryRank ?? null,
      reRolls: payload?.parsedCard?.riven?.reRolls ?? null,
      modRank:
        rivenRank ?? payload?.parsedCard?.riven?.modRank ?? payload?.parsedCard?.detectedRank ?? null,
      nameStats: payload?.parsedCard?.riven?.nameStats ?? [],
      stats: rivenStats
        .filter((s) => s.enabled)
        .map((s) => {
          const parsedNum = parseFloat(s.valueInput);
          const absVal = Number.isFinite(parsedNum) && parsedNum !== 0 ? Math.abs(parsedNum) : null;
          const signedVal =
            absVal == null
              ? s.value
              : s.unit === "x"
                ? absVal
                : s.positive
                  ? absVal
                  : -absVal;
          return {
            slug: s.slug,
            name: s.name,
            positive: s.positive,
            value: signedVal,
            unit: s.unit,
            source: s.source,
          };
        }),
    };
    await sendRivenToDashboard(riven);
  };

  const hasActiveValueFilter = useMemo(
    () =>
      rivenStats.some((s) => {
        if (!s.enabled) return false;
        const n = parseFloat(s.valueInput);
        return Number.isFinite(n) && Math.abs(n) > 0;
      }),
    [rivenStats],
  );

  const filteredRivenAuctions = useMemo(() => {
    const tolFrac = valueTolerancePct / 100;
    return rivenAuctions.filter((a) => {
      if (rivenStatusFilter !== "all") {
        const st = a.owner?.status?.toLowerCase() ?? "offline";
        if (rivenStatusFilter === "ingame" && st !== "ingame") return false;
        if (rivenStatusFilter === "online" && st !== "ingame" && st !== "online") return false;
      }

      for (const st of rivenStats) {
        if (!st.enabled) continue;
        const target = Math.abs(parseFloat(st.valueInput) || 0);
        if (target <= 0) continue;

        const matchAttr = a.item.attributes.find(
          (at) => at.url_name === st.slug && at.positive === st.positive,
        );
        if (!matchAttr) return false;

        const actual = Math.abs(matchAttr.value);
        if (st.unit === "x" && target <= 2.5) {
          if (actual <= 2.5) {
            if (Math.abs(actual - target) > 0.16) return false;
          } else {
            const pctTarget = Math.abs((target - 1.0) * 100.0);
            const margin = Math.max(pctTarget * tolFrac, 5.0);
            if (actual < pctTarget - margin || actual > pctTarget + margin) return false;
          }
        } else {
          const margin = Math.max(target * tolFrac, 2.0);
          if (actual < target - margin || actual > target + margin) return false;
        }
      }
      return true;
    });
  }, [rivenAuctions, rivenStatusFilter, rivenStats, valueTolerancePct]);

  const activeWeapon = useMemo(
    () => weaponMap.get(rivenWeaponSlug) ?? null,
    [weaponMap, rivenWeaponSlug],
  );

  const activeWeaponKind = useMemo(
    () =>
      resolveWeaponKind(
        activeWeapon?.rivenType,
        activeWeapon?.slug ?? rivenWeaponSlug,
        activeWeapon?.name ?? payload?.parsedCard?.riven?.weaponName,
      ),
    [activeWeapon, rivenWeaponSlug, payload],
  );

  const statGrades = useMemo(() => {
    const posCount = rivenStats.filter((s) => s.positive).length;
    const hasNeg = rivenStats.some((s) => !s.positive);
    return rivenStats.map((st) => {
      const typed = Math.abs(parseFloat(st.valueInput) || 0);
      const mag = typed > 0 ? typed : Math.abs(st.value ?? 0);
      return gradeRivenStat({
        slug: st.slug,
        name: st.name,
        positive: st.positive,
        magnitude: mag,
        unit: st.unit,
        positiveCount: posCount,
        hasNegative: hasNeg,
        weaponKind: activeWeaponKind,
        rank: rivenRank,
      });
    });
  }, [rivenStats, activeWeaponKind, rivenRank]);

  const handleClose = async () => {
    if (inTauri) await hideOverlayWindow();
  };

  const handleScanNow = async () => {
    if (!inTauri) return;
    setLoading(true);
    try {
      applyPayload(await scanScreenPriceCheck());
    } finally {
      setLoading(false);
    }
  };

  const handleSelectMatch = async (item: CachedItem) => {
    setSelectedItem(item);
    setMaxRankOnly(false);
    setLoading(true);
    const alreadyInRelated = relatedItems.some((r) => r.id === item.id);
    try {
      const [orders, stats, related] = await Promise.all([
        getTopOrders(item.slug, null),
        getItemSalesSummary(item.slug, null).catch(() => null),
        alreadyInRelated ? Promise.resolve(null) : getRelatedItems(item.slug).catch(() => []),
      ]);
      setTopOrders(orders);
      setSalesSummary(stats);
      if (related !== null) setRelatedItems(related);
    } finally {
      setLoading(false);
    }
  };

  const handleToggleMaxRank = async () => {
    if (!selectedItem || selectedItem.maxRank == null) return;
    const next = !maxRankOnly;
    const targetRank = next ? selectedItem.maxRank : null;
    setMaxRankOnly(next);
    setLoading(true);
    try {
      const [orders, stats] = await Promise.all([
        getTopOrders(selectedItem.slug, targetRank),
        getItemSalesSummary(selectedItem.slug, targetRank).catch(() => null),
      ]);
      setTopOrders(orders);
      setSalesSummary(stats);
    } finally {
      setLoading(false);
    }
  };

  const handleSendItemToCreateOrder = async () => {
    if (!inTauri || !selectedItem) return;
    const rank =
      maxRankOnly && selectedItem.maxRank != null
        ? selectedItem.maxRank
        : payload?.parsedCard?.detectedRank ?? null;
    const lowestSell = topOrders?.sell[0]?.platinum ?? null;
    const avgPlat =
      salesSummary?.avgPrice24h != null ? Math.max(1, Math.round(salesSummary.avgPrice24h)) : null;
    await sendItemToDashboard({
      item: selectedItem,
      rank,
      suggestedPlatinum: lowestSell ?? avgPlat,
    });
  };

  const copyWhisper = async (orderId: string, seller: string, platinum: number) => {
    if (!selectedItem) return;
    const text = `/w ${seller} Hi! I want to buy: "${selectedItem.name}" for ${platinum} platinum. (warframe.market)`;
    await navigator.clipboard.writeText(text);
    markCopied(orderId);
  };

  const whisperOnWfm = async (
    orderId: string,
    seller: string,
    platinum: number,
    userId?: string | null,
  ) => {
    if (!selectedItem) return;
    const msg = `Hi! I want to buy: "${selectedItem.name}" for ${platinum} platinum. (warframe.market)`;
    markCopied(`wfm-${orderId}`);
    if (inTauri) openWfmDmInDashboard(seller, userId ?? null, msg).catch(() => {});
  };

  const copyRivenWhisper = async (auction: MarketAuction) => {
    const text = buildRivenWhisper(auction, weaponMap);
    if (!text) return;
    await navigator.clipboard.writeText(text);
    markCopied(auction.id);
  };

  const whisperRivenOnWfm = async (auction: MarketAuction) => {
    const seller = auction.owner?.ingame_name;
    if (!seller) return;
    const raw = buildRivenWhisper(auction, weaponMap) ?? "";
    const msg = raw.replace(/^\/w\s+\S+\s*/i, "").trim();
    markCopied(`wfm-${auction.id}`);
    if (inTauri) openWfmDmInDashboard(seller, auction.owner?.id ?? null, msg).catch(() => {});
  };

  const copyWhisperReply = async (whisper: IngameWhisperEvent) => {
    await navigator.clipboard.writeText(`/w ${whisper.sender} `);
    markCopied(whisper.id);
  };

  const isRivenMode = Boolean(payload?.parsedCard?.isRiven);
  const posCount = rivenStats.filter((s) => s.positive).length;
  const negCount = rivenStats.filter((s) => !s.positive).length;

  const copyBugSnapshot = async () => {
    if (!payload) return;
    const snapshot = {
      version: "0.1.0",
      elapsedMs: payload.elapsedMs,
      ocrPassUsed: payload.ocrPassUsed ?? null,
      mode: isRivenMode
        ? "riven"
        : payload.untradableName
          ? "untradable"
          : selectedItem
            ? "item"
            : "unmatched",
      selectedItem: selectedItem
        ? { slug: selectedItem.slug, name: selectedItem.name, maxRank: selectedItem.maxRank ?? null }
        : null,
      detectedRank: payload.parsedCard?.detectedRank ?? null,
      riven: isRivenMode
        ? {
            weaponSlug: rivenWeaponSlug || null,
            weaponClass: activeWeaponKind,
            rivenName: rivenNameInput,
            rank: rivenRank,
            layout: `${posCount}p${negCount}n`,
            stats: rivenStats.map((s, idx) => ({
              slug: s.slug,
              positive: s.positive,
              value: s.valueInput,
              unit: s.unit ?? null,
              source: s.source,
              grade: statGrades[idx]?.grade ?? statGrades[idx]?.status ?? null,
              range: statGrades[idx]?.rangeText ?? null,
            })),
          }
        : null,
      ocrLines: payload.ocrLines,
    };
    await navigator.clipboard.writeText(JSON.stringify(snapshot, null, 2));
    markCopied("debug-snapshot");
  };

  return {
    payload,
    selectedItem,
    relatedItems,
    topOrders,
    salesSummary,
    maxRankOnly,
    rivenWeapons,
    weaponMap,
    attrMap,
    rivenWeaponSlug,
    rivenNameInput,
    rivenRank,
    rivenStats,
    statGrades,
    rivenAuctions,
    filteredRivenAuctions,
    rivenStatusFilter,
    rivenPolicy,
    valueTolerancePct,
    searchingRivens,
    hasActiveValueFilter,
    activeWeaponKind,
    isRivenMode,
    posCount,
    negCount,
    loading,
    copiedId,
    showRawOcr,
    hotkeyLabel,
    debugMode,
    debugShowRawOcr,
    debugShowDiagnostics,
    recentWhisper,
    authUser,
    setRivenRank,
    setRivenNameInput,
    setRivenStatusFilter,
    setValueTolerancePct,
    setShowRawOcr,
    dismissWhisper: () => setRecentWhisper(null),
    onChangeWeapon: (slug: string) => {
      setRivenWeaponSlug(slug);
      if (slug) runRivenSearch(slug, rivenStats, rivenPolicy);
    },
    onChangePolicy: (policy: "direct" | "with" | "all") => {
      setRivenPolicy(policy);
      if (rivenWeaponSlug) runRivenSearch(rivenWeaponSlug, rivenStats, policy);
    },
    onSearchRivens: () => runRivenSearch(rivenWeaponSlug, rivenStats, rivenPolicy),
    handleClose,
    handleScanNow,
    handleSelectMatch,
    handleToggleMaxRank,
    handleSendItemToCreateOrder,
    handleToggleRivenStat,
    handleUpdateStatValue,
    handleZeroAllValues,
    handleDecodeFromName,
    handleSendToCreateAuction,
    copyWhisper,
    whisperOnWfm,
    copyRivenWhisper,
    whisperRivenOnWfm,
    copyWhisperReply,
    copyBugSnapshot,
  };
}
