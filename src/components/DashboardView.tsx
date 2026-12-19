import { MessageSquare, X } from "lucide-react";
import { useDashboardController } from "../controllers/useDashboardController";
import { AuctionsTab } from "./AuctionsTab";
import { MessagesTab } from "./dashboard/MessagesTab";
import { MyAuctionsSection } from "./dashboard/MyAuctionsSection";
import { OrdersTab } from "./dashboard/OrdersTab";
import { SearchTab } from "./dashboard/SearchTab";
import { SettingsTab } from "./dashboard/SettingsTab";
import { Sidebar } from "./dashboard/Sidebar";
import { SignInCard } from "./dashboard/SignInCard";
import { TradeHistoryTab } from "./dashboard/TradeHistoryTab";
import { UpdateBanner } from "./dashboard/UpdateBanner";
import { WhisperToastStack } from "./dashboard/WhisperToastStack";

export function DashboardView() {
  const c = useDashboardController();

  return (
    <div className="layout">
      <Sidebar
        inTauri={c.inTauri}
        tab={c.tab}
        appSettings={c.appSettings}
        authUser={c.authUser}
        gamePresence={c.gamePresence}
        wfmUnreadCount={c.authUser ? c.wfmUnreadCount : 0}
        onSelectTab={c.setTab}
        onToggleNotifications={c.toggleNotifications}
        onToggleAfk={c.toggleAfk}
        onToggleDnd={c.toggleDnd}
        onHideToTray={c.hideToTray}
        onChangeManualWfmStatus={c.changeManualWfmStatus}
        onSignOut={c.handleSignOut}
      />

      <main className="main-content">
        {!c.inTauri && (
          <div className="error-box">
            Running in browser preview mode. Launch the desktop app to enable live Warframe.market
            API, local cache, and overlay features.
          </div>
        )}

        {c.updateInfo?.updateAvailable && !c.updateDismissed && (
          <UpdateBanner
            updateInfo={c.updateInfo}
            installing={c.installingUpdate}
            onInstall={c.handleInstallUpdate}
            onOpenRelease={c.handleOpenReleasePage}
            onDismiss={c.dismissUpdate}
          />
        )}

        {c.error && (
          <div
            className="error-box"
            style={{
              display: "flex",
              alignItems: "flex-start",
              justifyContent: "space-between",
              gap: 10,
              wordBreak: "break-word",
            }}
          >
            <span>{c.error}</span>
            <button
              type="button"
              onClick={() => c.setError(null)}
              title="Dismiss error"
              style={{
                background: "none",
                border: "none",
                color: "inherit",
                cursor: "pointer",
                padding: 2,
                flexShrink: 0,
              }}
            >
              <X size={14} />
            </button>
          </div>
        )}

        {c.tab === "search" && (
          <SearchTab
            inTauri={c.inTauri}
            syncing={c.syncing}
            query={c.query}
            results={c.results}
            selectedItem={c.selectedItem}
            topOrders={c.topOrders}
            salesSummary={c.salesSummary}
            maxRankOnly={c.maxRankOnly}
            orderLimit={c.orderLimit}
            loadingOrders={c.loadingOrders}
            copiedId={c.copiedId}
            authIngameName={c.authUser?.ingameName}
            onSync={c.handleSync}
            onQueryChange={c.setQuery}
            onSelectItem={c.handleSelectItem}
            onToggleMaxRank={c.handleToggleMaxRank}
            onChangeOrderLimit={c.handleChangeOrderLimit}
            onCreateOffer={c.handleCreateOfferForSelected}
            onCopyWhisper={c.copyWhisper}
            onWhisperOnWfm={c.openWfmWhisper}
          />
        )}

        {c.tab === "orders" &&
          (!c.authUser ? (
            <SignInCard
              inTauri={c.inTauri}
              email={c.email}
              password={c.password}
              signingIn={c.signingIn}
              onEmailChange={c.setEmail}
              onPasswordChange={c.setPassword}
              onSubmitCredentials={c.handleSignIn}
              onSignInViaWebview={c.handleWebviewSignIn}
            />
          ) : (
            <>
              <div style={{ display: "flex", gap: 8 }}>
                <button
                  type="button"
                  className={`btn ${c.ordersSubTab === "orders" ? "btn-primary" : ""}`}
                  onClick={() => c.setOrdersSubTab("orders")}
                >
                  My Orders ({c.myOrders.length})
                </button>
                <button
                  type="button"
                  className={`btn ${c.ordersSubTab === "auctions" ? "btn-primary" : ""}`}
                  onClick={() => c.setOrdersSubTab("auctions")}
                >
                  My Auctions
                </button>
              </div>

              {c.ordersSubTab === "orders" ? (
                <OrdersTab
                  inTauri={c.inTauri}
                  authUser={c.authUser}
                  appSettings={c.appSettings}
                  myOrders={c.myOrders}
                  loadingMyOrders={c.loadingMyOrders}
                  offerQuery={c.offerQuery}
                  offerMatches={c.offerMatches}
                  offerItem={c.offerItem}
                  offerType={c.offerType}
                  offerPlatinum={c.offerPlatinum}
                  offerQuantity={c.offerQuantity}
                  offerRank={c.offerRank}
                  creatingOrder={c.creatingOrder}
                  autoPricingMode={c.autoPricingMode}
                  autoPriceNote={c.autoPriceNote}
                  editAutoPricing={c.editAutoPricing}
                  editingOrderId={c.editingOrderId}
                  editPlatinum={c.editPlatinum}
                  editQuantity={c.editQuantity}
                  editRank={c.editRank}
                  editVisible={c.editVisible}
                  savingOrderId={c.savingOrderId}
                  rowFeedback={c.rowFeedback}
                  bulkVisBusy={c.bulkVisBusy}
                  bulkUpdatingMode={c.bulkUpdatingMode}
                  bulkProgress={c.bulkProgress}
                  bulkSummary={c.bulkSummary}
                  onRefreshOrders={c.loadMyOrders}
                  onOfferQueryChange={(val) => {
                    c.setOfferQuery(val);
                    c.setOfferItem(null);
                  }}
                  onSelectOfferItem={(item) => {
                    c.setOfferItem(item);
                    c.setOfferQuery(item.name);
                    c.setOfferMatches([]);
                    c.setOfferRank(item.maxRank != null ? "0" : "");
                  }}
                  onOfferTypeChange={c.setOfferType}
                  onOfferPlatinumChange={c.setOfferPlatinum}
                  onOfferQuantityChange={c.setOfferQuantity}
                  onOfferRankChange={c.setOfferRank}
                  onCreateOrder={c.handleCreateOrder}
                  onAutoPriceNewOrder={c.handleAutoPriceNewOrder}
                  onChangeSmaOffset={c.handleChangeSmaOffset}
                  onSetAllOrdersVisibility={c.handleSetAllOrdersVisibility}
                  onUpdateAllOrders={c.handleUpdateAllOrders}
                  onDismissBulkSummary={() => c.setBulkSummary(null)}
                  onInspectOrderItem={c.inspectOrderItem}
                  onMarkOrderSold={c.handleMarkOrderSold}
                  onUpdateSingleOrder={c.handleUpdateSingleOrder}
                  onToggleOrderVisibility={c.handleToggleOrderVisibility}
                  onStartEditOrder={c.startEditingOrder}
                  onCancelEditOrder={c.cancelEditingOrder}
                  onEditPlatinumChange={c.setEditPlatinum}
                  onEditQuantityChange={c.setEditQuantity}
                  onEditRankChange={c.setEditRank}
                  onToggleEditVisible={() => c.setEditVisible((v) => !v)}
                  onAutoPriceEditOrder={c.handleAutoPriceEditOrder}
                  onSaveOrderEdit={c.handleSaveOrderEdit}
                  onDeleteOrder={c.handleDeleteOrder}
                />
              ) : (
                <MyAuctionsSection
                  inTauri={c.inTauri}
                  authUser={c.authUser}
                  onError={c.setError}
                />
              )}
            </>
          ))}

        {c.tab === "auctions" && (
          <AuctionsTab
            inTauri={c.inTauri}
            authUser={c.authUser}
            prefillRiven={c.incomingRiven}
            onPrefillConsumed={c.clearIncomingRiven}
            onAuctionCreated={() => {
              c.setOrdersSubTab("auctions");
              c.setTab("orders");
            }}
            onGoToSignIn={() => c.setTab("orders")}
            onWhisperOnWfm={c.openWfmWhisper}
            onError={c.setError}
          />
        )}

        {c.tab === "messages" &&
          (!c.authUser ? (
            <SignInCard
              inTauri={c.inTauri}
              email={c.email}
              password={c.password}
              signingIn={c.signingIn}
              subtitle="Sign in to Warframe.market to view and send Direct Messages."
              onEmailChange={c.setEmail}
              onPasswordChange={c.setPassword}
              onSubmitCredentials={c.handleSignIn}
              onSignInViaWebview={c.handleWebviewSignIn}
            />
          ) : (
            <MessagesTab
              inTauri={c.inTauri}
              authUser={c.authUser}
              subTab={c.messagesSubTab}
              chats={c.wfmChats}
              selectedChatId={c.selectedChatId}
              messages={c.chatMessages}
              loadingChats={c.loadingChats}
              loadingMessages={c.loadingMessages}
              chatInput={c.chatInput}
              sendingMessage={c.sendingMessage}
              favorites={c.dmFavorites}
              dmHistory={c.dmHistory}
              deletingAllChats={c.deletingAllChats}
              confirmDeleteAllChats={c.confirmDeleteAllChats}
              copiedId={c.copiedId}
              onChangeSubTab={c.setMessagesSubTab}
              onGoToSignIn={() => c.setTab("orders")}
              onRefreshChats={c.loadWfmChats}
              onSelectChat={c.handleSelectChat}
              onDeleteChat={c.handleDeleteChat}
              onDeleteAllNonFavoriteChats={c.handleDeleteAllNonFavoriteChats}
              onToggleFavorite={c.handleToggleDmFavorite}
              onCopyWhisper={c.copyDmWhisper}
              onWhisperOnWfm={c.openWfmWhisper}
              onChatInputChange={c.setChatInput}
              onSendMessage={c.handleSendChatMessage}
            />
          ))}

        {c.tab === "history" && (
          <TradeHistoryTab
            inTauri={c.inTauri}
            loadingHistory={c.loadingHistory}
            tradeHistory={c.tradeHistory}
            filteredHistory={c.filteredTradeHistory}
            historyStats={c.historyStats}
            historyFilter={c.historyFilter}
            historySearch={c.historySearch}
            confirmClearHistory={c.confirmClearHistory}
            onRefresh={c.loadTradeHistory}
            onClearAll={c.handleClearAllHistory}
            onFilterChange={c.setHistoryFilter}
            onSearchChange={c.setHistorySearch}
            onDeleteEntry={c.handleDeleteHistoryEntry}
          />
        )}

        {c.tab === "settings" && (
          <SettingsTab
            inTauri={c.inTauri}
            appSettings={c.appSettings}
            authUser={c.authUser}
            gamePresence={c.gamePresence}
            envInfo={c.envInfo}
            paddleStatus={c.paddleStatus}
            downloadingPaddle={c.downloadingPaddle}
            recordingHotkey={c.recordingHotkey}
            copiedId={c.copiedId}
            updateInfo={c.updateInfo}
            checkingUpdate={c.checkingUpdate}
            installingUpdate={c.installingUpdate}
            onCheckForUpdates={c.handleCheckForUpdates}
            onInstallUpdate={c.handleInstallUpdate}
            onOpenReleasePage={c.handleOpenReleasePage}
            onUpdateSettings={c.setAppSettings}
            onUpdatePaddleStatus={c.setPaddleStatus}
            onSetDownloadingPaddle={c.setDownloadingPaddle}
            onSetRecordingHotkey={c.setRecordingHotkey}
            onCopyId={c.flashCopied}
            onError={c.setError}
          />
        )}
      </main>

      <WhisperToastStack
        toasts={c.whisperToasts}
        copiedId={c.copiedId}
        onDismiss={c.dismissToast}
        onCopyReply={c.copyToastReply}
      />

      {c.authUser && c.wfmUnreadCount > 0 && (
        <button
          type="button"
          className="floating-dm-circle"
          onClick={() => c.setTab("messages")}
          title={`${c.wfmUnreadCount} unread Warframe.market DM${c.wfmUnreadCount === 1 ? "" : "s"} — click to open Messages`}
        >
          <MessageSquare size={20} />
          <span className="floating-dm-count">
            {c.wfmUnreadCount > 99 ? "99+" : c.wfmUnreadCount}
          </span>
        </button>
      )}
    </div>
  );
}
