import { FormEvent, useEffect, useMemo, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import {
  closeAuction,
  createRivenAuction,
  decodeRivenName,
  getLichWeapons,
  getMyAuctions,
  getRivenCatalog,
  searchLichAuctions,
  searchRivenAuctions,
  setAllAuctionsVisibility,
  syncRivenCatalog,
  updateAuction,
} from "../api/tauri";
import type { AuctionEditState } from "../components/auctions/AuctionCard";
import type { RollLayoutFilter } from "../components/auctions/SearchAuctionsPanel";
import type {
  AuctionRivenAttribute,
  AuthUser,
  CachedRivenAttribute,
  CachedRivenWeapon,
  LichWeapon,
  MarketAuction,
  ParsedRiven,
} from "../types/models";
import { buildRivenWhisper, evaluateAuctionGrades } from "../utils/rivenAuctions";
import { RivenGrade, gradeMeetsMinimum } from "../utils/rivenGrading";

export type AuctionsSubTab = "mine" | "create" | "search" | "lich";

const EMPTY_EDIT_STATE: AuctionEditState = {
  directSale: true,
  startPrice: "100",
  buyoutPrice: "100",
  note: "",
};

interface UseAuctionsControllerArgs {
  inTauri: boolean;
  authUser: AuthUser | null;
  initialSubTab?: AuctionsSubTab;
  prefillRiven?: ParsedRiven | null;
  onPrefillConsumed?: () => void;
  onAuctionCreated?: () => void;
  onWhisperOnWfm?: (
    username: string,
    message?: string,
    feedbackKey?: string,
    userId?: string | null,
  ) => void;
  onError: (msg: string | null) => void;
}

/** Pure TypeScript controller for the Auctions & Riven Contracts tab. */
export function useAuctionsController({
  inTauri,
  authUser,
  initialSubTab = "search",
  prefillRiven,
  onPrefillConsumed,
  onAuctionCreated,
  onWhisperOnWfm,
  onError,
}: UseAuctionsControllerArgs) {
  const [subTab, setSubTab] = useState<AuctionsSubTab>(initialSubTab);
  const [weapons, setWeapons] = useState<CachedRivenWeapon[]>([]);
  const [attributes, setAttributes] = useState<CachedRivenAttribute[]>([]);
  const [loadingCatalog, setLoadingCatalog] = useState(false);

  const [myAuctions, setMyAuctions] = useState<MarketAuction[]>([]);
  const [loadingMine, setLoadingMine] = useState(false);
  const [editingAuctionId, setEditingAuctionId] = useState<string | null>(null);
  const [editState, setEditState] = useState<AuctionEditState>(EMPTY_EDIT_STATE);
  const [savingAuctionId, setSavingAuctionId] = useState<string | null>(null);
  const [bulkVisBusy, setBulkVisBusy] = useState<"hide" | "show" | null>(null);

  const [weaponQuery, setWeaponQuery] = useState("");
  const [selectedWeapon, setSelectedWeapon] = useState<CachedRivenWeapon | null>(null);
  const [rivenName, setRivenName] = useState("");
  const [masteryLevel, setMasteryLevel] = useState("12");
  const [modRank, setModRank] = useState("8");
  const [reRolls, setReRolls] = useState("0");
  const [polarity, setPolarity] = useState<string>("madurai");
  const [directSale, setDirectSale] = useState(true);
  const [startingPrice, setStartingPrice] = useState("100");
  const [buyoutPrice, setBuyoutPrice] = useState("200");
  const [note, setNote] = useState("");
  const [rivenAttrs, setRivenAttrs] = useState<AuctionRivenAttribute[]>([
    { url_name: "", value: 0, positive: true },
    { url_name: "", value: 0, positive: true },
  ]);
  const [posting, setPosting] = useState(false);

  const [searchWeaponQuery, setSearchWeaponQuery] = useState("");
  const [searchWeapon, setSearchWeapon] = useState<CachedRivenWeapon | null>(null);
  const [searchPos1, setSearchPos1] = useState("");
  const [searchPos2, setSearchPos2] = useState("");
  const [searchPos3, setSearchPos3] = useState("");
  const [searchNeg, setSearchNeg] = useState("");
  const [rollFilter, setRollFilter] = useState<RollLayoutFilter>("all");
  const [minAllPosGrade, setMinAllPosGrade] = useState<RivenGrade | "">("");
  const [minAvgPosGrade, setMinAvgPosGrade] = useState<RivenGrade | "">("");
  const [minBestPosGrade, setMinBestPosGrade] = useState<RivenGrade | "">("");
  const [searchPolicy, setSearchPolicy] = useState("all");
  const [statusFilter, setStatusFilter] = useState<"all" | "online" | "ingame">("online");
  const [searchResults, setSearchResults] = useState<MarketAuction[]>([]);
  const [searching, setSearching] = useState(false);
  const [copiedId, setCopiedId] = useState<string | null>(null);

  // Kuva Lich & Tenet Sister search state
  const [lichType, setLichType] = useState<"lich" | "sister">("lich");
  const [lichWeapons, setLichWeapons] = useState<LichWeapon[]>([]);
  const [sisterWeapons, setSisterWeapons] = useState<LichWeapon[]>([]);
  const [loadingLichWeapons, setLoadingLichWeapons] = useState(false);
  const [lichWeaponSlug, setLichWeaponSlug] = useState("");
  const [lichElement, setLichElement] = useState("");
  const [lichDamageMin, setLichDamageMin] = useState("");
  const [lichEphemera, setLichEphemera] = useState<"any" | "yes" | "no">("any");
  const [lichPolicy, setLichPolicy] = useState("direct");
  const [lichStatusFilter, setLichStatusFilter] = useState<"all" | "online" | "ingame">("online");
  const [lichResults, setLichResults] = useState<MarketAuction[]>([]);
  const [searchingLich, setSearchingLich] = useState(false);

  const weaponMap = useMemo(() => {
    const map = new Map<string, CachedRivenWeapon>();
    for (const w of weapons) map.set(w.slug, w);
    return map;
  }, [weapons]);

  const attrMap = useMemo(() => {
    const map = new Map<string, CachedRivenAttribute>();
    for (const a of attributes) map.set(a.slug, a);
    return map;
  }, [attributes]);

  useEffect(() => {
    if (!inTauri) return;
    setLoadingCatalog(true);
    getRivenCatalog()
      .then((cat) => {
        setWeapons(cat.weapons);
        setAttributes(cat.attributes);
      })
      .catch((e) => onError(String(e)))
      .finally(() => setLoadingCatalog(false));
  }, [inTauri]);

  const loadMyAuctions = async () => {
    onError(null);
    setLoadingMine(true);
    try {
      setMyAuctions(await getMyAuctions());
    } catch (e) {
      onError(String(e));
    } finally {
      setLoadingMine(false);
    }
  };

  useEffect(() => {
    if (!inTauri || subTab !== "lich") return;
    const loaded = lichType === "sister" ? sisterWeapons : lichWeapons;
    if (loaded.length > 0) return;
    setLoadingLichWeapons(true);
    getLichWeapons(lichType)
      .then((list) => {
        const sorted = [...list].sort((a, b) => a.itemName.localeCompare(b.itemName));
        if (lichType === "sister") setSisterWeapons(sorted);
        else setLichWeapons(sorted);
      })
      .catch((e) => onError(String(e)))
      .finally(() => setLoadingLichWeapons(false));
  }, [inTauri, subTab, lichType, lichWeapons.length, sisterWeapons.length]);

  useEffect(() => {
    if (!inTauri || !authUser || subTab !== "mine") return;
    loadMyAuctions();
  }, [inTauri, authUser, subTab]);

  useEffect(() => {
    if (!inTauri || !authUser) return;
    const unlisten = listen("auctions:updated", () => {
      getMyAuctions().then(setMyAuctions).catch(() => {});
    });
    return () => {
      unlisten.then((fn) => fn());
    };
  }, [inTauri, authUser]);

  useEffect(() => {
    if (!prefillRiven) return;
    setSubTab("create");
    if (prefillRiven.weaponSlug) {
      const w = weapons.find((x) => x.slug === prefillRiven.weaponSlug) ?? null;
      if (w) {
        setSelectedWeapon(w);
        setWeaponQuery(w.name);
      } else if (prefillRiven.weaponName) {
        setWeaponQuery(prefillRiven.weaponName);
      }
    }
    if (prefillRiven.rivenName) setRivenName(prefillRiven.rivenName);
    if (prefillRiven.masteryRank != null) setMasteryLevel(String(prefillRiven.masteryRank));
    if (prefillRiven.reRolls != null) setReRolls(String(prefillRiven.reRolls));
    if (prefillRiven.modRank != null) setModRank(String(prefillRiven.modRank));
    if (prefillRiven.stats.length > 0) {
      setRivenAttrs(
        prefillRiven.stats.slice(0, 4).map((s) => ({
          url_name: s.slug,
          value: s.value ?? 0,
          positive: s.positive,
        })),
      );
    }
    onPrefillConsumed?.();
  }, [prefillRiven, weapons]);

  const handleSyncCatalog = async () => {
    onError(null);
    setLoadingCatalog(true);
    try {
      const cat = await syncRivenCatalog();
      setWeapons(cat.weapons);
      setAttributes(cat.attributes);
    } catch (e) {
      onError(String(e));
    } finally {
      setLoadingCatalog(false);
    }
  };

  const handleDecodeRivenName = async () => {
    if (!inTauri || !rivenName.trim()) return;
    onError(null);
    try {
      const decoded = await decodeRivenName(rivenName.trim(), selectedWeapon?.slug ?? null);
      if (decoded.length === 0) {
        onError("Could not decode Riven affixes from that name (try e.g. Sati-toxiata or Critatis).");
        return;
      }
      setRivenAttrs(decoded.map((d) => ({ url_name: d.slug, value: 0, positive: true })));
    } catch (e) {
      onError(String(e));
    }
  };

  const filteredSearchResults = useMemo(() => {
    const hasGradeFilter = Boolean(minAllPosGrade || minAvgPosGrade || minBestPosGrade);
    return searchResults.filter((a) => {
      if (statusFilter !== "all") {
        const st = a.owner?.status?.toLowerCase() ?? "offline";
        if (statusFilter === "ingame" && st !== "ingame") return false;
        if (statusFilter === "online" && st !== "ingame" && st !== "online") return false;
      }
      if (searchPos3 === "__none__") {
        const posCount = a.item.attributes.filter((at) => at.positive).length;
        if (posCount !== 2) return false;
      }
      if (rollFilter !== "all") {
        const posCount = a.item.attributes.filter((at) => at.positive).length;
        const negCount = a.item.attributes.filter((at) => !at.positive).length;
        if (`${posCount}p${negCount}n` !== rollFilter) return false;
      }
      if (hasGradeFilter) {
        const { posSummary } = evaluateAuctionGrades(a, weaponMap, attrMap);
        if (
          minAllPosGrade &&
          (!posSummary.allGraded ||
            !posSummary.minGrade ||
            !gradeMeetsMinimum(posSummary.minGrade, minAllPosGrade))
        ) {
          return false;
        }
        if (
          minAvgPosGrade &&
          (!posSummary.allGraded ||
            !posSummary.avgGrade ||
            !gradeMeetsMinimum(posSummary.avgGrade, minAvgPosGrade))
        ) {
          return false;
        }
        if (
          minBestPosGrade &&
          (!posSummary.bestGrade || !gradeMeetsMinimum(posSummary.bestGrade, minBestPosGrade))
        ) {
          return false;
        }
      }
      return true;
    });
  }, [
    searchResults,
    searchPos3,
    statusFilter,
    rollFilter,
    minAllPosGrade,
    minAvgPosGrade,
    minBestPosGrade,
    weaponMap,
    attrMap,
  ]);

  const filteredLichResults = useMemo(() => {
    return lichResults.filter((a) => {
      if (lichStatusFilter === "all") return true;
      const st = a.owner?.status?.toLowerCase() ?? "offline";
      if (lichStatusFilter === "ingame") return st === "ingame";
      return st === "ingame" || st === "online";
    });
  }, [lichResults, lichStatusFilter]);

  const startEditingAuction = (auction: MarketAuction) => {
    onError(null);
    const isDirect =
      auction.is_direct_sell === true ||
      (auction.buyout_price != null && auction.buyout_price === auction.starting_price);
    setEditingAuctionId(auction.id);
    setEditState({
      directSale: isDirect,
      startPrice: String(auction.starting_price),
      buyoutPrice: auction.buyout_price != null ? String(auction.buyout_price) : "",
      note: auction.note ?? "",
    });
  };

  const handleSaveAuctionEdit = async (e: FormEvent, auction: MarketAuction) => {
    e.preventDefault();
    onError(null);
    setSavingAuctionId(auction.id);
    try {
      const start = Math.max(1, Number(editState.startPrice) || 1);
      const buyout = editState.directSale
        ? start
        : editState.buyoutPrice.trim()
          ? Math.max(start, Number(editState.buyoutPrice) || start)
          : null;
      const updated = await updateAuction(auction.id, {
        startingPrice: start,
        buyoutPrice: buyout,
        minimalReputation: auction.minimal_reputation ?? 0,
        visible: auction.visible !== false,
        note: editState.note.trim(),
      });
      setMyAuctions((prev) => prev.map((a) => (a.id === auction.id ? updated : a)));
      setEditingAuctionId(null);
    } catch (err) {
      onError(String(err));
    } finally {
      setSavingAuctionId(null);
    }
  };

  const handleToggleAuctionVisibility = async (auction: MarketAuction) => {
    onError(null);
    setSavingAuctionId(auction.id);
    try {
      const updated = await updateAuction(auction.id, {
        startingPrice: auction.starting_price,
        buyoutPrice: auction.buyout_price ?? null,
        minimalReputation: auction.minimal_reputation ?? 0,
        visible: auction.visible === false,
        note: auction.note ?? "",
      });
      setMyAuctions((prev) => prev.map((a) => (a.id === auction.id ? updated : a)));
    } catch (err) {
      onError(String(err));
    } finally {
      setSavingAuctionId(null);
    }
  };

  const handleSetAllAuctionsVisibility = async (visible: boolean) => {
    onError(null);
    setBulkVisBusy(visible ? "show" : "hide");
    try {
      setMyAuctions(await setAllAuctionsVisibility(visible));
    } catch (err) {
      onError(String(err));
    } finally {
      setBulkVisBusy(null);
    }
  };

  const handleCloseAuction = async (id: string) => {
    onError(null);
    try {
      await closeAuction(id);
      setMyAuctions((prev) => prev.filter((a) => a.id !== id));
      if (editingAuctionId === id) setEditingAuctionId(null);
    } catch (e) {
      onError(String(e));
    }
  };

  const handleCreateAuction = async (e: FormEvent) => {
    e.preventDefault();
    if (!selectedWeapon) {
      onError("Select a Riven weapon first.");
      return;
    }
    const validAttrs = rivenAttrs.filter((a) => a.url_name && a.value !== 0);
    if (validAttrs.length < 2) {
      onError("A Riven requires at least 2 valid positive attributes.");
      return;
    }

    onError(null);
    setPosting(true);
    try {
      const start = Math.max(1, Number(startingPrice) || 1);
      const buyout = directSale
        ? start
        : buyoutPrice.trim()
          ? Math.max(start, Number(buyoutPrice))
          : null;

      await createRivenAuction({
        weaponUrlName: selectedWeapon.slug,
        name: rivenName.trim() || `${selectedWeapon.name} Riven`,
        masteryLevel: Math.min(16, Math.max(8, Number(masteryLevel) || 8)),
        reRolls: Math.max(0, Number(reRolls) || 0),
        modRank: Math.min(8, Math.max(0, Number(modRank) || 0)),
        polarity,
        attributes: validAttrs,
        startingPrice: start,
        buyoutPrice: buyout,
        minimalReputation: 0,
        note: note.trim(),
      });

      setRivenName("");
      setNote("");
      if (onAuctionCreated) {
        onAuctionCreated();
      } else {
        setSubTab("mine");
        await loadMyAuctions();
      }
    } catch (err) {
      onError(String(err));
    } finally {
      setPosting(false);
    }
  };

  const handleSearchMarket = async (e: FormEvent) => {
    e.preventDefault();
    if (!searchWeapon) {
      onError("Pick a weapon to search Riven auctions.");
      return;
    }
    onError(null);
    setSearching(true);
    try {
      const pos = [searchPos1, searchPos2, searchPos3].filter((s) => Boolean(s) && s !== "__none__");
      const res = await searchRivenAuctions({
        weaponUrlName: searchWeapon.slug,
        positiveStats: pos,
        negativeStats: searchNeg || null,
        buyoutPolicy: searchPolicy,
        sortBy: "price_asc",
      });
      setSearchResults(res);
    } catch (err) {
      onError(String(err));
    } finally {
      setSearching(false);
    }
  };

  const copyAuctionWhisper = async (auction: MarketAuction) => {
    const text = buildRivenWhisper(auction, weaponMap);
    if (!text) return;
    await navigator.clipboard.writeText(text);
    setCopiedId(auction.id);
    setTimeout(() => setCopiedId((cur) => (cur === auction.id ? null : cur)), 1500);
  };

  const whisperAuctionOnWfm = async (auction: MarketAuction) => {
    const seller = auction.owner?.ingame_name;
    if (!seller) return;
    const text = buildRivenWhisper(auction, weaponMap) ?? "";
    const feedbackKey = `wfm-${auction.id}`;
    setCopiedId(feedbackKey);
    setTimeout(() => setCopiedId((cur) => (cur === feedbackKey ? null : cur)), 1500);
    if (onWhisperOnWfm) {
      onWhisperOnWfm(seller, text, feedbackKey, auction.owner?.id ?? null);
    }
  };

  const handleResetRivenSearchFilters = () => {
    setSearchWeaponQuery("");
    setSearchWeapon(null);
    setSearchPos1("");
    setSearchPos2("");
    setSearchPos3("");
    setSearchNeg("");
    setRollFilter("all");
    setMinAllPosGrade("");
    setMinAvgPosGrade("");
    setMinBestPosGrade("");
    setSearchPolicy("all");
    setStatusFilter("online");
    setSearchResults([]);
  };

  const handleChangeLichType = (nextType: "lich" | "sister") => {
    setLichType(nextType);
    setLichWeaponSlug("");
    setLichResults([]);
  };

  const handleResetLichFilters = () => {
    setLichWeaponSlug("");
    setLichElement("");
    setLichDamageMin("");
    setLichEphemera("any");
    setLichPolicy("direct");
    setLichStatusFilter("online");
    setLichResults([]);
  };

  const handleSearchLichMarket = async (e: FormEvent) => {
    e.preventDefault();
    onError(null);
    setSearchingLich(true);
    try {
      const dmg = lichDamageMin.trim() ? Number(lichDamageMin) : null;
      const res = await searchLichAuctions({
        auctionType: lichType,
        weaponUrlName: lichWeaponSlug || null,
        element: lichElement || null,
        damageMin: dmg != null && Number.isFinite(dmg) && dmg >= 25 ? Math.min(60, Math.round(dmg)) : null,
        havingEphemera: lichEphemera === "yes" ? true : lichEphemera === "no" ? false : null,
        buyoutPolicy: lichPolicy,
        sortBy: "price_asc",
      });
      setLichResults(res);
    } catch (err) {
      onError(String(err));
    } finally {
      setSearchingLich(false);
    }
  };

  const buildLichWhisperText = (auction: MarketAuction): string | null => {
    const seller = auction.owner?.ingame_name;
    if (!seller) return null;
    const price = auction.buyout_price ?? auction.starting_price;
    const activeList = lichType === "sister" ? sisterWeapons : lichWeapons;
    const wName =
      activeList.find((w) => w.urlName === auction.item.weapon_url_name)?.itemName ??
      (auction.item.weapon_url_name ?? "Adversary").replace(/_/g, " ");
    const bonus =
      auction.item.damage != null && auction.item.element
        ? ` (${auction.item.damage}% ${auction.item.element})`
        : "";
    const kindLabel = lichType === "sister" ? "Sister" : "Lich";
    return `/w ${seller} Hi! I want to buy your ${wName}${bonus} ${kindLabel} for ${price} platinum. (warframe.market)`;
  };

  const copyLichWhisper = async (auction: MarketAuction) => {
    const text = buildLichWhisperText(auction);
    if (!text) return;
    await navigator.clipboard.writeText(text);
    setCopiedId(auction.id);
    setTimeout(() => setCopiedId((cur) => (cur === auction.id ? null : cur)), 1500);
  };

  const whisperLichOnWfm = async (auction: MarketAuction) => {
    const seller = auction.owner?.ingame_name;
    if (!seller) return;
    const text = buildLichWhisperText(auction) ?? "";
    const feedbackKey = `wfm-${auction.id}`;
    setCopiedId(feedbackKey);
    setTimeout(() => setCopiedId((cur) => (cur === feedbackKey ? null : cur)), 1500);
    if (onWhisperOnWfm) {
      onWhisperOnWfm(seller, text, feedbackKey, auction.owner?.id ?? null);
    }
  };

  return {
    subTab,
    setSubTab,
    weapons,
    attributes,
    weaponMap,
    attrMap,
    loadingCatalog,
    myAuctions,
    loadingMine,
    editingAuctionId,
    setEditingAuctionId,
    editState,
    patchEditState: (patch: Partial<AuctionEditState>) =>
      setEditState((prev) => ({ ...prev, ...patch })),
    savingAuctionId,
    bulkVisBusy,
    weaponQuery,
    setWeaponQuery,
    selectedWeapon,
    setSelectedWeapon,
    rivenName,
    setRivenName,
    masteryLevel,
    setMasteryLevel,
    modRank,
    setModRank,
    reRolls,
    setReRolls,
    polarity,
    setPolarity,
    directSale,
    setDirectSale,
    startingPrice,
    setStartingPrice,
    buyoutPrice,
    setBuyoutPrice,
    note,
    setNote,
    rivenAttrs,
    setRivenAttrs,
    posting,
    searchWeaponQuery,
    setSearchWeaponQuery,
    searchWeapon,
    setSearchWeapon,
    searchPos1,
    setSearchPos1,
    searchPos2,
    setSearchPos2,
    searchPos3,
    setSearchPos3,
    searchNeg,
    setSearchNeg,
    rollFilter,
    setRollFilter,
    minAllPosGrade,
    setMinAllPosGrade,
    minAvgPosGrade,
    setMinAvgPosGrade,
    minBestPosGrade,
    setMinBestPosGrade,
    clearGrades: () => {
      setMinAllPosGrade("");
      setMinAvgPosGrade("");
      setMinBestPosGrade("");
    },
    searchPolicy,
    setSearchPolicy,
    statusFilter,
    setStatusFilter,
    searchResults,
    filteredSearchResults,
    searching,
    copiedId,
    loadMyAuctions,
    handleSyncCatalog,
    handleDecodeRivenName,
    startEditingAuction,
    handleSaveAuctionEdit,
    handleToggleAuctionVisibility,
    handleSetAllAuctionsVisibility,
    handleCloseAuction,
    handleCreateAuction,
    handleSearchMarket,
    handleResetRivenSearchFilters,
    copyAuctionWhisper,
    whisperAuctionOnWfm,
    lichType,
    activeLichWeapons: lichType === "sister" ? sisterWeapons : lichWeapons,
    loadingLichWeapons,
    lichWeaponSlug,
    setLichWeaponSlug,
    lichElement,
    setLichElement,
    lichDamageMin,
    setLichDamageMin,
    lichEphemera,
    setLichEphemera,
    lichPolicy,
    setLichPolicy,
    lichStatusFilter,
    setLichStatusFilter,
    lichResults,
    filteredLichResults,
    searchingLich,
    handleChangeLichType,
    handleResetLichFilters,
    handleSearchLichMarket,
    copyLichWhisper,
    whisperLichOnWfm,
  };
}
