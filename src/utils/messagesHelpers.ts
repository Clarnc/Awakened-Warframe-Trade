import type { AuthUser, WfmChat, WfmChatMessage } from "../types/models";

export function sortChatMessagesAscending(messages: WfmChatMessage[]): WfmChatMessage[] {
  return [...messages].sort((a, b) => {
    const aMs = a.sendDate ? Date.parse(a.sendDate) : Number.NaN;
    const bMs = b.sendDate ? Date.parse(b.sendDate) : Number.NaN;
    const aValid = !Number.isNaN(aMs);
    const bValid = !Number.isNaN(bMs);
    if (aValid && bValid && aMs !== bMs) return aMs - bMs;
    if (aValid !== bValid) return aValid ? -1 : 1;
    return (a.sendDate ?? "").localeCompare(b.sendDate ?? "");
  });
}

export function resolveChatPartner(chat: WfmChat, authUser: AuthUser | null) {
  const other = chat.chatWith.find(
    (u) =>
      u.id !== authUser?.id &&
      u.ingameName.toLowerCase() !== (authUser?.ingameName ?? "").toLowerCase(),
  );
  return other ?? chat.chatWith[0] ?? null;
}

export function sortChatsByFavoriteAndDate(
  chats: WfmChat[],
  favSet: Set<string>,
  authUser: AuthUser | null,
): WfmChat[] {
  return [...chats].sort((a, b) => {
    const aName = (resolveChatPartner(a, authUser)?.ingameName || a.chatName || "").toLowerCase();
    const bName = (resolveChatPartner(b, authUser)?.ingameName || b.chatName || "").toLowerCase();
    const aFav = favSet.has(aName) ? 1 : 0;
    const bFav = favSet.has(bName) ? 1 : 0;
    if (aFav !== bFav) return bFav - aFav;
    return (b.lastUpdate ?? "").localeCompare(a.lastUpdate ?? "");
  });
}

export function countNonFavoriteChats(
  chats: WfmChat[],
  favSet: Set<string>,
  authUser: AuthUser | null,
): number {
  return chats.filter((c) => {
    const name = (resolveChatPartner(c, authUser)?.ingameName || c.chatName || "").toLowerCase();
    return !favSet.has(name);
  }).length;
}
