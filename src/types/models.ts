export interface CacheStatus {
  itemCount: number;
  modCount: number;
  lastSyncedAt: string | null;
}

export interface CachedItem {
  id: string;
  slug: string;
  name: string;
  tags: string[];
  ducats: number | null;
  maxRank: number | null;
  vaulted: boolean | null;
  tradingTax: number | null;
  thumb: string | null;
  score: number;
}

export interface OrderUser {
  id?: string | null;
  ingameName: string;
  slug?: string | null;
  status?: string | null;
  reputation?: number | null;
  platform?: string | null;
  crossplay?: boolean | null;
  lastSeen?: string | null;
}

export interface MarketOrder {
  id: string;
  itemId?: string | null;
  orderType: string;
  platinum: number;
  quantity: number;
  rank?: number | null;
  perTrade?: number | null;
  subtype?: string | null;
  visible?: boolean | null;
  createdAt?: string | null;
  updatedAt?: string | null;
  user?: OrderUser | null;
  item?: CachedItem | null;
}

export const WFM_ASSETS_BASE = "https://warframe.market/static/assets/";

export function itemThumbUrl(thumb?: string | null): string | null {
  if (!thumb) return null;
  if (thumb.startsWith("http://") || thumb.startsWith("https://")) return thumb;
  return `${WFM_ASSETS_BASE}${thumb.replace(/^\/+/, "")}`;
}

export interface AuthUser {
  id: string;
  ingameName: string;
  slug?: string | null;
  platform?: string | null;
  status?: string | null;
  reputation?: number | null;
  avatar?: string | null;
}

export interface CreateOrderRequest {
  itemId: string;
  type: "buy" | "sell";
  platinum: number;
  quantity: number;
  rank?: number;
  visible?: boolean;
}

export interface UpdateOrderRequest {
  platinum?: number;
  quantity?: number;
  rank?: number;
  perTrade?: number;
  visible?: boolean;
}

export interface BulkOrderChange {
  orderId: string;
  itemName: string;
  orderType: string;
  oldPlatinum: number;
  newPlatinum: number;
  status: "matched" | "bumped" | "failed" | string;
  error?: string | null;
}

export interface BulkUpdateProgress {
  current: number;
  total: number;
  itemName: string;
}

export interface BulkUpdateOrdersResult {
  totalVisible: number;
  updatedCount: number;
  matchedCount: number;
  bumpedCount: number;
  failedCount: number;
  orders: MarketOrder[];
  changes: BulkOrderChange[];
}

export interface SingleOrderUpdateResult {
  order: MarketOrder;
  oldPlatinum: number;
  newPlatinum: number;
  matched: boolean;
}

export interface TradeHistoryItem {
  name: string;
  quantity: number;
  rank?: number | null;
  subtype?: string | null;
  itemSlug?: string | null;
}

export interface TradeHistoryEntry {
  id: number;
  itemSlug: string;
  itemName: string;
  tradeType: "sell" | "buy" | "swap" | string;
  platinum: number;
  quantity: number;
  counterpart?: string | null;
  tradedAt: string;
  offeredItems: TradeHistoryItem[];
  receivedItems: TradeHistoryItem[];
  source: "ee_log" | "manual" | string;
  wfmSynced: boolean;
}

export interface MarkOrderSoldResult {
  deleted: boolean;
  remainingOrder?: MarketOrder | null;
  tradeEntry: TradeHistoryEntry;
}

export interface CachedRivenWeapon {
  id: string;
  slug: string;
  name: string;
  rivenType?: string | null;
  disposition?: number | null;
  reqMasteryRank?: number | null;
  thumb?: string | null;
}

export interface CachedRivenAttribute {
  id: string;
  slug: string;
  name: string;
  group?: string | null;
  positiveOnly: boolean;
  negativeOnly: boolean;
  unit?: string | null;
  prefix?: string | null;
  suffix?: string | null;
}

export interface RivenCatalog {
  weapons: CachedRivenWeapon[];
  attributes: CachedRivenAttribute[];
}

export interface AuctionRivenAttribute {
  url_name: string;
  value: number;
  positive: boolean;
}

export interface AuctionItem {
  type: string;
  weapon_url_name?: string | null;
  name?: string | null;
  mastery_level?: number | null;
  re_rolls?: number | null;
  mod_rank?: number | null;
  polarity?: string | null;
  attributes: AuctionRivenAttribute[];
  element?: string | null;
  damage?: number | null;
  having_ephemera?: boolean | null;
  ephemera?: string | null;
  quirk?: string | null;
}

export interface AuctionOwner {
  id?: string | null;
  ingame_name: string;
  status?: string | null;
  reputation?: number | null;
  region?: string | null;
  last_seen?: string | null;
}

export interface MarketAuction {
  id: string;
  starting_price: number;
  buyout_price?: number | null;
  top_bid?: number | null;
  is_direct_sell?: boolean | null;
  visible?: boolean | null;
  closed?: boolean | null;
  note?: string | null;
  minimal_reputation?: number | null;
  created?: string | null;
  updated?: string | null;
  owner?: AuctionOwner | null;
  item: AuctionItem;
}

export interface CreateRivenAuctionRequest {
  weaponUrlName: string;
  name: string;
  masteryLevel: number;
  reRolls: number;
  modRank: number;
  polarity: string;
  attributes: AuctionRivenAttribute[];
  startingPrice: number;
  buyoutPrice: number | null;
  minimalReputation: number;
  note: string;
}

export interface UpdateAuctionRequest {
  startingPrice: number;
  buyoutPrice: number | null;
  minimalReputation?: number | null;
  visible?: boolean | null;
  note: string;
}

export interface SearchRivenAuctionsQuery {
  weaponUrlName: string;
  positiveStats?: string[];
  negativeStats?: string | null;
  polarity?: string | null;
  buyoutPolicy?: string | null;
  sortBy?: string | null;
}

export interface TopOrders {
  sell: MarketOrder[];
  buy: MarketOrder[];
}

export interface ItemSalesSummary {
  soldToday: number;
  soldWeek: number;
  soldMonth: number;
  avgPrice24h?: number | null;
  movingAvg?: number | null;
  avgPricePeriod?: string | null;
  modRank?: number | null;
}

export type OrderPricingMode = "bump" | "undercut" | "sma";

export interface SuggestedPriceResult {
  platinum: number;
  basePrice: number;
  mode: "undercut" | "sma" | string;
  sourceLabel: string;
}

export interface ItemOfferDraft {
  item: CachedItem;
  rank?: number | null;
  suggestedPlatinum?: number | null;
}

export interface ParsedStat {
  value: number;
  positive: boolean;
  unit?: string | null;
  rawLabel: string;
  rivenAttrSlug?: string | null;
  rivenAttrName?: string | null;
}

export interface RivenDetectedStat {
  slug: string;
  name: string;
  positive: boolean;
  value?: number | null;
  unit?: string | null;
  source: "both" | "name" | "ocr" | string;
}

export interface ParsedRiven {
  weaponSlug?: string | null;
  weaponName?: string | null;
  rivenName: string;
  masteryRank?: number | null;
  reRolls?: number | null;
  modRank?: number | null;
  nameStats: RivenDetectedStat[];
  stats: RivenDetectedStat[];
}

export interface ParsedModCard {
  titleLines: string[];
  stats: ParsedStat[];
  descriptionLines: string[];
  category?: string | null;
  cardCenterX?: number | null;
  detectedRank?: number | null;
  isRiven: boolean;
  riven?: ParsedRiven | null;
}

export interface OverlayPriceCheckPayload {
  ocrLines: string[];
  ocrPassUsed?: string;
  parsedCard?: ParsedModCard | null;
  untradableName?: string | null;
  untradableReason?: string | null;
  matches: CachedItem[];
  relatedItems?: CachedItem[];
  selectedItem: CachedItem | null;
  topOrders: TopOrders | null;
  salesSummary: ItemSalesSummary | null;
  rivenAuctions?: MarketAuction[] | null;
  autoMaxRank?: boolean;
  elapsedMs: number;
}

export interface EnvironmentInfo {
  os: string;
  eeLogPath: string | null;
  eeLogExists: boolean;
}

export interface WarframeFontSpec {
  gamePath: string;
  family: string;
  isSdf: boolean;
  isCondensed: boolean;
  notes: string;
}

export interface AppSettings {
  priceCheckHotkey: string;
  debugMode: boolean;
  debugCaptureBorder: boolean;
  debugShowRawOcr: boolean;
  debugShowDiagnostics: boolean;
  excludeOverlayFromCapture: boolean;
  usePaddleOcr: boolean;
  ingameNotifications: boolean;
  adaptiveWfmStatus: boolean;
  autoSyncTrades: boolean;
  smaPriceOffset: number;
  smaPrettyRounding: boolean;
  autoBumpEnabled: boolean;
  autoBumpMode: "undercut" | "sma" | string;
  autoBumpRaiseToNext: boolean;
  relicRewardOverlay: boolean;
  hideToTray: boolean;
  startWithWindows: boolean;
  afkCheckEnabled: boolean;
  afkTimeoutMinutes: number;
  dndMode: boolean;
  theme: string;
  customThemeBg: string;
  customThemeAccent: string;
  manualWfmStatus: string;
}

export interface UpdateCheckResult {
  currentVersion: string;
  latestVersion: string;
  updateAvailable: boolean;
  configured: boolean;
  repo: string;
  releaseUrl: string;
  releaseNotes: string;
  assetName?: string | null;
  assetUrl?: string | null;
  assetSizeBytes?: number | null;
}

export interface RelicRewardCard {
  slug: string;
  name: string;
  smaPlatinum?: number | null;
  avgPlatinum?: number | null;
  ducats?: number | null;
  vaulted?: boolean | null;
  thumb?: string | null;
  isForma: boolean;
  isBest: boolean;
  isBestDucats: boolean;
  loading: boolean;
}

export interface RelicOverlayPayload {
  rewards: RelicRewardCard[];
  isTest: boolean;
  elapsedMs: number;
}

export interface PaddleOcrStatus {
  installed: boolean;
  downloading: boolean;
  modelsDir: string;
}

export interface GamePresenceState {
  state: "unknown" | "hub" | "mission";
  locationLabel: string;
  wfmStatus?: "ingame" | "online" | "invisible" | string | null;
  wsConnected: boolean;
  eeLogFound: boolean;
  isAfk: boolean;
  lastUpdated?: string | null;
  lastError?: string | null;
}

export interface IngameWhisperEvent {
  id: string;
  sender: string;
  message: string;
  timestamp: string;
}

export interface PixelRect {
  x: number;
  y: number;
  w: number;
  h: number;
}

export interface DetectedModBox {
  descBox: PixelRect;
  capacityBox: PixelRect;
  isRivenBorder: boolean;
  confidence: number;
}

export interface DebugBorderPayload {
  width: number;
  height: number;
  cursorX: number;
  cursorY: number;
  detectedBox?: DetectedModBox | null;
  cardCenterX?: number | null;
  footerRect?: PixelRect | null;
  ocrPassUsed: string;
}

export interface OcrConfig {
  scaleX: number;
  scaleY: number;
  sdfLumMin: number;
  sdfLumMax: number;
  engineName: string;
  debugCaptureBorder: boolean;
  customTessdataDir?: string | null;
  hasCustomTraineddata: boolean;
  fonts: WarframeFontSpec[];
}


export interface LichWeapon {
  id: string;
  urlName: string;
  itemName: string;
  icon?: string | null;
  thumb?: string | null;
}

export interface SearchLichAuctionsQuery {
  auctionType: "lich" | "sister";
  weaponUrlName?: string | null;
  element?: string | null;
  damageMin?: number | null;
  havingEphemera?: boolean | null;
  buyoutPolicy?: string | null;
  sortBy?: string | null;
}

export interface WfmChatUser {
  id: string;
  ingameName: string;
  status?: string | null;
  avatar?: string | null;
  lastSeen?: string | null;
}

export interface WfmChatMessage {
  id: string;
  chatId?: string | null;
  messageFrom: string;
  message: string;
  sendDate?: string | null;
  rawMessage?: string | null;
}

export interface WfmChat {
  id: string;
  chatWith: WfmChatUser[];
  unreadCount: number;
  lastUpdate?: string | null;
  chatName?: string | null;
  messages: WfmChatMessage[];
}

export interface WfmDmUpdatePayload {
  chats: WfmChat[];
  totalUnread: number;
  incomingSender?: string | null;
  incomingPreview?: string | null;
}

export interface DmHistoryEntry {
  nickname: string;
  source: "wfm" | "ingame" | string;
  lastUpdated: string;
  isFavorite: boolean;
}
