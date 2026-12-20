import { FormEvent, useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import {
  deleteNonFavoriteWfmChats,
  deleteWfmChat,
  getDmFavorites,
  getDmHistory,
  getWfmChatMessages,
  getWfmChats,
  sendWfmChatMessage,
  startWfmChat,
  toggleDmFavorite,
} from "../api/tauri";
import type {
  AuthUser,
  DmHistoryEntry,
  WfmChat,
  WfmChatMessage,
  WfmDmUpdatePayload,
} from "../types/models";
import { DashboardTab, playWhisperChime } from "../utils/dashboardHelpers";
import { sortChatMessagesAscending } from "../utils/messagesHelpers";

interface UseMessagesControllerArgs {
  inTauri: boolean;
  authUser: AuthUser | null;
  tab: DashboardTab;
  onSelectTab: (t: DashboardTab) => void;
  onFlashCopied: (id: string) => void;
  onError: (msg: string | null) => void;
}

export function useMessagesController({
  inTauri,
  authUser,
  tab,
  onSelectTab,
  onFlashCopied,
  onError,
}: UseMessagesControllerArgs) {
  const [messagesSubTab, setMessagesSubTab] = useState<"inbox" | "history">("inbox");
  const [wfmChats, setWfmChats] = useState<WfmChat[]>([]);
  const [wfmUnreadCount, setWfmUnreadCount] = useState(0);
  const [selectedChatId, setSelectedChatId] = useState<string | null>(null);
  const selectedChatIdRef = useRef<string | null>(null);
  selectedChatIdRef.current = selectedChatId;
  const [chatMessages, setChatMessages] = useState<WfmChatMessage[]>([]);
  const [loadingChats, setLoadingChats] = useState(false);
  const [loadingMessages, setLoadingMessages] = useState(false);
  const [chatInput, setChatInput] = useState("");
  const [sendingMessage, setSendingMessage] = useState(false);
  const [dmFavorites, setDmFavorites] = useState<string[]>([]);
  const [dmHistory, setDmHistory] = useState<DmHistoryEntry[]>([]);
  const [deletingAllChats, setDeletingAllChats] = useState(false);
  const [confirmDeleteAllChats, setConfirmDeleteAllChats] = useState(false);
  const [pendingWfmDm, setPendingWfmDm] = useState<{
    username: string;
    userId?: string | null;
    message?: string | null;
  } | null>(null);

  const loadWfmChats = async () => {
    if (!inTauri || !authUser) return;
    onError(null);
    setLoadingChats(true);
    const activeChatId = selectedChatIdRef.current;
    try {
      const [chats, activeMsgs] = await Promise.all([
        getWfmChats(),
        activeChatId ? getWfmChatMessages(activeChatId).catch(() => null) : Promise.resolve(null),
      ]);
      setWfmChats(chats);
      setWfmUnreadCount(chats.reduce((acc, ch) => acc + (ch.unreadCount || 0), 0));
      if (activeChatId && activeMsgs !== null && selectedChatIdRef.current === activeChatId) {
        setChatMessages(sortChatMessagesAscending(activeMsgs));
      }
      getDmHistory(150).then(setDmHistory).catch(() => {});
    } catch (e) {
      onError(String(e));
    } finally {
      setLoadingChats(false);
    }
  };

  const handleSelectChat = async (chat: WfmChat) => {
    setSelectedChatId(chat.id);
    onError(null);
    setLoadingMessages(true);
    try {
      const msgs = await getWfmChatMessages(chat.id);
      if (selectedChatIdRef.current === chat.id) {
        setChatMessages(sortChatMessagesAscending(msgs));
      }
      setWfmChats((prev) => {
        const next = prev.map((c) => (c.id === chat.id ? { ...c, unreadCount: 0 } : c));
        setWfmUnreadCount(next.reduce((acc, ch) => acc + (ch.unreadCount || 0), 0));
        return next;
      });
    } catch (e) {
      onError(String(e));
    } finally {
      setLoadingMessages(false);
    }
  };

  const handleSendChatMessage = async (e: FormEvent) => {
    e.preventDefault();
    const targetChatId = selectedChatId;
    if (!targetChatId || !chatInput.trim() || !authUser) return;
    const text = chatInput.trim();
    onError(null);
    setSendingMessage(true);
    try {
      await sendWfmChatMessage(targetChatId, text);
      setChatInput("");
      const nowIso = new Date().toISOString();
      setChatMessages((prev) =>
        sortChatMessagesAscending([
          ...prev,
          {
            id: `local-${Date.now()}`,
            chatId: targetChatId,
            messageFrom: authUser.id,
            message: text,
            sendDate: nowIso,
          },
        ]),
      );
      setWfmChats((prev) =>
        prev.map((c) => (c.id === targetChatId ? { ...c, lastUpdate: nowIso } : c)),
      );
      setTimeout(() => {
        if (selectedChatIdRef.current === targetChatId) {
          getWfmChatMessages(targetChatId)
            .then((msgs) => {
              if (selectedChatIdRef.current === targetChatId) {
                setChatMessages(sortChatMessagesAscending(msgs));
              }
            })
            .catch(() => {});
        }
      }, 600);
    } catch (err) {
      onError(String(err));
    } finally {
      setSendingMessage(false);
    }
  };

  const handleDeleteChat = async (chatId: string) => {
    onError(null);
    setWfmChats((prev) => {
      const next = prev.filter((c) => c.id !== chatId);
      setWfmUnreadCount(next.reduce((acc, ch) => acc + (ch.unreadCount || 0), 0));
      return next;
    });
    if (selectedChatId === chatId) {
      setSelectedChatId(null);
      setChatMessages([]);
    }
    try {
      await deleteWfmChat(chatId);
    } catch (err) {
      onError(String(err));
      loadWfmChats();
    }
  };

  const handleToggleDmFavorite = async (nickname: string) => {
    const lower = nickname.trim().toLowerCase();
    if (!lower) return;
    onError(null);
    setDmFavorites((prev) =>
      prev.includes(lower) ? prev.filter((x) => x !== lower) : [lower, ...prev],
    );
    setDmHistory((prev) =>
      prev.map((h) =>
        h.nickname.toLowerCase() === lower ? { ...h, isFavorite: !h.isFavorite } : h,
      ),
    );
    try {
      await toggleDmFavorite(nickname);
    } catch (err) {
      onError(String(err));
      getDmFavorites().then(setDmFavorites).catch(() => {});
      getDmHistory(150).then(setDmHistory).catch(() => {});
    }
  };

  const handleDeleteAllNonFavoriteChats = async () => {
    if (!confirmDeleteAllChats) {
      setConfirmDeleteAllChats(true);
      setTimeout(() => setConfirmDeleteAllChats(false), 4000);
      return;
    }
    setConfirmDeleteAllChats(false);
    onError(null);
    setDeletingAllChats(true);
    const favSet = new Set(dmFavorites);
    const isChatFav = (chat: WfmChat) => {
      const other =
        chat.chatWith.find(
          (u) =>
            u.id !== authUser?.id &&
            u.ingameName.toLowerCase() !== (authUser?.ingameName ?? "").toLowerCase(),
        ) ?? chat.chatWith[0];
      const name = (other?.ingameName || chat.chatName || "").toLowerCase();
      return favSet.has(name);
    };
    setWfmChats((prev) => {
      const kept = prev.filter(isChatFav);
      setWfmUnreadCount(kept.reduce((acc, ch) => acc + (ch.unreadCount || 0), 0));
      if (selectedChatId && !kept.some((c) => c.id === selectedChatId)) {
        setSelectedChatId(null);
        setChatMessages([]);
      }
      return kept;
    });
    try {
      await deleteNonFavoriteWfmChats();
    } catch (err) {
      onError(String(err));
      loadWfmChats();
    } finally {
      setDeletingAllChats(false);
    }
  };

  const copyDmWhisper = async (nickname: string) => {
    await navigator.clipboard.writeText(`/w ${nickname} `);
    onFlashCopied(`dm-w-${nickname.toLowerCase()}`);
  };

  const openWfmWhisper = async (
    username: string,
    rawMessage?: string,
    feedbackKey?: string,
    userId?: string | null,
  ) => {
    const trimmedUser = username.trim();
    if (!trimmedUser) return;
    const cleanMsg = (rawMessage ?? "").replace(/^\/w\s+\S+\s*/i, "").trim();
    if (feedbackKey) onFlashCopied(feedbackKey);

    setMessagesSubTab("inbox");
    onSelectTab("messages");
    if (!authUser) return;

    if (cleanMsg) setChatInput(cleanMsg);

    const lower = trimmedUser.toLowerCase();
    const existing = wfmChats.find((chat) =>
      chat.chatWith.some(
        (u) => (userId && u.id === userId) || u.ingameName.toLowerCase() === lower,
      ),
    );
    if (existing) {
      handleSelectChat(existing);
      return;
    }

    if (!inTauri) return;
    onError(null);
    setLoadingChats(true);
    try {
      const chat = await startWfmChat(trimmedUser, userId ?? null);
      setWfmChats((prev) => [chat, ...prev.filter((c) => c.id !== chat.id)]);
      if (cleanMsg) setChatInput(cleanMsg);
      handleSelectChat(chat);
    } catch (err) {
      onError(String(err));
    } finally {
      setLoadingChats(false);
    }
  };

  useEffect(() => {
    if (!inTauri) return;
    const unlistenWfmDm = listen<WfmDmUpdatePayload>("wfm:dm-updated", (event) => {
      const p = event.payload;
      setWfmChats(p.chats);
      setWfmUnreadCount(p.totalUnread);
      if (p.incomingSender) playWhisperChime();
      const activeId = selectedChatIdRef.current;
      if (activeId && p.chats.some((c) => c.id === activeId)) {
        getWfmChatMessages(activeId)
          .then((msgs) => {
            if (selectedChatIdRef.current === activeId) {
              setChatMessages(sortChatMessagesAscending(msgs));
            }
          })
          .catch(() => {});
      }
    });
    const unlistenOpenWfmDm = listen<{
      username: string;
      userId?: string | null;
      message?: string | null;
    }>("dashboard:open-wfm-dm", (event) => {
      setPendingWfmDm(event.payload);
    });
    return () => {
      unlistenWfmDm.then((fn) => fn());
      unlistenOpenWfmDm.then((fn) => fn());
    };
  }, [inTauri]);

  useEffect(() => {
    if (!inTauri || !authUser) {
      setWfmChats([]);
      setWfmUnreadCount(0);
      setSelectedChatId(null);
      setChatMessages([]);
      return;
    }
    loadWfmChats();
  }, [inTauri, authUser]);

  useEffect(() => {
    if (!inTauri || !authUser || tab !== "messages") return;
    getDmFavorites().then(setDmFavorites).catch(() => {});
    getDmHistory(150).then(setDmHistory).catch(() => {});
    loadWfmChats();
  }, [inTauri, authUser, tab]);

  useEffect(() => {
    if (!pendingWfmDm) return;
    const req = pendingWfmDm;
    setPendingWfmDm(null);
    openWfmWhisper(req.username, req.message ?? undefined, undefined, req.userId ?? null);
  }, [pendingWfmDm]);

  return {
    messagesSubTab,
    setMessagesSubTab,
    wfmChats,
    wfmUnreadCount,
    selectedChatId,
    chatMessages,
    loadingChats,
    loadingMessages,
    chatInput,
    setChatInput,
    sendingMessage,
    dmFavorites,
    dmHistory,
    refreshDmHistory: () => getDmHistory(150).then(setDmHistory).catch(() => {}),
    deletingAllChats,
    confirmDeleteAllChats,
    loadWfmChats,
    handleSelectChat,
    handleSendChatMessage,
    handleDeleteChat,
    handleToggleDmFavorite,
    handleDeleteAllNonFavoriteChats,
    copyDmWhisper,
    openWfmWhisper,
  };
}
