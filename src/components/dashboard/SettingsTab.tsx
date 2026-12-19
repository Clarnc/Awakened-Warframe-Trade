import { Bell, Clock, Keyboard, Minimize2, Moon, Radio, TrendingUp } from "lucide-react";
import { useSettingsController } from "../../controllers/useSettingsController";
import type {
  AppSettings,
  AuthUser,
  EnvironmentInfo,
  GamePresenceState,
  PaddleOcrStatus,
  UpdateCheckResult,
} from "../../types/models";
import { ToggleSwitch } from "../common/ToggleSwitch";
import { DebugSettingsCard } from "./settings/DebugSettingsCard";
import { ThemePickerCard } from "./settings/ThemePickerCard";
import { UpdatesCard } from "./settings/UpdatesCard";

interface SettingsTabProps {
  inTauri: boolean;
  appSettings: AppSettings;
  authUser: AuthUser | null;
  gamePresence: GamePresenceState | null;
  envInfo: EnvironmentInfo | null;
  paddleStatus: PaddleOcrStatus | null;
  downloadingPaddle: boolean;
  recordingHotkey: boolean;
  copiedId: string | null;
  updateInfo: UpdateCheckResult | null;
  checkingUpdate: boolean;
  installingUpdate: boolean;
  onCheckForUpdates: () => void;
  onInstallUpdate: () => void;
  onOpenReleasePage: () => void;
  onUpdateSettings: (s: AppSettings) => void;
  onUpdatePaddleStatus: (st: PaddleOcrStatus) => void;
  onSetDownloadingPaddle: (v: boolean) => void;
  onSetRecordingHotkey: (updater: boolean | ((v: boolean) => boolean)) => void;
  onCopyId: (id: string) => void;
  onError: (msg: string | null) => void;
}

export function SettingsTab({
  inTauri,
  appSettings,
  authUser,
  gamePresence,
  envInfo,
  paddleStatus,
  downloadingPaddle,
  recordingHotkey,
  copiedId,
  updateInfo,
  checkingUpdate,
  installingUpdate,
  onCheckForUpdates,
  onInstallUpdate,
  onOpenReleasePage,
  onUpdateSettings,
  onUpdatePaddleStatus,
  onSetDownloadingPaddle,
  onSetRecordingHotkey,
  onCopyId,
  onError,
}: SettingsTabProps) {
  const actions = useSettingsController({
    appSettings,
    envInfo,
    paddleStatus,
    gamePresence,
    onUpdateSettings,
    onUpdatePaddleStatus,
    onSetDownloadingPaddle,
    onSetRecordingHotkey,
    onCopyId,
    onError,
  });

  return (
    <div style={{ display: "flex", flexDirection: "column", gap: 16 }}>
      <ThemePickerCard
        appSettings={appSettings}
        onChangeTheme={actions.changeTheme}
        onUpdateCustomColors={actions.updateCustomThemeColors}
      />

      <UpdatesCard
        inTauri={inTauri}
        updateInfo={updateInfo}
        checking={checkingUpdate}
        installing={installingUpdate}
        onCheck={onCheckForUpdates}
        onInstall={onInstallUpdate}
        onOpenRelease={onOpenReleasePage}
      />

      <div className="card section-stack">
        <div className="section-title">
          <Keyboard size={16} color="var(--accent-primary)" />
          <h2>Price Check &amp; Overlay</h2>
        </div>

        <div className="order-row">
          <div>
            <span>Price Check Keybind</span>
            <div className="muted" style={{ fontSize: 11 }}>
              Click the shortcut box and press any modifier + key (e.g. <code>Alt+D</code>,{" "}
              <code>Ctrl+Q</code>, or <code>F2</code>). Press <code>Esc</code> to cancel.
            </div>
          </div>
          <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
            <button
              type="button"
              disabled={!inTauri}
              className={`keybind-btn ${recordingHotkey ? "recording" : ""}`}
              onClick={actions.toggleRecordHotkey}
            >
              {recordingHotkey ? "Press keys..." : appSettings.priceCheckHotkey}
            </button>
            <button
              type="button"
              className="btn"
              style={{ padding: "5px 9px", fontSize: 12 }}
              disabled={!inTauri}
              title="Re-register the OS global shortcut if Windows ever drops it"
              onClick={actions.rebindGlobalShortcut}
            >
              Re-bind
            </button>
            {appSettings.priceCheckHotkey !== "Alt+D" && (
              <button
                type="button"
                className="btn"
                style={{ padding: "5px 9px", fontSize: 12 }}
                disabled={!inTauri}
                onClick={actions.resetHotkeyToDefault}
              >
                Reset
              </button>
            )}
          </div>
        </div>

        <div className="order-row">
          <div>
            <span>Hide Overlay from Screen Capture</span>
            <div className="muted" style={{ fontSize: 11 }}>
              Hides the overlay from OBS, Discord, and screenshot tools like ShareX.
            </div>
          </div>
          <ToggleSwitch
            label="Hide Overlay from Screen Capture"
            checked={appSettings.excludeOverlayFromCapture}
            disabled={!inTauri}
            onChange={actions.toggleExcludeOverlayFromCapture}
          />
        </div>
      </div>

      <div className="card section-stack">
        <div className="section-title">
          <TrendingUp size={16} color="var(--accent-primary)" />
          <h2>Auto-Pricing &amp; Auto-Bump</h2>
        </div>

        <div className="order-row">
          <div>
            <span>Perfect Number (Pretty SMA Rounding)</span>
            <div className="muted" style={{ fontSize: 11 }}>
              Rounds SMA prices to the nearest multiple of 5 (e.g. <code>31–32p → 30p</code>,{" "}
              <code>33–34p → 35p</code>).
            </div>
          </div>
          <ToggleSwitch
            label="Perfect Number SMA Rounding"
            checked={appSettings.smaPrettyRounding}
            disabled={!inTauri}
            onChange={actions.toggleSmaPrettyRounding}
          />
        </div>

        <div className="order-row">
          <div>
            <span>Auto-Bump Active Orders</span>
            <div className="muted" style={{ fontSize: 11 }}>
              Refreshes visible Warframe.market orders every 15 minutes with rate-limit-safe pacing.
              {!authUser && " Sign in via My Orders to enable."}
            </div>
          </div>
          <div style={{ display: "flex", alignItems: "center", gap: 10 }}>
            <select
              className="select"
              style={{ padding: "4px 8px", fontSize: 12 }}
              disabled={!inTauri}
              value={appSettings.autoBumpMode === "sma" ? "sma" : "undercut"}
              onChange={(e) => actions.changeAutoBumpMode(e.target.value as "undercut" | "sma")}
            >
              <option value="undercut">Competitive (Undercut)</option>
              <option value="sma">Use SMA Price</option>
            </select>
            <ToggleSwitch
              label="Auto-Bump Active Orders"
              checked={appSettings.autoBumpEnabled}
              disabled={!inTauri}
              onChange={actions.toggleAutoBumpEnabled}
            />
          </div>
        </div>

        <div className="order-row">
          <div>
            <span>Raise Price to Next Competitor if Sole Lowest</span>
            <div className="muted" style={{ fontSize: 11 }}>
              If your sell order is alone at the lowest price, automatically raise it to match the
              next seller below.
            </div>
          </div>
          <ToggleSwitch
            label="Raise Price to Next Competitor"
            checked={appSettings.autoBumpRaiseToNext}
            disabled={!inTauri}
            onChange={actions.toggleAutoBumpRaiseToNext}
          />
        </div>
      </div>

      <div className="card section-stack">
        <div className="section-header-row">
          <div className="section-title">
            <Radio size={16} color="var(--accent-primary)" />
            <h2>In-Game Automation &amp; Tray</h2>
          </div>
          {gamePresence && (
            <span
              className={`badge ${
                gamePresence.state === "hub"
                  ? "ok"
                  : gamePresence.state === "mission"
                    ? "warn"
                    : ""
              }`}
            >
              {gamePresence.locationLabel}
            </span>
          )}
        </div>

        <div className="order-row">
          <div>
            <span style={{ display: "inline-flex", alignItems: "center", gap: 6 }}>
              <Bell size={14} color="var(--accent-primary)" /> In-Game Trade / Whisper Notifications
            </span>
            <div className="muted" style={{ fontSize: 11 }}>
              Watches <code>EE.log</code> for incoming private whispers with chime + native alert.
            </div>
          </div>
          <ToggleSwitch
            label="In-Game Trade Notifications"
            checked={appSettings.ingameNotifications}
            disabled={!inTauri}
            onChange={actions.toggleIngameNotifications}
          />
        </div>

        <div className="order-row">
          <div>
            <span style={{ display: "inline-flex", alignItems: "center", gap: 6 }}>
              <Minimize2 size={14} color="var(--accent-primary)" /> Hide to System Tray on Close
            </span>
            <div className="muted" style={{ fontSize: 11 }}>
              Minimizes to the system tray instead of exiting when clicking <strong>×</strong>.
            </div>
          </div>
          <div style={{ display: "flex", alignItems: "center", gap: 10 }}>
            <button
              type="button"
              className="btn"
              style={{ padding: "4px 9px", fontSize: 11 }}
              disabled={!inTauri}
              onClick={actions.hideToTrayNow}
            >
              Hide Now
            </button>
            <ToggleSwitch
              label="Hide to System Tray on Close"
              checked={appSettings.hideToTray}
              disabled={!inTauri}
              onChange={actions.toggleHideToTray}
            />
          </div>
        </div>

        <div className="order-row">
          <div>
            <span>Start with Windows</span>
            <div className="muted" style={{ fontSize: 11 }}>
              Launches quietly in the system tray at Windows sign-in (user-level Run entry).
            </div>
          </div>
          <ToggleSwitch
            label="Start with Windows"
            checked={appSettings.startWithWindows}
            disabled={!inTauri}
            onChange={actions.toggleStartWithWindows}
          />
        </div>

        <div className="order-row">
          <div>
            <span style={{ display: "inline-flex", alignItems: "center", gap: 6 }}>
              <Clock size={14} color="var(--accent-primary)" /> AFK Auto-Offline Check
              {gamePresence?.isAfk && <span className="badge warn">AFK Active</span>}
            </span>
            <div className="muted" style={{ fontSize: 11 }}>
              Sets Warframe.market to <strong>Offline</strong> while idle and restores when active.
            </div>
          </div>
          <div style={{ display: "flex", alignItems: "center", gap: 10 }}>
            <select
              className="select"
              style={{ padding: "4px 8px", fontSize: 12 }}
              disabled={!inTauri}
              value={appSettings.afkTimeoutMinutes}
              onChange={(e) => actions.changeAfkTimeout(Number(e.target.value))}
            >
              <option value={2}>2 min</option>
              <option value={3}>3 min</option>
              <option value={5}>5 min</option>
              <option value={10}>10 min</option>
              <option value={15}>15 min</option>
              <option value={30}>30 min</option>
            </select>
            <ToggleSwitch
              label="AFK Auto-Offline Check"
              checked={appSettings.afkCheckEnabled}
              disabled={!inTauri}
              onChange={actions.toggleAfkCheck}
            />
          </div>
        </div>

        <div className="order-row">
          <div>
            <span style={{ display: "inline-flex", alignItems: "center", gap: 6 }}>
              <Moon size={14} color="#f87171" /> Do Not Disturb (DND)
            </span>
            <div className="muted" style={{ fontSize: 11 }}>
              Sets status to <strong>Offline</strong> and mutes all notifications until disabled.
            </div>
          </div>
          <ToggleSwitch
            label="Do Not Disturb (DND)"
            checked={appSettings.dndMode}
            disabled={!inTauri}
            onChange={actions.toggleDndMode}
          />
        </div>

        <div className="order-row">
          <div>
            <span>Adaptive Warframe.market Status</span>
            <div className="muted" style={{ fontSize: 11 }}>
              Automatically switches between <strong>Online in Game</strong> (hubs) and{" "}
              <strong>Offline</strong> (missions).
              {!authUser && " Sign in via My Orders to enable."}
            </div>
          </div>
          <ToggleSwitch
            label="Adaptive Warframe.market Status"
            checked={appSettings.adaptiveWfmStatus}
            disabled={!inTauri}
            onChange={actions.toggleAdaptiveWfmStatus}
          />
        </div>

        <div className="order-row">
          <div>
            <span>Relic Reward Price Check Overlay</span>
            <div className="muted" style={{ fontSize: 11 }}>
              Detects Void Fissure reward screens and displays SMA platinum &amp; Ducat values.
            </div>
          </div>
          <ToggleSwitch
            label="Relic Reward Price Check Overlay"
            checked={appSettings.relicRewardOverlay}
            disabled={!inTauri}
            onChange={actions.toggleRelicRewardOverlay}
          />
        </div>

        <div className="order-row">
          <div>
            <span>Auto-Sell / Sync WFM Offers on In-Game Trade</span>
            <div className="muted" style={{ fontSize: 11 }}>
              Logs completed trades from <code>EE.log</code> and decrements/closes matching WFM
              listings.
              {!authUser && " Sign in via My Orders to enable."}
            </div>
          </div>
          <ToggleSwitch
            label="Auto-Sell WFM Offers on Trade"
            checked={appSettings.autoSyncTrades}
            disabled={!inTauri}
            onChange={actions.toggleAutoSyncTrades}
          />
        </div>
      </div>

      <DebugSettingsCard
        inTauri={inTauri}
        appSettings={appSettings}
        envInfo={envInfo}
        paddleStatus={paddleStatus}
        downloadingPaddle={downloadingPaddle}
        copiedId={copiedId}
        onToggleDebugMode={actions.toggleDebugMode}
        onToggleCaptureBorder={actions.toggleDebugCaptureBorder}
        onToggleShowRawOcr={actions.toggleDebugShowRawOcr}
        onToggleShowDiagnostics={actions.toggleDebugShowDiagnostics}
        onFireTestWhisper={actions.fireTestWhisper}
        onFireTestRelicOverlay={actions.fireTestRelicOverlay}
        onCopyEnvSnapshot={actions.copyEnvSnapshot}
        onDownloadModels={actions.downloadModels}
      />
    </div>
  );
}
