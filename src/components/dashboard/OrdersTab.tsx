import { FormEvent } from "react";
import {
  Activity,
  Check,
  CheckCircle2,
  Eye,
  EyeOff,
  Pencil,
  RefreshCw,
  Trash2,
  TrendingDown,
  X,
} from "lucide-react";
import { CreateOrderCard } from "./orders/CreateOrderCard";
import {
  AppSettings,
  AuthUser,
  BulkUpdateOrdersResult,
  BulkUpdateProgress,
  CachedItem,
  MarketOrder,
  OrderPricingMode,
  itemThumbUrl,
} from "../../types/models";

interface OrdersTabProps {
  inTauri: boolean;
  authUser: AuthUser;
  appSettings: AppSettings;
  myOrders: MarketOrder[];
  loadingMyOrders: boolean;
  offerQuery: string;
  offerMatches: CachedItem[];
  offerItem: CachedItem | null;
  offerType: "sell" | "buy";
  offerPlatinum: string;
  offerQuantity: string;
  offerRank: string;
  creatingOrder: boolean;
  autoPricingMode: "undercut" | "sma" | null;
  autoPriceNote: string | null;
  editAutoPricing: "undercut" | "sma" | null;
  editingOrderId: string | null;
  editPlatinum: string;
  editQuantity: string;
  editRank: string;
  editVisible: boolean;
  savingOrderId: string | null;
  rowFeedback: Record<string, string>;
  bulkVisBusy: "hide" | "show" | null;
  bulkUpdatingMode: OrderPricingMode | null;
  bulkProgress: BulkUpdateProgress | null;
  bulkSummary: BulkUpdateOrdersResult | null;
  onRefreshOrders: () => void;
  onOfferQueryChange: (value: string) => void;
  onSelectOfferItem: (item: CachedItem) => void;
  onOfferTypeChange: (value: "sell" | "buy") => void;
  onOfferPlatinumChange: (value: string) => void;
  onOfferQuantityChange: (value: string) => void;
  onOfferRankChange: (value: string) => void;
  onCreateOrder: (e: FormEvent) => void;
  onAutoPriceNewOrder: (mode: "undercut" | "sma") => void;
  onChangeSmaOffset: (offset: number) => void;
  onSetAllOrdersVisibility: (visible: boolean) => void;
  onUpdateAllOrders: (mode: OrderPricingMode) => void;
  onDismissBulkSummary: () => void;
  onInspectOrderItem: (item: CachedItem) => void;
  onMarkOrderSold: (order: MarketOrder) => void;
  onUpdateSingleOrder: (order: MarketOrder, mode: OrderPricingMode) => void;
  onToggleOrderVisibility: (order: MarketOrder) => void;
  onStartEditOrder: (order: MarketOrder) => void;
  onCancelEditOrder: () => void;
  onEditPlatinumChange: (value: string) => void;
  onEditQuantityChange: (value: string) => void;
  onEditRankChange: (value: string) => void;
  onToggleEditVisible: () => void;
  onAutoPriceEditOrder: (order: MarketOrder, mode: "undercut" | "sma") => void;
  onSaveOrderEdit: (e: FormEvent, order: MarketOrder) => void;
  onDeleteOrder: (orderId: string) => void;
}

export function OrdersTab({
  inTauri,
  authUser,
  appSettings,
  myOrders,
  loadingMyOrders,
  offerQuery,
  offerMatches,
  offerItem,
  offerType,
  offerPlatinum,
  offerQuantity,
  offerRank,
  creatingOrder,
  autoPricingMode,
  autoPriceNote,
  editAutoPricing,
  editingOrderId,
  editPlatinum,
  editQuantity,
  editRank,
  editVisible,
  savingOrderId,
  rowFeedback,
  bulkVisBusy,
  bulkUpdatingMode,
  bulkProgress,
  bulkSummary,
  onRefreshOrders,
  onOfferQueryChange,
  onSelectOfferItem,
  onOfferTypeChange,
  onOfferPlatinumChange,
  onOfferQuantityChange,
  onOfferRankChange,
  onCreateOrder,
  onAutoPriceNewOrder,
  onChangeSmaOffset,
  onSetAllOrdersVisibility,
  onUpdateAllOrders,
  onDismissBulkSummary,
  onInspectOrderItem,
  onMarkOrderSold,
  onUpdateSingleOrder,
  onToggleOrderVisibility,
  onStartEditOrder,
  onCancelEditOrder,
  onEditPlatinumChange,
  onEditQuantityChange,
  onEditRankChange,
  onToggleEditVisible,
  onAutoPriceEditOrder,
  onSaveOrderEdit,
  onDeleteOrder,
}: OrdersTabProps) {
  const smaOffsetSuffix =
    appSettings.smaPriceOffset !== 0
      ? ` (${appSettings.smaPriceOffset > 0 ? "+" : ""}${appSettings.smaPriceOffset}p)`
      : "";

  return (
    <>
      <div className="topbar">
        <div>
          <h1>My Warframe.market Orders</h1>
          <p className="muted">
            Signed in as <strong>{authUser.ingameName}</strong>
            {authUser.reputation != null ? ` • Rep ${authUser.reputation}` : ""}
          </p>
        </div>
        <button className="btn" disabled={loadingMyOrders} onClick={onRefreshOrders}>
          <RefreshCw size={15} /> Refresh Orders
        </button>
      </div>

      <CreateOrderCard
        inTauri={inTauri}
        appSettings={appSettings}
        offerQuery={offerQuery}
        offerMatches={offerMatches}
        offerItem={offerItem}
        offerType={offerType}
        offerPlatinum={offerPlatinum}
        offerQuantity={offerQuantity}
        offerRank={offerRank}
        creatingOrder={creatingOrder}
        autoPricingMode={autoPricingMode}
        autoPriceNote={autoPriceNote}
        smaOffsetSuffix={smaOffsetSuffix}
        onOfferQueryChange={onOfferQueryChange}
        onSelectOfferItem={onSelectOfferItem}
        onOfferTypeChange={onOfferTypeChange}
        onOfferPlatinumChange={onOfferPlatinumChange}
        onOfferQuantityChange={onOfferQuantityChange}
        onOfferRankChange={onOfferRankChange}
        onCreateOrder={onCreateOrder}
        onAutoPriceNewOrder={onAutoPriceNewOrder}
        onChangeSmaOffset={onChangeSmaOffset}
      />

      <div className="card">
        <div
          style={{
            display: "flex",
            alignItems: "center",
            justifyContent: "space-between",
            gap: 10,
            flexWrap: "wrap",
            marginBottom: 10,
          }}
        >
          <strong style={{ fontSize: 14 }}>Active Orders ({myOrders.length})</strong>
          {myOrders.length > 0 && (
            <div style={{ display: "flex", gap: 6, flexWrap: "wrap", alignItems: "center" }}>
              <button
                type="button"
                className="btn"
                style={{ padding: "5px 10px", fontSize: 12 }}
                disabled={bulkVisBusy !== null || bulkUpdatingMode !== null || loadingMyOrders}
                onClick={() => onSetAllOrdersVisibility(false)}
                title="Hide all active orders on Warframe.market"
              >
                <EyeOff size={13} />
                {bulkVisBusy === "hide" ? "Hiding..." : "Hide All"}
              </button>
              <button
                type="button"
                className="btn"
                style={{ padding: "5px 10px", fontSize: 12 }}
                disabled={bulkVisBusy !== null || bulkUpdatingMode !== null || loadingMyOrders}
                onClick={() => onSetAllOrdersVisibility(true)}
                title="Make all active orders visible on Warframe.market"
              >
                <Eye size={13} />
                {bulkVisBusy === "show" ? "Showing..." : "Show All"}
              </button>
              <button
                type="button"
                className="btn"
                style={{ padding: "5px 10px", fontSize: 12 }}
                disabled={bulkVisBusy !== null || bulkUpdatingMode !== null || loadingMyOrders}
                onClick={() => onUpdateAllOrders("bump")}
                title="Refresh all visible orders at their current prices so they rank higher by recency"
              >
                <RefreshCw size={13} />
                {bulkUpdatingMode === "bump"
                  ? bulkProgress
                    ? `Updating ${bulkProgress.current}/${bulkProgress.total}...`
                    : "Updating..."
                  : "Update All"}
              </button>
              <button
                type="button"
                className="btn btn-primary"
                style={{ padding: "5px 10px", fontSize: 12 }}
                disabled={bulkVisBusy !== null || bulkUpdatingMode !== null || loadingMyOrders}
                onClick={() => onUpdateAllOrders("undercut")}
                title="Match the exact price of anyone who undercut/outbid your visible orders; otherwise refresh at your current price to rank higher"
              >
                <TrendingDown size={13} />
                {bulkUpdatingMode === "undercut"
                  ? bulkProgress
                    ? `Matching ${bulkProgress.current}/${bulkProgress.total}...`
                    : "Matching..."
                  : "Update All (Undercut)"}
              </button>
              <button
                type="button"
                className="btn"
                style={{
                  padding: "5px 10px",
                  fontSize: 12,
                  color: "#38bdf8",
                  borderColor: "rgba(56, 189, 248, 0.45)",
                }}
                disabled={bulkVisBusy !== null || bulkUpdatingMode !== null || loadingMyOrders}
                onClick={() => onUpdateAllOrders("sma")}
                title={`Set all visible orders to Warframe.market's closed-trade SMA${smaOffsetSuffix}`}
              >
                <Activity size={13} />
                {bulkUpdatingMode === "sma"
                  ? bulkProgress
                    ? `SMA ${bulkProgress.current}/${bulkProgress.total}...`
                    : "Updating SMA..."
                  : `Update All (SMA${
                      appSettings.smaPriceOffset !== 0
                        ? ` ${appSettings.smaPriceOffset > 0 ? "+" : ""}${appSettings.smaPriceOffset}p`
                        : ""
                    })`}
              </button>
            </div>
          )}
        </div>

        {bulkUpdatingMode !== null && bulkProgress && (
          <div
            className="order-row"
            style={{
              marginBottom: 10,
              padding: "7px 10px",
              fontSize: 12,
              borderColor: "rgba(56, 189, 248, 0.4)",
              background: "rgba(56, 189, 248, 0.08)",
            }}
          >
            <span>
              {bulkUpdatingMode === "undercut"
                ? "Checking live prices & updating"
                : bulkUpdatingMode === "sma"
                  ? "Fetching SMA stats & pricing"
                  : "Refreshing offer position"}{" "}
              <strong>
                {bulkProgress.current}/{bulkProgress.total}
              </strong>
              : {bulkProgress.itemName}
            </span>
          </div>
        )}

        {bulkSummary && bulkUpdatingMode === null && (
          <div
            className="order-row"
            style={{
              marginBottom: 10,
              padding: "8px 10px",
              fontSize: 12,
              flexDirection: "column",
              alignItems: "stretch",
              gap: 6,
              borderColor:
                bulkSummary.failedCount > 0
                  ? "rgba(251, 191, 36, 0.45)"
                  : "rgba(52, 211, 153, 0.45)",
              background:
                bulkSummary.failedCount > 0
                  ? "rgba(251, 191, 36, 0.08)"
                  : "rgba(52, 211, 153, 0.08)",
            }}
          >
            <div
              style={{
                display: "flex",
                alignItems: "center",
                justifyContent: "space-between",
                gap: 8,
              }}
            >
              <span>
                Updated{" "}
                <strong>
                  {bulkSummary.updatedCount}/{bulkSummary.totalVisible}
                </strong>{" "}
                visible orders
                {bulkSummary.matchedCount > 0 ? ` • ${bulkSummary.matchedCount} matched undercut` : ""}
                {bulkSummary.bumpedCount > 0 ? ` • ${bulkSummary.bumpedCount} refreshed` : ""}
                {bulkSummary.failedCount > 0 ? ` • ${bulkSummary.failedCount} failed` : ""}
              </span>
              <button
                type="button"
                onClick={onDismissBulkSummary}
                style={{
                  background: "none",
                  border: "none",
                  color: "var(--text-muted)",
                  cursor: "pointer",
                  padding: 2,
                }}
                title="Dismiss summary"
              >
                <X size={13} />
              </button>
            </div>
            {bulkSummary.changes.some((c) => c.status === "matched") && (
              <div style={{ display: "flex", flexWrap: "wrap", gap: 6 }}>
                {bulkSummary.changes
                  .filter((c) => c.status === "matched")
                  .map((c) => (
                    <span key={c.orderId} className="badge ok" style={{ fontSize: 11 }}>
                      {c.itemName}: {c.oldPlatinum}p → {c.newPlatinum}p
                    </span>
                  ))}
              </div>
            )}
          </div>
        )}

        {loadingMyOrders ? (
          <p className="muted">Loading your orders...</p>
        ) : myOrders.length === 0 ? (
          <p className="muted">You have no active orders on Warframe.market.</p>
        ) : (
          <div style={{ display: "flex", flexDirection: "column", gap: 8 }}>
            {myOrders.map((order) => {
              const thumb = itemThumbUrl(order.item?.thumb);
              const displayName = order.item?.name ?? order.itemId ?? order.id;
              const isEditing = editingOrderId === order.id;
              const isSaving = savingOrderId === order.id;
              const supportsRank = order.rank != null || order.item?.maxRank != null;
              return (
                <div
                  className="order-row"
                  key={order.id}
                  style={{
                    flexDirection: "column",
                    alignItems: "stretch",
                    gap: isEditing ? 10 : 0,
                    opacity: order.visible === false && !isEditing ? 0.65 : 1,
                  }}
                >
                  <div
                    style={{
                      display: "flex",
                      alignItems: "center",
                      justifyContent: "space-between",
                      gap: 10,
                    }}
                  >
                    <div style={{ display: "flex", alignItems: "center", gap: 10 }}>
                      <span className={`badge ${order.orderType === "sell" ? "ok" : "warn"}`}>
                        {order.orderType.toUpperCase()}
                      </span>
                      {thumb && (
                        <img
                          src={thumb}
                          alt=""
                          width={28}
                          height={28}
                          style={{ objectFit: "contain", borderRadius: 4 }}
                        />
                      )}
                      <div>
                        <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
                          {order.item ? (
                            <button
                              type="button"
                              onClick={() => onInspectOrderItem(order.item!)}
                              style={{
                                background: "none",
                                border: "none",
                                color: "var(--text-primary)",
                                fontWeight: 600,
                                cursor: "pointer",
                                padding: 0,
                                fontSize: 13,
                              }}
                              title="Check live market prices"
                            >
                              {displayName}
                            </button>
                          ) : (
                            <strong>{displayName}</strong>
                          )}
                          {order.visible === false && <span className="badge">Hidden</span>}
                        </div>
                        <span className="muted">
                          Qty {order.quantity}
                          {order.rank != null ? ` • R${order.rank}` : ""}
                          {order.subtype ? ` • ${order.subtype}` : ""}
                        </span>
                      </div>
                    </div>
                    <div
                      style={{
                        display: "flex",
                        alignItems: "center",
                        gap: 6,
                        flexWrap: "wrap",
                        justifyContent: "flex-end",
                      }}
                    >
                      {rowFeedback[order.id] && (
                        <span className="badge ok" style={{ fontSize: 11 }}>
                          {rowFeedback[order.id]}
                        </span>
                      )}
                      <span className="plat" style={{ marginRight: 2 }}>
                        {order.platinum}p
                      </span>
                      <button
                        type="button"
                        className="btn"
                        style={{
                          padding: "4px 8px",
                          fontSize: 11,
                          color: order.orderType === "sell" ? "#34d399" : "#38bdf8",
                          borderColor:
                            order.orderType === "sell"
                              ? "rgba(52, 211, 153, 0.4)"
                              : "rgba(56, 189, 248, 0.4)",
                        }}
                        disabled={isSaving || bulkUpdatingMode !== null}
                        onClick={() => onMarkOrderSold(order)}
                        title={
                          order.orderType === "sell"
                            ? "Mark 1 piece as sold on Warframe.market and log to Trade History"
                            : "Mark 1 piece as bought on Warframe.market and log to Trade History"
                        }
                      >
                        <CheckCircle2 size={13} />
                        {order.orderType === "sell" ? "Sold -1" : "Bought -1"}
                      </button>
                      <button
                        type="button"
                        className="btn"
                        style={{ padding: "4px 8px" }}
                        disabled={isSaving || bulkUpdatingMode !== null}
                        onClick={() => onUpdateSingleOrder(order, "bump")}
                        title="Update (refresh) this order at its current price to bump its position"
                      >
                        <RefreshCw size={13} />
                      </button>
                      <button
                        type="button"
                        className="btn"
                        style={{ padding: "4px 8px" }}
                        disabled={isSaving || bulkUpdatingMode !== null}
                        onClick={() => onUpdateSingleOrder(order, "undercut")}
                        title="Match the lowest competing undercut (or bump if already cheapest)"
                      >
                        <TrendingDown size={13} />
                      </button>
                      <button
                        type="button"
                        className="btn"
                        style={{
                          padding: "4px 8px",
                          color: "#38bdf8",
                          borderColor: "rgba(56, 189, 248, 0.4)",
                        }}
                        disabled={isSaving || bulkUpdatingMode !== null}
                        onClick={() => onUpdateSingleOrder(order, "sma")}
                        title={`Set price using Warframe.market SMA${smaOffsetSuffix}`}
                      >
                        <Activity size={13} />
                      </button>
                      <button
                        type="button"
                        className="btn"
                        style={{ padding: "4px 8px" }}
                        disabled={isSaving}
                        onClick={() => onToggleOrderVisibility(order)}
                        title={
                          order.visible === false
                            ? "Show order on Warframe.market"
                            : "Hide order on Warframe.market"
                        }
                      >
                        {order.visible === false ? <EyeOff size={13} /> : <Eye size={13} />}
                      </button>
                      <button
                        type="button"
                        className={`btn ${isEditing ? "btn-primary" : ""}`}
                        style={{ padding: "4px 8px" }}
                        disabled={isSaving}
                        onClick={() =>
                          isEditing ? onCancelEditOrder() : onStartEditOrder(order)
                        }
                        title="Edit order"
                      >
                        <Pencil size={13} />
                      </button>
                      <button
                        type="button"
                        className="btn"
                        style={{ padding: "4px 8px" }}
                        disabled={isSaving}
                        onClick={() => onDeleteOrder(order.id)}
                        title="Delete order"
                      >
                        <Trash2 size={13} />
                      </button>
                    </div>
                  </div>

                  {isEditing && (
                    <form
                      onSubmit={(e) => onSaveOrderEdit(e, order)}
                      style={{
                        display: "flex",
                        alignItems: "flex-end",
                        gap: 8,
                        flexWrap: "wrap",
                        paddingTop: 8,
                        borderTop: "1px solid var(--border)",
                      }}
                    >
                      <div className="field" style={{ width: 92 }}>
                        <label style={{ fontSize: 11 }}>Platinum</label>
                        <input
                          className="input"
                          type="number"
                          min={1}
                          required
                          value={editPlatinum}
                          onChange={(e) => onEditPlatinumChange(e.target.value)}
                          style={{ padding: "5px 8px", fontSize: 12 }}
                        />
                      </div>
                      <div style={{ display: "flex", gap: 4 }}>
                        <button
                          type="button"
                          className="btn"
                          style={{ padding: "5px 8px", fontSize: 11 }}
                          disabled={isSaving || editAutoPricing !== null || !order.item}
                          onClick={() => onAutoPriceEditOrder(order, "undercut")}
                          title="Fill platinum with competing undercut price"
                        >
                          <TrendingDown size={12} />
                          {editAutoPricing === "undercut" ? "..." : "Undercut"}
                        </button>
                        <button
                          type="button"
                          className="btn"
                          style={{
                            padding: "5px 8px",
                            fontSize: 11,
                            color: "#38bdf8",
                            borderColor: "rgba(56, 189, 248, 0.4)",
                          }}
                          disabled={isSaving || editAutoPricing !== null || !order.item}
                          onClick={() => onAutoPriceEditOrder(order, "sma")}
                          title="Fill platinum with SMA price (+ adjustment)"
                        >
                          <Activity size={12} />
                          {editAutoPricing === "sma" ? "..." : "SMA"}
                        </button>
                      </div>
                      <div className="field" style={{ width: 76 }}>
                        <label style={{ fontSize: 11 }}>Qty</label>
                        <input
                          className="input"
                          type="number"
                          min={1}
                          required
                          value={editQuantity}
                          onChange={(e) => onEditQuantityChange(e.target.value)}
                          style={{ padding: "5px 8px", fontSize: 12 }}
                        />
                      </div>
                      {supportsRank && (
                        <div className="field" style={{ width: 76 }}>
                          <label style={{ fontSize: 11 }}>Rank</label>
                          <input
                            className="input"
                            type="number"
                            min={0}
                            max={order.item?.maxRank ?? undefined}
                            value={editRank}
                            onChange={(e) => onEditRankChange(e.target.value)}
                            style={{ padding: "5px 8px", fontSize: 12 }}
                          />
                        </div>
                      )}
                      <button
                        type="button"
                        className={`btn ${editVisible ? "" : "btn-warn"}`}
                        style={{ padding: "5px 10px", fontSize: 12 }}
                        onClick={onToggleEditVisible}
                      >
                        {editVisible ? <Eye size={13} /> : <EyeOff size={13} />}
                        {editVisible ? "Visible" : "Hidden"}
                      </button>
                      <div style={{ display: "flex", gap: 6, marginLeft: "auto" }}>
                        <button
                          type="submit"
                          className="btn btn-primary"
                          style={{ padding: "5px 11px", fontSize: 12 }}
                          disabled={isSaving}
                        >
                          <Check size={13} /> {isSaving ? "Saving..." : "Save"}
                        </button>
                        <button
                          type="button"
                          className="btn"
                          style={{ padding: "5px 9px", fontSize: 12 }}
                          disabled={isSaving}
                          onClick={onCancelEditOrder}
                        >
                          <X size={13} /> Cancel
                        </button>
                      </div>
                    </form>
                  )}
                </div>
              );
            })}
          </div>
        )}
      </div>
    </>
  );
}
