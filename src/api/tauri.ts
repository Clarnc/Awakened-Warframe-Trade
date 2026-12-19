import { invoke } from "@tauri-apps/api/core";
import type {
  AppSettings,
  AuthUser,
  BulkUpdateOrdersResult,
  CacheStatus,
  CachedItem,
  CreateOrderRequest,
  CreateRivenAuctionRequest,
  DmHistoryEntry,
  EnvironmentInfo,
  GamePresenceState,
  ItemOfferDraft,
  ItemSalesSummary,
  LichWeapon,
  MarkOrderSoldResult,
  MarketAuction,
  MarketOrder,
  OcrConfig,
  OrderPricingMode,
  OverlayPriceCheckPayload,
  PaddleOcrStatus,
  ParsedRiven,
  RelicOverlayPayload,
  RivenCatalog,
  RivenDetectedStat,
  SearchLichAuctionsQuery,
  SearchRivenAuctionsQuery,
  SingleOrderUpdateResult,
  SuggestedPriceResult,
  TopOrders,
  TradeHistoryEntry,
  UpdateAuctionRequest,
  UpdateCheckResult,
  UpdateOrderRequest,
  WfmChat,
  WfmChatMessage,
} from "../types/models";

export * from "../types/models";
export const isTauriRuntime = (): boolean =>
  typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

/**
 * In release builds, embedded WebView2 scripts can execute a few milliseconds before
 * Tauri's `.setup()` finishes calling `app.manage(AppState)`. Retry transparently if
 * Tauri reports `state not managed` during startup so UI initialization never fails.
 */
async function invokeReady<T>(
  cmd: string,
  args?: Record<string, unknown>,
): Promise<T> {
  const maxAttempts = 20;
  for (let attempt = 0; attempt < maxAttempts; attempt++) {
    try {
      return await invoke<T>(cmd, args);
    } catch (err) {
      const msg = String(err);
      if (msg.includes("state not managed") && attempt + 1 < maxAttempts) {
        await new Promise((r) => setTimeout(r, 80));
        continue;
      }
      throw err;
    }
  }
  return invoke<T>(cmd, args);
}

export async function syncItems(): Promise<CacheStatus> {
  return invokeReady<CacheStatus>("sync_items");
}

export async function getCacheStatus(): Promise<CacheStatus> {
  return invokeReady<CacheStatus>("get_cache_status");
}

export async function searchItems(
  query: string,
  limit = 20,
): Promise<CachedItem[]> {
  return invoke<CachedItem[]>("search_items", { query, limit });
}

export async function getRelatedItems(slug: string): Promise<CachedItem[]> {
  return invoke<CachedItem[]>("get_related_items", { slug });
}

export async function getTopOrders(
  slug: string,
  rank?: number | null,
  limit?: number | null,
): Promise<TopOrders> {
  return invoke<TopOrders>("get_top_orders", {
    slug,
    rank: rank ?? null,
    limit: limit ?? null,
  });
}

export async function getItemSalesSummary(
  slug: string,
  rank?: number | null,
): Promise<ItemSalesSummary> {
  return invoke<ItemSalesSummary>("get_item_sales_summary", {
    slug,
    rank: rank ?? null,
  });
}

export async function getUserOrders(userSlug: string): Promise<MarketOrder[]> {
  return invoke<MarketOrder[]>("get_user_orders", { userSlug });
}

export async function getEnvironmentInfo(): Promise<EnvironmentInfo> {
  return invoke<EnvironmentInfo>("get_environment_info");
}

export async function getOcrConfig(): Promise<OcrConfig> {
  return invokeReady<OcrConfig>("get_ocr_config");
}

export async function getAppSettings(): Promise<AppSettings> {
  return invokeReady<AppSettings>("get_app_settings");
}

export async function getGamePresence(): Promise<GamePresenceState> {
  return invokeReady<GamePresenceState>("get_game_presence");
}

export async function setPriceCheckHotkey(hotkey: string): Promise<AppSettings> {
  return invoke<AppSettings>("set_price_check_hotkey", { hotkey });
}

export async function setDebugMode(enabled: boolean): Promise<AppSettings> {
  return invoke<AppSettings>("set_debug_mode", { enabled });
}

export async function setDebugCaptureBorder(enabled: boolean): Promise<AppSettings> {
  return invoke<AppSettings>("set_debug_capture_border", { enabled });
}

export async function setDebugShowRawOcr(enabled: boolean): Promise<AppSettings> {
  return invoke<AppSettings>("set_debug_show_raw_ocr", { enabled });
}

export async function setDebugShowDiagnostics(enabled: boolean): Promise<AppSettings> {
  return invoke<AppSettings>("set_debug_show_diagnostics", { enabled });
}

export async function setExcludeOverlayFromCapture(enabled: boolean): Promise<AppSettings> {
  return invoke<AppSettings>("set_exclude_overlay_from_capture", { enabled });
}

export async function getPaddleOcrStatus(): Promise<PaddleOcrStatus> {
  return invokeReady<PaddleOcrStatus>("get_paddle_ocr_status");
}

export async function downloadPaddleOcrModels(): Promise<PaddleOcrStatus> {
  return invoke<PaddleOcrStatus>("download_paddle_ocr_models");
}

export async function setUsePaddleOcr(enabled: boolean): Promise<AppSettings> {
  return invoke<AppSettings>("set_use_paddle_ocr", { enabled });
}

export async function setIngameNotifications(enabled: boolean): Promise<AppSettings> {
  return invoke<AppSettings>("set_ingame_notifications", { enabled });
}

export async function setAdaptiveWfmStatus(enabled: boolean): Promise<AppSettings> {
  return invoke<AppSettings>("set_adaptive_wfm_status", { enabled });
}

export async function setHideToTray(enabled: boolean): Promise<AppSettings> {
  return invoke<AppSettings>("set_hide_to_tray", { enabled });
}

export async function setStartWithWindows(enabled: boolean): Promise<AppSettings> {
  return invoke<AppSettings>("set_start_with_windows", { enabled });
}

export async function setAfkCheckEnabled(enabled: boolean): Promise<AppSettings> {
  return invoke<AppSettings>("set_afk_check_enabled", { enabled });
}

export async function setAfkTimeoutMinutes(minutes: number): Promise<AppSettings> {
  return invoke<AppSettings>("set_afk_timeout_minutes", { minutes });
}

export async function setDndMode(enabled: boolean): Promise<AppSettings> {
  return invoke<AppSettings>("set_dnd_mode", { enabled });
}

export async function hideMainToTray(): Promise<void> {
  return invoke<void>("hide_main_to_tray");
}

export async function reregisterGlobalShortcut(): Promise<void> {
  return invoke<void>("reregister_global_shortcut");
}

export async function setAutoSyncTrades(enabled: boolean): Promise<AppSettings> {
  return invoke<AppSettings>("set_auto_sync_trades", { enabled });
}

export async function setSmaPriceOffset(offset: number): Promise<AppSettings> {
  return invoke<AppSettings>("set_sma_price_offset", { offset });
}

export async function setRelicRewardOverlay(enabled: boolean): Promise<AppSettings> {
  return invoke<AppSettings>("set_relic_reward_overlay", { enabled });
}

export async function getLatestRelicRewards(): Promise<RelicOverlayPayload | null> {
  return invokeReady<RelicOverlayPayload | null>("get_latest_relic_rewards");
}

export async function triggerTestRelicOverlay(): Promise<void> {
  return invoke<void>("trigger_test_relic_overlay");
}

export async function triggerTestWhisper(): Promise<void> {
  return invoke<void>("trigger_test_whisper");
}

export async function toggleOverlayWindow(): Promise<boolean> {
  return invoke<boolean>("toggle_overlay_window");
}

export async function signIn(email: string, password: string): Promise<AuthUser> {
  return invoke<AuthUser>("sign_in", { email, password });
}

export async function signInWithToken(token: string): Promise<AuthUser> {
  return invoke<AuthUser>("sign_in_with_token", { token });
}

export async function signInViaWebview(): Promise<AuthUser> {
  return invoke<AuthUser>("sign_in_via_webview");
}

export async function signOut(): Promise<void> {
  return invoke<void>("sign_out");
}

export async function getAuthUser(): Promise<AuthUser | null> {
  return invokeReady<AuthUser | null>("get_auth_user");
}

export async function getMyOrders(): Promise<MarketOrder[]> {
  return invoke<MarketOrder[]>("get_my_orders");
}

export async function createOrder(request: CreateOrderRequest): Promise<MarketOrder> {
  return invoke<MarketOrder>("create_order", { request });
}

export async function updateOrder(
  orderId: string,
  request: UpdateOrderRequest,
): Promise<MarketOrder> {
  return invoke<MarketOrder>("update_order", { orderId, request });
}



export async function suggestItemPrice(
  slug: string,
  orderType: "sell" | "buy",
  mode: "undercut" | "sma",
  rank?: number | null,
  smaOffset?: number | null,
): Promise<SuggestedPriceResult> {
  return invoke<SuggestedPriceResult>("suggest_item_price", {
    slug,
    orderType,
    rank: rank ?? null,
    mode,
    smaOffset: smaOffset ?? null,
  });
}

export async function updateSingleOrder(
  orderId: string,
  matchUndercut: boolean,
  pricingMode?: OrderPricingMode,
  smaOffset?: number | null,
): Promise<SingleOrderUpdateResult> {
  return invoke<SingleOrderUpdateResult>("update_single_order", {
    orderId,
    matchUndercut,
    pricingMode: pricingMode ?? null,
    smaOffset: smaOffset ?? null,
  });
}

export async function updateAllOrders(
  matchUndercut: boolean,
  pricingMode?: OrderPricingMode,
  smaOffset?: number | null,
): Promise<BulkUpdateOrdersResult> {
  return invoke<BulkUpdateOrdersResult>("update_all_orders", {
    matchUndercut,
    pricingMode: pricingMode ?? null,
    smaOffset: smaOffset ?? null,
  });
}

export async function markOrderSold(
  orderId: string,
  quantity = 1,
): Promise<MarkOrderSoldResult> {
  return invoke<MarkOrderSoldResult>("mark_order_sold", { orderId, quantity });
}

export async function setAllOrdersVisibility(visible: boolean): Promise<MarketOrder[]> {
  return invoke<MarketOrder[]>("set_all_orders_visibility", { visible });
}

export async function deleteOrder(orderId: string): Promise<void> {
  return invoke<void>("delete_order", { orderId });
}

export async function syncRivenCatalog(): Promise<RivenCatalog> {
  return invoke<RivenCatalog>("sync_riven_catalog");
}

export async function getRivenCatalog(): Promise<RivenCatalog> {
  return invokeReady<RivenCatalog>("get_riven_catalog");
}

export async function getMyAuctions(): Promise<MarketAuction[]> {
  return invoke<MarketAuction[]>("get_my_auctions");
}

export async function searchRivenAuctions(
  query: SearchRivenAuctionsQuery,
): Promise<MarketAuction[]> {
  return invoke<MarketAuction[]>("search_riven_auctions", { query });
}

export async function createRivenAuction(
  request: CreateRivenAuctionRequest,
): Promise<MarketAuction> {
  return invoke<MarketAuction>("create_riven_auction", { request });
}

export async function updateAuction(
  auctionId: string,
  request: UpdateAuctionRequest,
): Promise<MarketAuction> {
  return invoke<MarketAuction>("update_auction", { auctionId, request });
}

export async function setAllAuctionsVisibility(visible: boolean): Promise<MarketAuction[]> {
  return invoke<MarketAuction[]>("set_all_auctions_visibility", { visible });
}

export async function closeAuction(auctionId: string): Promise<void> {
  return invoke<void>("close_auction", { auctionId });
}

export async function getTradeHistory(limit = 200): Promise<TradeHistoryEntry[]> {
  return invokeReady<TradeHistoryEntry[]>("get_trade_history", { limit });
}

export async function deleteTradeHistoryEntry(id: number): Promise<void> {
  return invoke<void>("delete_trade_history_entry", { id });
}

export async function clearTradeHistory(): Promise<void> {
  return invoke<void>("clear_trade_history");
}

export async function decodeRivenName(
  rivenName: string,
  weaponSlug?: string | null,
): Promise<RivenDetectedStat[]> {
  return invoke<RivenDetectedStat[]>("decode_riven_name_cmd", {
    rivenName,
    weaponSlug: weaponSlug ?? null,
  });
}

export async function sendRivenToDashboard(riven: ParsedRiven): Promise<void> {
  return invoke<void>("send_riven_to_dashboard", { riven });
}

export async function sendItemToDashboard(draft: ItemOfferDraft): Promise<void> {
  return invoke<void>("send_item_to_dashboard", { draft });
}

export async function scanScreenPriceCheck(): Promise<OverlayPriceCheckPayload> {
  return invoke<OverlayPriceCheckPayload>("scan_screen_price_check");
}

export async function hideOverlayWindow(): Promise<void> {
  return invoke<void>("hide_overlay_window");
}

export async function setSmaPrettyRounding(enabled: boolean): Promise<AppSettings> {
  return invoke<AppSettings>("set_sma_pretty_rounding", { enabled });
}

export async function setAutoBumpEnabled(enabled: boolean): Promise<AppSettings> {
  return invoke<AppSettings>("set_auto_bump_enabled", { enabled });
}

export async function setAutoBumpMode(mode: "undercut" | "sma"): Promise<AppSettings> {
  return invoke<AppSettings>("set_auto_bump_mode", { mode });
}

export async function setAutoBumpRaiseToNext(enabled: boolean): Promise<AppSettings> {
  return invoke<AppSettings>("set_auto_bump_raise_to_next", { enabled });
}

export async function setAppTheme(theme: string): Promise<AppSettings> {
  return invoke<AppSettings>("set_app_theme", { theme });
}

export async function setCustomThemeColors(bg: string, accent: string): Promise<AppSettings> {
  return invoke<AppSettings>("set_custom_theme_colors", { bg, accent });
}

export async function setManualWfmStatus(
  status: "ingame" | "online" | "invisible" | "",
): Promise<AppSettings> {
  return invoke<AppSettings>("set_manual_wfm_status", { status });
}

export async function getLichWeapons(auctionType: "lich" | "sister"): Promise<LichWeapon[]> {
  return invoke<LichWeapon[]>("get_lich_weapons", { auctionType });
}

export async function searchLichAuctions(query: SearchLichAuctionsQuery): Promise<MarketAuction[]> {
  return invoke<MarketAuction[]>("search_lich_auctions", { query });
}

export async function getWfmChats(): Promise<WfmChat[]> {
  return invoke<WfmChat[]>("get_wfm_chats");
}

export async function getWfmChatMessages(chatId: string): Promise<WfmChatMessage[]> {
  return invoke<WfmChatMessage[]>("get_wfm_chat_messages", { chatId });
}

export async function sendWfmChatMessage(chatId: string, message: string): Promise<void> {
  return invoke<void>("send_wfm_chat_message", { chatId, message });
}

export async function deleteWfmChat(chatId: string): Promise<void> {
  return invoke<void>("delete_wfm_chat", { chatId });
}

export async function deleteNonFavoriteWfmChats(): Promise<string[]> {
  return invoke<string[]>("delete_non_favorite_wfm_chats");
}

export async function getDmHistory(limit = 100): Promise<DmHistoryEntry[]> {
  return invoke<DmHistoryEntry[]>("get_dm_history", { limit });
}

export async function getDmFavorites(): Promise<string[]> {
  return invoke<string[]>("get_dm_favorites");
}

export async function toggleDmFavorite(nickname: string): Promise<boolean> {
  return invoke<boolean>("toggle_dm_favorite", { nickname });
}

export async function startWfmChat(
  username: string,
  userId?: string | null,
): Promise<WfmChat> {
  return invoke<WfmChat>("start_wfm_chat", { username, userId: userId ?? null });
}

export async function openWfmDmInDashboard(
  username: string,
  userId?: string | null,
  message?: string | null,
): Promise<void> {
  return invoke<void>("open_wfm_dm_in_dashboard", {
    username,
    userId: userId ?? null,
    message: message ?? null,
  });
}

export async function openWfmProfile(username: string): Promise<void> {
  return invoke<void>("open_wfm_profile", { username });
}

export async function checkForUpdates(): Promise<UpdateCheckResult> {
  return invoke<UpdateCheckResult>("check_for_updates");
}

export async function downloadAndInstallUpdate(
  assetUrl: string,
  assetName: string,
): Promise<void> {
  return invoke<void>("download_and_install_update", { assetUrl, assetName });
}

export async function openReleaseUrl(url: string): Promise<void> {
  return invoke<void>("open_release_url", { url });
}
