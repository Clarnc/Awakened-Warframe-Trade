import { Bell, Copy, Layers, ScanLine, X } from "lucide-react";
import { useOverlayController } from "../controllers/useOverlayController";
import { OverlayDebugStrip } from "./overlay/OverlayDebugStrip";
import { OverlayItemPanel } from "./overlay/OverlayItemPanel";
import { OverlayRivenPanel } from "./overlay/OverlayRivenPanel";
import { OverlayUntradablePanel } from "./overlay/OverlayUntradablePanel";

export function OverlayView() {
  const c = useOverlayController();

  return (
    <div className="overlay-shell" style={{ overflowY: "auto" }}>
      <div className="topbar">
        <div
          data-tauri-drag-region
          style={{ display: "flex", alignItems: "center", gap: 8, flex: 1, cursor: "grab" }}
        >
          <Layers size={15} color="#d9b566" />
          <strong style={{ fontSize: 13, color: "#d9b566" }}>AWT Overlay</strong>
          {c.payload && c.debugMode && c.debugShowDiagnostics && (
            <span className="muted" style={{ fontSize: 11 }}>
              {c.payload.elapsedMs}ms
            </span>
          )}
        </div>
        <div style={{ display: "flex", gap: 6 }}>
          <button
            type="button"
            className="btn"
            style={{ padding: "3px 8px", fontSize: 11 }}
            onClick={c.handleScanNow}
            disabled={c.loading}
            title={`Scan hovered mod/item (${c.hotkeyLabel})`}
          >
            <ScanLine size={12} /> {c.loading ? "..." : c.hotkeyLabel}
          </button>
          <button
            type="button"
            className="btn"
            style={{ padding: "3px 7px" }}
            onMouseDown={(e) => e.stopPropagation()}
            onClick={c.handleClose}
            title="Close overlay (Esc)"
          >
            <X size={13} />
          </button>
        </div>
      </div>

      {c.recentWhisper && (
        <div
          className="order-row"
          style={{
            padding: "6px 8px",
            fontSize: 12,
            borderColor: "rgba(56, 189, 248, 0.5)",
            background: "rgba(56, 189, 248, 0.1)",
          }}
        >
          <span style={{ display: "inline-flex", alignItems: "center", gap: 6, color: "#7dd3fc" }}>
            <Bell size={12} /> <strong>{c.recentWhisper.sender}</strong> whispered you
          </span>
          <div style={{ display: "flex", gap: 4 }}>
            <button
              type="button"
              className="btn"
              style={{ padding: "2px 6px", fontSize: 11 }}
              onClick={() => c.copyWhisperReply(c.recentWhisper!)}
            >
              <Copy size={11} /> {c.copiedId === c.recentWhisper.id ? "✓" : "/w"}
            </button>
            <button
              type="button"
              style={{
                background: "none",
                border: "none",
                color: "var(--text-muted)",
                cursor: "pointer",
              }}
              onClick={c.dismissWhisper}
            >
              <X size={12} />
            </button>
          </div>
        </div>
      )}

      {!c.payload ? (
        <p className="muted" style={{ fontSize: 12 }}>
          Hover over any Mod, Riven, or Relic reward in Warframe and press{" "}
          <strong>{c.hotkeyLabel}</strong> to price-check instantly. Press <strong>Esc</strong> to
          hide.
        </p>
      ) : (
        <>
          {c.isRivenMode ? (
            <OverlayRivenPanel
              payload={c.payload}
              rivenWeapons={c.rivenWeapons}
              weaponMap={c.weaponMap}
              attrMap={c.attrMap}
              activeWeaponKind={c.activeWeaponKind}
              rivenWeaponSlug={c.rivenWeaponSlug}
              rivenNameInput={c.rivenNameInput}
              rivenRank={c.rivenRank}
              rivenStats={c.rivenStats}
              statGrades={c.statGrades}
              hasActiveValueFilter={c.hasActiveValueFilter}
              rivenStatusFilter={c.rivenStatusFilter}
              rivenPolicy={c.rivenPolicy}
              valueTolerancePct={c.valueTolerancePct}
              searchingRivens={c.searchingRivens}
              rivenAuctions={c.rivenAuctions}
              filteredRivenAuctions={c.filteredRivenAuctions}
              copiedId={c.copiedId}
              authIngameName={c.authUser?.ingameName}
              onChangeRank={c.setRivenRank}
              onChangeWeapon={c.onChangeWeapon}
              onChangeName={c.setRivenNameInput}
              onDecodeName={c.handleDecodeFromName}
              onSendToCreateAuction={c.handleSendToCreateAuction}
              onToggleStat={c.handleToggleRivenStat}
              onUpdateStatValue={c.handleUpdateStatValue}
              onZeroAllValues={c.handleZeroAllValues}
              onChangeStatusFilter={c.setRivenStatusFilter}
              onChangePolicy={c.onChangePolicy}
              onChangeTolerance={c.setValueTolerancePct}
              onSearch={c.onSearchRivens}
              onCopyRivenWhisper={c.copyRivenWhisper}
              onWhisperRivenOnWfm={c.whisperRivenOnWfm}
            />
          ) : c.payload.untradableName ? (
            <OverlayUntradablePanel payload={c.payload} />
          ) : !c.selectedItem ? (
            <p className="muted" style={{ fontSize: 12 }}>
              No Warframe.market item matched the hovered card. Make sure the card is expanded under
              your cursor before pressing <strong>{c.hotkeyLabel}</strong>.
            </p>
          ) : (
            <OverlayItemPanel
              payload={c.payload}
              selectedItem={c.selectedItem}
              relatedItems={c.relatedItems}
              topOrders={c.topOrders}
              salesSummary={c.salesSummary}
              maxRankOnly={c.maxRankOnly}
              loading={c.loading}
              copiedId={c.copiedId}
              authIngameName={c.authUser?.ingameName}
              onToggleMaxRank={c.handleToggleMaxRank}
              onCreateOffer={c.handleSendItemToCreateOrder}
              onCopyWhisper={c.copyWhisper}
              onWhisperOnWfm={c.whisperOnWfm}
              onSelectMatch={c.handleSelectMatch}
            />
          )}

          <OverlayDebugStrip
            payload={c.payload}
            debugMode={c.debugMode}
            debugShowRawOcr={c.debugShowRawOcr}
            debugShowDiagnostics={c.debugShowDiagnostics}
            isRivenMode={c.isRivenMode}
            selectedItem={c.selectedItem}
            activeWeaponKind={c.activeWeaponKind}
            rivenRank={c.rivenRank}
            posCount={c.posCount}
            negCount={c.negCount}
            showRawOcr={c.showRawOcr}
            copiedId={c.copiedId}
            onToggleRawOcr={() => c.setShowRawOcr((v) => !v)}
            onCopyBugSnapshot={c.copyBugSnapshot}
          />
        </>
      )}
    </div>
  );
}
