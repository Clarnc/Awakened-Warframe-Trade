import { useEffect, useMemo, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { clearTradeHistory, deleteTradeHistoryEntry, getTradeHistory } from "../api/tauri";
import type { TradeHistoryEntry } from "../types/models";
import type { DashboardTab } from "../utils/dashboardHelpers";

interface UseTradeHistoryControllerArgs {
  inTauri: boolean;
  tab: DashboardTab;
  onError: (msg: string | null) => void;
}

export function useTradeHistoryController({
  inTauri,
  tab,
  onError,
}: UseTradeHistoryControllerArgs) {
  const [tradeHistory, setTradeHistory] = useState<TradeHistoryEntry[]>([]);
  const [loadingHistory, setLoadingHistory] = useState(false);
  const [historyFilter, setHistoryFilter] = useState<"all" | "sell" | "buy" | "swap">("all");
  const [historySearch, setHistorySearch] = useState("");
  const [confirmClearHistory, setConfirmClearHistory] = useState(false);

  const loadTradeHistory = async () => {
    onError(null);
    setLoadingHistory(true);
    try {
      setTradeHistory(await getTradeHistory(200));
    } catch (e) {
      onError(String(e));
    } finally {
      setLoadingHistory(false);
    }
  };

  useEffect(() => {
    if (!inTauri) return;
    getTradeHistory(200).then(setTradeHistory).catch(() => {});
    const unlistenTrade = listen<TradeHistoryEntry>("eelog:trade", (event) => {
      const incoming = event.payload;
      setTradeHistory((prev) => {
        const exists = prev.some((t) => t.id === incoming.id);
        if (exists) return prev.map((t) => (t.id === incoming.id ? incoming : t));
        return [incoming, ...prev].slice(0, 200);
      });
    });
    return () => {
      unlistenTrade.then((fn) => fn());
    };
  }, [inTauri]);

  useEffect(() => {
    if (!inTauri || tab !== "history") return;
    loadTradeHistory();
  }, [inTauri, tab]);

  const historyStats = useMemo(() => {
    let earned = 0;
    let spent = 0;
    let salesCount = 0;
    let buysCount = 0;
    for (const t of tradeHistory) {
      if (t.tradeType === "sell") {
        earned += t.platinum;
        salesCount += 1;
      } else if (t.tradeType === "buy") {
        spent += t.platinum;
        buysCount += 1;
      }
    }
    return { total: tradeHistory.length, salesCount, buysCount, earned, spent, net: earned - spent };
  }, [tradeHistory]);

  const filteredTradeHistory = useMemo(() => {
    const q = historySearch.trim().toLowerCase();
    return tradeHistory.filter((t) => {
      if (historyFilter !== "all" && t.tradeType !== historyFilter) return false;
      if (!q) return true;
      return (
        t.itemName.toLowerCase().includes(q) ||
        Boolean(t.counterpart && t.counterpart.toLowerCase().includes(q)) ||
        t.offeredItems.some((it) => it.name.toLowerCase().includes(q)) ||
        t.receivedItems.some((it) => it.name.toLowerCase().includes(q))
      );
    });
  }, [tradeHistory, historyFilter, historySearch]);

  const handleDeleteHistoryEntry = async (id: number) => {
    onError(null);
    try {
      await deleteTradeHistoryEntry(id);
      setTradeHistory((prev) => prev.filter((t) => t.id !== id));
    } catch (e) {
      onError(String(e));
    }
  };

  const handleClearAllHistory = async () => {
    if (!confirmClearHistory) {
      setConfirmClearHistory(true);
      setTimeout(() => setConfirmClearHistory(false), 4000);
      return;
    }
    onError(null);
    setConfirmClearHistory(false);
    try {
      await clearTradeHistory();
      setTradeHistory([]);
    } catch (e) {
      onError(String(e));
    }
  };

  return {
    tradeHistory,
    loadingHistory,
    historyFilter,
    setHistoryFilter,
    historySearch,
    setHistorySearch,
    confirmClearHistory,
    historyStats,
    filteredTradeHistory,
    loadTradeHistory,
    handleDeleteHistoryEntry,
    handleClearAllHistory,
  };
}
