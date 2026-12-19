import type { AuthUser, WfmChat } from "../types/models";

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
