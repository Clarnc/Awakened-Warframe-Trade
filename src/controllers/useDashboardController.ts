import { FormEvent, useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import {
  checkForUpdates,
  createOrder,
  deleteOrder,
  downloadAndInstallUpdate,
  getAppSettings,
  getAuthUser,
  getEnvironmentInfo,
  getGamePresence,
  getItemSalesSummary,
  getMyOrders,
  getPaddleOcrStatus,
  getTopOrders,
  hideMainToTray,
  isTauriRuntime,
  markOrderSold,
  openReleaseUrl,
  searchItems,
  setAfkCheckEnabled,
  setAllOrdersVisibility,
  setDndMode,
  setIngameNotifications,
  setManualWfmStatus,
  setPriceCheckHotkey,
  setSmaPriceOffset,
  signIn,
  signInViaWebview,
  signInWithToken,
  signOut,
  suggestItemPrice,
  syncItems,
  updateAllOrders,
  updateOrder,
  updateSingleOrder,
} from "../api/tauri";
import type {
  AppSettings,
  AuthUser,
  BulkUpdateOrdersResult,
  BulkUpdateProgress,
  CachedItem,
  EnvironmentInfo,
  GamePresenceState,
  IngameWhisperEvent,
  ItemOfferDraft,
  ItemSalesSummary,
  MarketOrder,
  OrderPricingMode,
  PaddleOcrStatus,
  ParsedRiven,
  TopOrders,
  UpdateCheckResult,
} from "../types/models";
import {
  applyAppTheme,
  DEFAULT_APP_SETTINGS,
  DashboardTab,
  keyboardEventToShortcut,
  playWhisperChime,
} from "../utils/dashboardHelpers";
import { useMessagesController } from "./useMessagesController";
import { useTradeHistoryController } from "./useTradeHistoryController";

/**
 * Pure TypeScript controller for the main Dashboard window (`main`).
 * Holds all state, Tauri event subscriptions, and command handlers with ZERO JSX/HTML.
 */
export function useDashboardController() {
  const [tab, setTab] = useState<DashboardTab>("search");
  const [ordersSubTab, setOrdersSubTab] = useState<"orders" | "auctions">("orders");
  const [envInfo, setEnvInfo] = useState<EnvironmentInfo | null>(null);
  const [appSettings, setAppSettings] = useState<AppSettings>(DEFAULT_APP_SETTINGS);
  const [paddleStatus, setPaddleStatus] = useState<PaddleOcrStatus | null>(null);
  const [downloadingPaddle, setDownloadingPaddle] = useState(false);
  const [recordingHotkey, setRecordingHotkey] = useState(false);
  const [gamePresence, setGamePresence] = useState<GamePresenceState | null>(null);
  const [whisperToasts, setWhisperToasts] = useState<IngameWhisperEvent[]>([]);
  const [authUser, setAuthUser] = useState<AuthUser | null>(null);

  // Login form state
  const [loginMode, setLoginMode] = useState<"credentials" | "token">("credentials");
  const [email, setEmail] = useState("");
  const [password, setPassword] = useState("");
  const [jwtToken, setJwtToken] = useState("");
  const [signingIn, setSigningIn] = useState(false);

  // Price check search state
  const [syncing, setSyncing] = useState(false);
  const [query, setQuery] = useState("");
  const [results, setResults] = useState<CachedItem[]>([]);
  const [selectedItem, setSelectedItem] = useState<CachedItem | null>(null);
  const [maxRankOnly, setMaxRankOnly] = useState(false);
  const [orderLimit, setOrderLimit] = useState<number>(5);
  const [topOrders, setTopOrders] = useState<TopOrders | null>(null);
  const [salesSummary, setSalesSummary] = useState<ItemSalesSummary | null>(null);
  const [loadingOrders, setLoadingOrders] = useState(false);
  const [copiedId, setCopiedId] = useState<string | null>(null);

  // My Orders & Create Order state
  const [myOrders, setMyOrders] = useState<MarketOrder[]>([]);
  const [loadingMyOrders, setLoadingMyOrders] = useState(false);
  const [offerQuery, setOfferQuery] = useState("");
  const [offerMatches, setOfferMatches] = useState<CachedItem[]>([]);
  const [offerItem, setOfferItem] = useState<CachedItem | null>(null);
  const [offerType, setOfferType] = useState<"sell" | "buy">("sell");
  const [offerPlatinum, setOfferPlatinum] = useState("10");
  const [offerQuantity, setOfferQuantity] = useState("1");
  const [offerRank, setOfferRank] = useState("");
  const [creatingOrder, setCreatingOrder] = useState(false);
  const [autoPricingMode, setAutoPricingMode] = useState<"undercut" | "sma" | null>(null);
  const [autoPriceNote, setAutoPriceNote] = useState<string | null>(null);
  const [editAutoPricing, setEditAutoPricing] = useState<"undercut" | "sma" | null>(null);
  const [editingOrderId, setEditingOrderId] = useState<string | null>(null);
  const [editPlatinum, setEditPlatinum] = useState("");
  const [editQuantity, setEditQuantity] = useState("");
  const [editRank, setEditRank] = useState("");
  const [editVisible, setEditVisible] = useState(true);
  const [savingOrderId, setSavingOrderId] = useState<string | null>(null);
  const [rowFeedback, setRowFeedback] = useState<Record<string, string>>({});
  const [bulkVisBusy, setBulkVisBusy] = useState<"hide" | "show" | null>(null);
  const [bulkUpdatingMode, setBulkUpdatingMode] = useState<OrderPricingMode | null>(null);
  const [bulkProgress, setBulkProgress] = useState<BulkUpdateProgress | null>(null);
  const [bulkSummary, setBulkSummary] = useState<BulkUpdateOrdersResult | null>(null);
  const [incomingRiven, setIncomingRiven] = useState<ParsedRiven | null>(null);

  const [error, setError] = useState<string | null>(null);
  const [updateInfo, setUpdateInfo] = useState<UpdateCheckResult | null>(null);
  const [updateDismissed, setUpdateDismissed] = useState(false);
  const [checkingUpdate, setCheckingUpdate] = useState(false);
  const [installingUpdate, setInstallingUpdate] = useState(false);
  const inTauri = isTauriRuntime();

  const flashCopied = (id: string) => {
    setCopiedId(id);
    setTimeout(() => setCopiedId((cur) => (cur === id ? null : cur)), 1500);
  };

  const messages = useMessagesController({
    inTauri,
    authUser,
    tab,
    onSelectTab: setTab,
    onFlashCopied: flashCopied,
    onError: setError,
  });
  const history = useTradeHistoryController({
    inTauri,
    tab,
    onError: setError,
  });

  const flashRowFeedback = (orderId: string, msg: string) => {
    setRowFeedback((prev) => ({ ...prev, [orderId]: msg }));
    setTimeout(() => {
      setRowFeedback((prev) => {
        if (prev[orderId] !== msg) return prev;
        const next = { ...prev };
        delete next[orderId];
        return next;
      });
    }, 3500);
  };

  useEffect(() => {
    applyAppTheme(appSettings.theme, {
      bg: appSettings.customThemeBg,
      accent: appSettings.customThemeAccent,
    });
  }, [appSettings.theme, appSettings.customThemeBg, appSettings.customThemeAccent]);

  useEffect(() => {
    setError(null);
  }, [tab]);

  useEffect(() => {
    if (!inTauri) return;
    getEnvironmentInfo().then(setEnvInfo).catch(() => {});
    getAppSettings().then(setAppSettings).catch(() => {});
    getPaddleOcrStatus().then(setPaddleStatus).catch(() => {});
    getGamePresence().then(setGamePresence).catch(() => {});
    getAuthUser().then(setAuthUser).catch(() => {});
    checkForUpdates()
      .then((res) => {
        if (res.configured) setUpdateInfo(res);
      })
      .catch(() => {});

    const unlistenRiven = listen<ParsedRiven>("dashboard:fill-riven", (event) => {
      setIncomingRiven(event.payload);
      setTab("auctions");
    });
    const unlistenOrder = listen<ItemOfferDraft>("dashboard:fill-order", (event) => {
      const draft = event.payload;
      setOfferItem(draft.item);
      setOfferQuery(draft.item.name);
      setOfferMatches([]);
      setOfferType("sell");
      setOfferQuantity("1");
      setOfferPlatinum(
        draft.suggestedPlatinum != null && draft.suggestedPlatinum > 0
          ? String(draft.suggestedPlatinum)
          : "10",
      );
      setOfferRank(
        draft.rank != null
          ? String(draft.rank)
          : draft.item.maxRank != null
            ? "0"
            : "",
      );
      setTab("orders");
    });
    const unlistenSettings = listen<AppSettings>("settings:updated", (event) => {
      setAppSettings(event.payload);
    });
    const unlistenPresence = listen<GamePresenceState>("eelog:state", (event) => {
      setGamePresence(event.payload);
    });
    const unlistenWhisper = listen<IngameWhisperEvent>("eelog:whisper", (event) => {
      const w = event.payload;
      playWhisperChime();
      setWhisperToasts((prev) => [w, ...prev].slice(0, 4));
      messages.refreshDmHistory();
      setTimeout(() => {
        setWhisperToasts((prev) => prev.filter((item) => item.id !== w.id));
      }, 12000);
    });
    const unlistenBulkProgress = listen<BulkUpdateProgress>(
      "orders:bulk-update-progress",
      (event) => setBulkProgress(event.payload),
    );
    const unlistenOrdersUpdated = listen("orders:updated", () => {
      getMyOrders().then(setMyOrders).catch(() => {});
    });
    const unlistenPaddleStatus = listen<PaddleOcrStatus>("paddle:status", (event) => {
      setPaddleStatus(event.payload);
      setDownloadingPaddle(event.payload.downloading);
    });

    return () => {
      unlistenRiven.then((fn) => fn());
      unlistenOrder.then((fn) => fn());
      unlistenSettings.then((fn) => fn());
      unlistenPresence.then((fn) => fn());
      unlistenWhisper.then((fn) => fn());
      unlistenBulkProgress.then((fn) => fn());
      unlistenOrdersUpdated.then((fn) => fn());
      unlistenPaddleStatus.then((fn) => fn());
    };
  }, [inTauri]);

  useEffect(() => {
    if (!recordingHotkey) return;
    const onKeyDown = async (e: globalThis.KeyboardEvent) => {
      e.preventDefault();
      e.stopPropagation();
      if (e.key === "Escape") {
        setRecordingHotkey(false);
        return;
      }
      const combo = keyboardEventToShortcut(e);
      if (!combo) return;
      setRecordingHotkey(false);
      setError(null);
      try {
        setAppSettings(await setPriceCheckHotkey(combo));
      } catch (err) {
        setError(String(err));
      }
    };
    window.addEventListener("keydown", onKeyDown, true);
    return () => window.removeEventListener("keydown", onKeyDown, true);
  }, [recordingHotkey]);

  const loadMyOrders = async () => {
    setError(null);
    setLoadingMyOrders(true);
    try {
      setMyOrders(await getMyOrders());
    } catch (e) {
      setError(String(e));
    } finally {
      setLoadingMyOrders(false);
    }
  };

  useEffect(() => {
    if (!inTauri || !authUser || tab !== "orders") return;
    loadMyOrders();
  }, [inTauri, authUser, tab]);

  useEffect(() => {
    if (!inTauri) return;
    const trimmed = query.trim();
    if (!trimmed) {
      setResults([]);
      return;
    }
    const timer = setTimeout(() => {
      searchItems(trimmed, 25)
        .then(setResults)
        .catch((e) => setError(String(e)));
    }, 100);
    return () => clearTimeout(timer);
  }, [query, inTauri]);

  useEffect(() => {
    if (!inTauri) return;
    const trimmed = offerQuery.trim();
    if (!trimmed || (offerItem && trimmed === offerItem.name)) {
      setOfferMatches([]);
      return;
    }
    const timer = setTimeout(() => {
      searchItems(trimmed, 8)
        .then(setOfferMatches)
        .catch((e) => setError(String(e)));
    }, 100);
    return () => clearTimeout(timer);
  }, [offerQuery, offerItem, inTauri]);

  const handleSignIn = async (e: FormEvent) => {
    e.preventDefault();
    if (!email.trim() || !password) return;
    setError(null);
    setSigningIn(true);
    try {
      setAuthUser(await signIn(email.trim(), password));
      setPassword("");
    } catch (err) {
      setError(String(err));
    } finally {
      setSigningIn(false);
    }
  };

  const handleTokenSignIn = async (e: FormEvent) => {
    e.preventDefault();
    if (!jwtToken.trim()) return;
    setError(null);
    setSigningIn(true);
    try {
      setAuthUser(await signInWithToken(jwtToken.trim()));
      setJwtToken("");
    } catch (err) {
      setError(String(err));
    } finally {
      setSigningIn(false);
    }
  };

  const handleWebviewSignIn = async () => {
    setError(null);
    setSigningIn(true);
    try {
      setAuthUser(await signInViaWebview());
    } catch (err) {
      const msg = String(err);
      if (!msg.includes("CANCELLED")) {
        setError(msg);
      }
    } finally {
      setSigningIn(false);
    }
  };

  const handleSignOut = async () => {
    setError(null);
    try {
      await signOut();
      setAuthUser(null);
      setMyOrders([]);
    } catch (err) {
      setError(String(err));
    }
  };

  const handleCreateOrder = async (e: FormEvent) => {
    e.preventDefault();
    if (!offerItem) {
      setError("Select an item from the catalog first.");
      return;
    }
    setError(null);
    setCreatingOrder(true);
    try {
      const resolvedRank =
        offerRank.trim() !== ""
          ? Math.max(0, Number(offerRank) || 0)
          : offerItem.maxRank != null
            ? 0
            : undefined;
      await createOrder({
        itemId: offerItem.id,
        type: offerType,
        platinum: Math.max(1, Number(offerPlatinum) || 1),
        quantity: Math.max(1, Number(offerQuantity) || 1),
        rank: resolvedRank,
        visible: true,
      });
      setOfferItem(null);
      setOfferQuery("");
      setOfferRank("");
      setAutoPriceNote(null);
      await loadMyOrders();
    } catch (err) {
      setError(String(err));
    } finally {
      setCreatingOrder(false);
    }
  };

  const startEditingOrder = (order: MarketOrder) => {
    setError(null);
    setEditingOrderId(order.id);
    setEditPlatinum(String(order.platinum));
    setEditQuantity(String(order.quantity));
    setEditRank(order.rank != null ? String(order.rank) : "");
    setEditVisible(order.visible !== false);
  };

  const handleSaveOrderEdit = async (e: FormEvent, order: MarketOrder) => {
    e.preventDefault();
    setError(null);
    setSavingOrderId(order.id);
    try {
      const hasRank = order.rank != null || order.item?.maxRank != null;
      const parsedRank = hasRank
        ? editRank.trim() !== ""
          ? Math.max(0, Number(editRank) || 0)
          : 0
        : undefined;
      const updated = await updateOrder(order.id, {
        platinum: Math.max(1, Number(editPlatinum) || 1),
        quantity: Math.max(1, Number(editQuantity) || 1),
        rank: parsedRank,
        visible: editVisible,
      });
      setMyOrders((prev) =>
        prev.map((o) => (o.id === order.id ? { ...updated, item: updated.item ?? o.item } : o)),
      );
      setEditingOrderId(null);
    } catch (err) {
      setError(String(err));
    } finally {
      setSavingOrderId(null);
    }
  };

  const handleToggleOrderVisibility = async (order: MarketOrder) => {
    setError(null);
    setSavingOrderId(order.id);
    try {
      const updated = await updateOrder(order.id, { visible: order.visible === false });
      setMyOrders((prev) =>
        prev.map((o) => (o.id === order.id ? { ...updated, item: updated.item ?? o.item } : o)),
      );
    } catch (err) {
      setError(String(err));
    } finally {
      setSavingOrderId(null);
    }
  };

  const handleChangeSmaOffset = async (nextOffset: number) => {
    const clamped = Math.max(-500, Math.min(500, Math.trunc(nextOffset || 0)));
    setAppSettings((prev) => ({ ...prev, smaPriceOffset: clamped }));
    if (!inTauri) return;
    try {
      setAppSettings(await setSmaPriceOffset(clamped));
    } catch (err) {
      setError(String(err));
    }
  };

  const handleAutoPriceNewOrder = async (mode: "undercut" | "sma") => {
    if (!offerItem) {
      setError("Select an item from the catalog first.");
      return;
    }
    setError(null);
    setAutoPriceNote(null);
    setAutoPricingMode(mode);
    try {
      const parsedRank =
        offerRank.trim() !== ""
          ? Math.max(0, Number(offerRank) || 0)
          : offerItem.maxRank != null
            ? 0
            : null;
      const res = await suggestItemPrice(
        offerItem.slug,
        offerType,
        mode,
        parsedRank,
        appSettings.smaPriceOffset,
      );
      setOfferPlatinum(String(res.platinum));
      setAutoPriceNote(res.sourceLabel);
    } catch (err) {
      setError(String(err));
    } finally {
      setAutoPricingMode(null);
    }
  };

  const handleAutoPriceEditOrder = async (order: MarketOrder, mode: "undercut" | "sma") => {
    const slug = order.item?.slug;
    if (!slug) {
      setError("Item metadata not synced yet — sync catalog first.");
      return;
    }
    setError(null);
    setEditAutoPricing(mode);
    try {
      const parsedRank =
        editRank.trim() !== "" ? Math.max(0, Number(editRank) || 0) : (order.rank ?? null);
      const side: "sell" | "buy" = order.orderType === "buy" ? "buy" : "sell";
      const res = await suggestItemPrice(slug, side, mode, parsedRank, appSettings.smaPriceOffset);
      setEditPlatinum(String(res.platinum));
      flashRowFeedback(order.id, res.sourceLabel);
    } catch (err) {
      setError(String(err));
    } finally {
      setEditAutoPricing(null);
    }
  };

  const handleUpdateAllOrders = async (mode: OrderPricingMode) => {
    setError(null);
    setBulkSummary(null);
    setBulkProgress(null);
    setEditingOrderId(null);
    setBulkUpdatingMode(mode);
    try {
      const res = await updateAllOrders(mode === "undercut", mode, appSettings.smaPriceOffset);
      setMyOrders(res.orders);
      setBulkSummary(res);
    } catch (err) {
      setError(String(err));
    } finally {
      setBulkUpdatingMode(null);
      setBulkProgress(null);
    }
  };

  const handleUpdateSingleOrder = async (order: MarketOrder, mode: OrderPricingMode) => {
    setError(null);
    setSavingOrderId(order.id);
    try {
      const res = await updateSingleOrder(
        order.id,
        mode === "undercut",
        mode,
        appSettings.smaPriceOffset,
      );
      setMyOrders((prev) =>
        prev.map((o) =>
          o.id === order.id ? { ...res.order, item: res.order.item ?? o.item } : o,
        ),
      );
      if (res.matched && res.newPlatinum !== res.oldPlatinum) {
        flashRowFeedback(
          order.id,
          mode === "sma"
            ? `SMA ${res.oldPlatinum}p → ${res.newPlatinum}p`
            : `${res.oldPlatinum}p → ${res.newPlatinum}p`,
        );
      } else {
        flashRowFeedback(order.id, mode === "sma" ? `SMA ${res.newPlatinum}p` : "Updated");
      }
    } catch (err) {
      setError(String(err));
    } finally {
      setSavingOrderId(null);
    }
  };

  const handleMarkOrderSold = async (order: MarketOrder) => {
    setError(null);
    setSavingOrderId(order.id);
    try {
      const res = await markOrderSold(order.id, 1);
      if (res.deleted || !res.remainingOrder) {
        setMyOrders((prev) => prev.filter((o) => o.id !== order.id));
        if (editingOrderId === order.id) setEditingOrderId(null);
      } else {
        const rem = res.remainingOrder;
        setMyOrders((prev) =>
          prev.map((o) => (o.id === order.id ? { ...rem, item: rem.item ?? o.item } : o)),
        );
        flashRowFeedback(order.id, order.orderType === "sell" ? "Sold -1" : "Bought -1");
      }
    } catch (err) {
      setError(String(err));
    } finally {
      setSavingOrderId(null);
    }
  };

  const handleSetAllOrdersVisibility = async (visible: boolean) => {
    setError(null);
    setBulkVisBusy(visible ? "show" : "hide");
    try {
      setMyOrders(await setAllOrdersVisibility(visible));
    } catch (err) {
      setError(String(err));
    } finally {
      setBulkVisBusy(null);
    }
  };

  const handleDeleteOrder = async (orderId: string) => {
    setError(null);
    try {
      await deleteOrder(orderId);
      setMyOrders((prev) => prev.filter((o) => o.id !== orderId));
      if (editingOrderId === orderId) setEditingOrderId(null);
    } catch (err) {
      setError(String(err));
    }
  };

  const handleSync = async () => {
    setError(null);
    setSyncing(true);
    try {
      await syncItems();
    } catch (e) {
      setError(String(e));
    } finally {
      setSyncing(false);
    }
  };

  const handleSelectItem = async (item: CachedItem) => {
    setSelectedItem(item);
    setMaxRankOnly(false);
    setOrderLimit(5);
    setTopOrders(null);
    setSalesSummary(null);
    setError(null);
    setLoadingOrders(true);
    try {
      const [ordersData, statsData] = await Promise.all([
        getTopOrders(item.slug, null, 5),
        getItemSalesSummary(item.slug, null).catch(() => null),
      ]);
      setTopOrders(ordersData);
      setSalesSummary(statsData);
    } catch (e) {
      setError(String(e));
    } finally {
      setLoadingOrders(false);
    }
  };

  const handleToggleMaxRank = async () => {
    if (!selectedItem || selectedItem.maxRank == null) return;
    const next = !maxRankOnly;
    const targetRank = next ? selectedItem.maxRank : null;
    setMaxRankOnly(next);
    setError(null);
    setLoadingOrders(true);
    try {
      const [ordersData, statsData] = await Promise.all([
        getTopOrders(selectedItem.slug, targetRank, orderLimit),
        getItemSalesSummary(selectedItem.slug, targetRank).catch(() => null),
      ]);
      setTopOrders(ordersData);
      setSalesSummary(statsData);
    } catch (e) {
      setError(String(e));
    } finally {
      setLoadingOrders(false);
    }
  };

  const handleChangeOrderLimit = async (nextLimit: number) => {
    if (!selectedItem) return;
    const targetRank = maxRankOnly && selectedItem.maxRank != null ? selectedItem.maxRank : null;
    setOrderLimit(nextLimit);
    setError(null);
    setLoadingOrders(true);
    try {
      setTopOrders(await getTopOrders(selectedItem.slug, targetRank, nextLimit));
    } catch (e) {
      setError(String(e));
    } finally {
      setLoadingOrders(false);
    }
  };

  const handleCreateOfferForSelected = () => {
    if (!selectedItem) return;
    const lowestSell = topOrders?.sell[0]?.platinum ?? null;
    const avgPlat =
      salesSummary?.avgPrice24h != null ? Math.max(1, Math.round(salesSummary.avgPrice24h)) : null;
    setOfferItem(selectedItem);
    setOfferQuery(selectedItem.name);
    setOfferMatches([]);
    setOfferType("sell");
    setOfferQuantity("1");
    setOfferPlatinum(String(lowestSell ?? avgPlat ?? 10));
    setOfferRank(
      selectedItem.maxRank != null
        ? maxRankOnly
          ? String(selectedItem.maxRank)
          : "0"
        : "",
    );
    setTab("orders");
  };

  const copyWhisper = async (
    orderId: string,
    ingameName: string,
    itemName: string,
    platinum: number,
    isSellOrder: boolean,
  ) => {
    const action = isSellOrder ? "buy" : "sell";
    const text = `/w ${ingameName} Hi! I want to ${action}: "${itemName}" for ${platinum} platinum. (warframe.market)`;
    await navigator.clipboard.writeText(text);
    flashCopied(orderId);
  };

  return {
    inTauri,
    tab,
    setTab,
    ordersSubTab,
    setOrdersSubTab,
    envInfo,
    appSettings,
    setAppSettings,
    paddleStatus,
    setPaddleStatus,
    downloadingPaddle,
    setDownloadingPaddle,
    recordingHotkey,
    setRecordingHotkey,
    gamePresence,
    whisperToasts,
    dismissToast: (id: string) =>
      setWhisperToasts((prev) => prev.filter((item) => item.id !== id)),
    copyToastReply: async (w: IngameWhisperEvent) => {
      await navigator.clipboard.writeText(`/w ${w.sender} `);
      flashCopied(w.id);
    },
    authUser,
    loginMode,
    setLoginMode,
    email,
    setEmail,
    password,
    setPassword,
    jwtToken,
    setJwtToken,
    signingIn,
    syncing,
    query,
    setQuery,
    results,
    selectedItem,
    maxRankOnly,
    orderLimit,
    topOrders,
    salesSummary,
    loadingOrders,
    copiedId,
    flashCopied,
    myOrders,
    loadingMyOrders,
    offerQuery,
    setOfferQuery,
    offerMatches,
    setOfferMatches,
    offerItem,
    setOfferItem,
    offerType,
    setOfferType,
    offerPlatinum,
    setOfferPlatinum,
    offerQuantity,
    setOfferQuantity,
    offerRank,
    setOfferRank,
    creatingOrder,
    autoPricingMode,
    autoPriceNote,
    editAutoPricing,
    editingOrderId,
    editPlatinum,
    setEditPlatinum,
    editQuantity,
    setEditQuantity,
    editRank,
    setEditRank,
    editVisible,
    setEditVisible,
    savingOrderId,
    rowFeedback,
    bulkVisBusy,
    bulkUpdatingMode,
    bulkProgress,
    bulkSummary,
    setBulkSummary,
    incomingRiven,
    clearIncomingRiven: () => setIncomingRiven(null),
    ...history,
    ...messages,
    error,
    setError,
    toggleNotifications: async () => {
      try {
        setAppSettings(await setIngameNotifications(!appSettings.ingameNotifications));
      } catch (err) {
        setError(String(err));
      }
    },
    toggleAfk: async () => {
      try {
        setAppSettings(await setAfkCheckEnabled(!appSettings.afkCheckEnabled));
      } catch (err) {
        setError(String(err));
      }
    },
    toggleDnd: async () => {
      try {
        setAppSettings(await setDndMode(!appSettings.dndMode));
      } catch (err) {
        setError(String(err));
      }
    },
    changeManualWfmStatus: async (status: "ingame" | "online" | "invisible") => {
      try {
        setAppSettings(await setManualWfmStatus(status));
      } catch (err) {
        setError(String(err));
      }
    },
    hideToTray: () => hideMainToTray().catch((err) => setError(String(err))),
    loadMyOrders,
    handleSignIn,
    handleWebviewSignIn,
    handleTokenSignIn,
    handleSignOut,
    handleCreateOrder,
    startEditingOrder,
    cancelEditingOrder: () => setEditingOrderId(null),
    handleSaveOrderEdit,
    handleToggleOrderVisibility,
    handleChangeSmaOffset,
    handleAutoPriceNewOrder,
    handleAutoPriceEditOrder,
    handleUpdateAllOrders,
    handleUpdateSingleOrder,
    handleMarkOrderSold,
    handleSetAllOrdersVisibility,
    handleDeleteOrder,
    handleSync,
    handleSelectItem,
    handleToggleMaxRank,
    handleChangeOrderLimit,
    handleCreateOfferForSelected,
    inspectOrderItem: (item: CachedItem) => {
      setTab("search");
      setQuery(item.name);
      handleSelectItem(item);
    },
    copyWhisper,
    updateInfo,
    updateDismissed,
    dismissUpdate: () => setUpdateDismissed(true),
    checkingUpdate,
    installingUpdate,
    handleCheckForUpdates: async () => {
      if (!inTauri) return;
      setError(null);
      setCheckingUpdate(true);
      try {
        const res = await checkForUpdates();
        setUpdateInfo(res);
        setUpdateDismissed(false);
      } catch (err) {
        setError(String(err));
      } finally {
        setCheckingUpdate(false);
      }
    },
    handleInstallUpdate: async () => {
      if (!updateInfo?.assetUrl || !updateInfo.assetName) return;
      setError(null);
      setInstallingUpdate(true);
      try {
        await downloadAndInstallUpdate(updateInfo.assetUrl, updateInfo.assetName);
      } catch (err) {
        setError(String(err));
        setInstallingUpdate(false);
      }
    },
    handleOpenReleasePage: () => {
      if (updateInfo?.releaseUrl) {
        openReleaseUrl(updateInfo.releaseUrl).catch((err) => setError(String(err)));
      }
    },
  };
}
