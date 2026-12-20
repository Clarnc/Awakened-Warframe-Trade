import { FormEvent, useEffect, useMemo, useRef } from "react";
import { History, MessageSquare, RefreshCw, Send, Star, Trash2 } from "lucide-react";
import { AuthUser, DmHistoryEntry, WfmChat, WfmChatMessage } from "../../types/models";
import { formatExactDate, formatRelativeTime, stripHtmlToText } from "../../utils/dashboardHelpers";
import {
  countNonFavoriteChats,
  resolveChatPartner,
  sortChatMessagesAscending,
  sortChatsByFavoriteAndDate,
} from "../../utils/messagesHelpers";
import { StatusPill } from "../common/StatusPill";
import { DmHistoryPanel } from "./messages/DmHistoryPanel";

interface MessagesTabProps {
  inTauri: boolean;
  authUser: AuthUser | null;
  subTab: "inbox" | "history";
  chats: WfmChat[];
  selectedChatId: string | null;
  messages: WfmChatMessage[];
  loadingChats: boolean;
  loadingMessages: boolean;
  chatInput: string;
  sendingMessage: boolean;
  favorites: string[];
  dmHistory: DmHistoryEntry[];
  deletingAllChats: boolean;
  confirmDeleteAllChats: boolean;
  copiedId: string | null;
  onChangeSubTab: (t: "inbox" | "history") => void;
  onGoToSignIn: () => void;
  onRefreshChats: () => void;
  onSelectChat: (chat: WfmChat) => void;
  onDeleteChat: (chatId: string) => void;
  onDeleteAllNonFavoriteChats: () => void;
  onToggleFavorite: (nickname: string) => void;
  onCopyWhisper: (nickname: string) => void;
  onWhisperOnWfm: (nickname: string, message?: string, feedbackKey?: string) => void;
  onChatInputChange: (val: string) => void;
  onSendMessage: (e: FormEvent) => void;
}

export function MessagesTab({
  inTauri,
  authUser,
  subTab,
  chats,
  selectedChatId,
  messages,
  loadingChats,
  loadingMessages,
  chatInput,
  sendingMessage,
  favorites,
  dmHistory,
  deletingAllChats,
  confirmDeleteAllChats,
  copiedId,
  onChangeSubTab,
  onGoToSignIn,
  onRefreshChats,
  onSelectChat,
  onDeleteChat,
  onDeleteAllNonFavoriteChats,
  onToggleFavorite,
  onCopyWhisper,
  onWhisperOnWfm,
  onChatInputChange,
  onSendMessage,
}: MessagesTabProps) {
  const favSet = useMemo(() => new Set(favorites), [favorites]);
  const sortedChats = useMemo(
    () => sortChatsByFavoriteAndDate(chats, favSet, authUser),
    [chats, favSet, authUser],
  );
  const selectedChat = chats.find((c) => c.id === selectedChatId) ?? null;
  const selectedPartner = selectedChat ? resolveChatPartner(selectedChat, authUser) : null;
  const selectedPartnerName =
    selectedPartner?.ingameName || selectedChat?.chatName || "Conversation";
  const selectedIsFav = favSet.has(selectedPartnerName.toLowerCase());
  const nonFavCount = useMemo(
    () => countNonFavoriteChats(chats, favSet, authUser),
    [chats, favSet, authUser],
  );
  const orderedMessages = useMemo(() => sortChatMessagesAscending(messages), [messages]);
  const messagesEndRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    messagesEndRef.current?.scrollIntoView({ behavior: "auto", block: "end" });
  }, [orderedMessages.length, selectedChatId]);

  return (
    <>
      <div className="topbar">
        <div>
          <h1>Messages</h1>
          <p className="muted">Warframe.market direct messages &amp; recent contact history</p>
        </div>
        <div style={{ display: "flex", gap: 8, alignItems: "center", flexWrap: "wrap" }}>
          {authUser && subTab === "inbox" && nonFavCount > 0 && (
            <button
              type="button"
              className={`btn ${confirmDeleteAllChats ? "btn-warn" : ""}`}
              disabled={!inTauri || deletingAllChats}
              onClick={onDeleteAllNonFavoriteChats}
              title="Deletes all non-favorite Warframe.market conversations (★ Favorites are kept)"
            >
              <Trash2 size={14} />
              {deletingAllChats
                ? "Deleting..."
                : confirmDeleteAllChats
                  ? `Confirm Delete (${nonFavCount})`
                  : "Delete All Convos"}
            </button>
          )}
          {authUser && subTab === "inbox" && (
            <button
              type="button"
              className="btn"
              disabled={!inTauri || loadingChats}
              onClick={onRefreshChats}
            >
              <RefreshCw size={14} />
              {loadingChats ? "Refreshing..." : "Refresh"}
            </button>
          )}
        </div>
      </div>

      <div style={{ display: "flex", gap: 8 }}>
        <button
          type="button"
          className={`btn ${subTab === "inbox" ? "btn-primary" : ""}`}
          onClick={() => onChangeSubTab("inbox")}
        >
          <MessageSquare size={14} /> WFM Inbox ({chats.length})
        </button>
        <button
          type="button"
          className={`btn ${subTab === "history" ? "btn-primary" : ""}`}
          onClick={() => onChangeSubTab("history")}
        >
          <History size={14} /> Recent History ({dmHistory.length})
        </button>
      </div>

      {subTab === "history" ? (
        <DmHistoryPanel
          dmHistory={dmHistory}
          favSet={favSet}
          copiedId={copiedId}
          onToggleFavorite={onToggleFavorite}
          onCopyWhisper={onCopyWhisper}
          onWhisperOnWfm={onWhisperOnWfm}
        />
      ) : !authUser ? (
        <div
          className="card"
          style={{ display: "flex", alignItems: "center", justifyContent: "space-between" }}
        >
          <p className="muted">
            Sign in to Warframe.market to view and reply to your direct messages.
          </p>
          <button type="button" className="btn btn-primary" onClick={onGoToSignIn}>
            Sign In
          </button>
        </div>
      ) : (
        <div className="split-grid" style={{ alignItems: "stretch", minHeight: 460 }}>
          {/* Conversation list */}
          <div className="card" style={{ display: "flex", flexDirection: "column", gap: 10 }}>
            <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center" }}>
              <strong style={{ fontSize: 13 }}>Conversations ({sortedChats.length})</strong>
            </div>
            <div className="item-list" style={{ maxHeight: 500 }}>
              {loadingChats && sortedChats.length === 0 ? (
                <p className="muted">Loading conversations...</p>
              ) : sortedChats.length === 0 ? (
                <p className="muted">No Warframe.market conversations yet.</p>
              ) : (
                sortedChats.map((chat) => {
                  const partner = resolveChatPartner(chat, authUser);
                  const partnerName = partner?.ingameName || chat.chatName || "Unknown Tenno";
                  const isSelected = chat.id === selectedChatId;
                  const isFav = favSet.has(partnerName.toLowerCase());
                  return (
                    <div
                      key={chat.id}
                      className={`item-row ${isSelected ? "selected" : ""}`}
                      style={{
                        display: "flex",
                        alignItems: "center",
                        justifyContent: "space-between",
                        gap: 8,
                        cursor: "pointer",
                        borderColor: isFav && !isSelected ? "rgba(217, 181, 102, 0.35)" : undefined,
                      }}
                      onClick={() => onSelectChat(chat)}
                    >
                      <div style={{ minWidth: 0, flex: 1 }}>
                        <div
                          style={{
                            display: "flex",
                            alignItems: "center",
                            gap: 6,
                            flexWrap: "wrap",
                          }}
                        >
                          <button
                            type="button"
                            onClick={(e) => {
                              e.stopPropagation();
                              onToggleFavorite(partnerName);
                            }}
                            style={{
                              background: "none",
                              border: "none",
                              cursor: "pointer",
                              padding: 0,
                              color: isFav ? "#f5d78e" : "var(--text-muted)",
                              display: "inline-flex",
                            }}
                            title={
                              isFav
                                ? "Favorited (protected from Delete All)"
                                : "Favorite contact (protects from Delete All)"
                            }
                          >
                            <Star size={13} fill={isFav ? "#f5d78e" : "none"} />
                          </button>
                          <strong style={{ fontSize: 13 }}>{partnerName}</strong>
                          {partner?.status && <StatusPill status={partner.status} />}
                        </div>
                        <div className="muted" style={{ fontSize: 11, marginTop: 2 }}>
                          {chat.lastUpdate ? formatRelativeTime(chat.lastUpdate) : ""}
                          {partner?.lastSeen && partner.status?.toLowerCase() === "offline"
                            ? ` • Seen ${formatRelativeTime(partner.lastSeen)}`
                            : ""}
                        </div>
                      </div>
                      <div style={{ display: "flex", alignItems: "center", gap: 6, flexShrink: 0 }}>
                        {chat.unreadCount > 0 && (
                          <span className="nav-unread-badge">{chat.unreadCount}</span>
                        )}
                        <button
                          type="button"
                          className="btn"
                          style={{ padding: "3px 6px" }}
                          title="Delete conversation"
                          onClick={(e) => {
                            e.stopPropagation();
                            onDeleteChat(chat.id);
                          }}
                        >
                          <Trash2 size={12} />
                        </button>
                      </div>
                    </div>
                  );
                })
              )}
            </div>
          </div>

          {/* Active conversation thread */}
          <div className="card" style={{ display: "flex", flexDirection: "column", gap: 12 }}>
            {!selectedChat ? (
              <div
                className="muted"
                style={{
                  flex: 1,
                  display: "flex",
                  flexDirection: "column",
                  alignItems: "center",
                  justifyContent: "center",
                  gap: 8,
                  minHeight: 360,
                }}
              >
                <MessageSquare size={28} opacity={0.45} />
                <span>Select a conversation on the left to read and reply.</span>
              </div>
            ) : (
              <>
                <div
                  className="topbar"
                  style={{
                    paddingBottom: 8,
                    borderBottom: "1px solid var(--border)",
                  }}
                >
                  <div style={{ display: "flex", alignItems: "center", gap: 8, flexWrap: "wrap" }}>
                    <button
                      type="button"
                      onClick={() => onToggleFavorite(selectedPartnerName)}
                      style={{
                        background: "none",
                        border: "none",
                        cursor: "pointer",
                        padding: 2,
                        color: selectedIsFav ? "#f5d78e" : "var(--text-muted)",
                        display: "inline-flex",
                      }}
                      title={selectedIsFav ? "Remove from Favorites" : "Favorite contact"}
                    >
                      <Star size={15} fill={selectedIsFav ? "#f5d78e" : "none"} />
                    </button>
                    <strong style={{ fontSize: 15 }}>{selectedPartnerName}</strong>
                    {selectedPartner?.status && <StatusPill status={selectedPartner.status} />}
                    {selectedPartner?.lastSeen && (
                      <span
                        className="muted"
                        style={{ fontSize: 11 }}
                        title={`Last seen online: ${formatExactDate(selectedPartner.lastSeen) ?? selectedPartner.lastSeen}`}
                      >
                        Seen {formatRelativeTime(selectedPartner.lastSeen)}
                      </span>
                    )}
                  </div>
                </div>

                <div
                  style={{
                    flex: 1,
                    display: "flex",
                    flexDirection: "column",
                    gap: 8,
                    maxHeight: 380,
                    overflowY: "auto",
                    paddingRight: 4,
                  }}
                >
                  {loadingMessages ? (
                    <p className="muted">Loading messages...</p>
                  ) : orderedMessages.length === 0 ? (
                    <p className="muted">No messages in this conversation.</p>
                  ) : (
                    <>
                      {orderedMessages.map((msg) => {
                        const isMine =
                          msg.messageFrom === authUser.id ||
                          msg.messageFrom.toLowerCase() === authUser.ingameName.toLowerCase();
                        return (
                          <div
                            key={msg.id}
                            style={{
                              alignSelf: isMine ? "flex-end" : "flex-start",
                              maxWidth: "78%",
                              padding: "8px 11px",
                              borderRadius: 10,
                              background: isMine
                                ? "rgba(217, 181, 102, 0.16)"
                                : "var(--bg-elevated)",
                              border: isMine
                                ? "1px solid rgba(217, 181, 102, 0.4)"
                                : "1px solid var(--border)",
                            }}
                          >
                            <div
                              style={{
                                fontSize: 13,
                                whiteSpace: "pre-wrap",
                                wordBreak: "break-word",
                              }}
                            >
                              {stripHtmlToText(msg.message)}
                            </div>
                            {msg.sendDate && (
                              <div
                                className="muted"
                                style={{
                                  fontSize: 10,
                                  marginTop: 4,
                                  textAlign: isMine ? "right" : "left",
                                }}
                                title={formatExactDate(msg.sendDate)}
                              >
                                {formatRelativeTime(msg.sendDate)}
                              </div>
                            )}
                          </div>
                        );
                      })}
                      <div ref={messagesEndRef} />
                    </>
                  )}
                </div>

                <form
                  onSubmit={onSendMessage}
                  style={{
                    display: "flex",
                    gap: 8,
                    paddingTop: 6,
                    borderTop: "1px solid var(--border)",
                  }}
                >
                  <input
                    className="input"
                    type="text"
                    style={{ flex: 1 }}
                    placeholder="Type a Warframe.market message..."
                    value={chatInput}
                    onChange={(e) => onChatInputChange(e.target.value)}
                    disabled={!inTauri || sendingMessage}
                  />
                  <button
                    type="submit"
                    className="btn btn-primary"
                    disabled={!inTauri || sendingMessage || !chatInput.trim()}
                  >
                    <Send size={14} /> {sendingMessage ? "Sending..." : "Send"}
                  </button>
                </form>
              </>
            )}
          </div>
        </div>
      )}
    </>
  );
}
