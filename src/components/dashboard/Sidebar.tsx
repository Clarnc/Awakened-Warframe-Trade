import {
  Bell,
  BellOff,
  Clock,
  Gavel,
  History,
  ListOrdered,
  LogIn,
  LogOut,
  MessageSquare,
  Minimize2,
  Moon,
  Search,
  Settings,
  User,
} from "lucide-react";
import { AppSettings, AuthUser, GamePresenceState } from "../../types/models";
import { DashboardTab } from "../../utils/dashboardHelpers";

interface SidebarProps {
  inTauri: boolean;
  tab: DashboardTab;
  appSettings: AppSettings;
  authUser: AuthUser | null;
  gamePresence: GamePresenceState | null;
  wfmUnreadCount: number;
  onSelectTab: (tab: DashboardTab) => void;
  onToggleNotifications: () => void;
  onToggleAfk: () => void;
  onToggleDnd: () => void;
  onHideToTray: () => void;
  onChangeManualWfmStatus: (status: "ingame" | "online" | "invisible") => void;
  onSignOut: () => void;
}

/** Persistent left navigation rail, tray-synced quick controls, account info, and live status. */
export function Sidebar({
  inTauri,
  tab,
  appSettings,
  authUser,
  gamePresence,
  wfmUnreadCount,
  onSelectTab,
  onToggleNotifications,
  onToggleAfk,
  onToggleDnd,
  onHideToTray,
  onChangeManualWfmStatus,
  onSignOut,
}: SidebarProps) {
  const canSetManualStatus =
    Boolean(authUser) &&
    !appSettings.dndMode &&
    !gamePresence?.isAfk &&
    (!appSettings.adaptiveWfmStatus || !gamePresence || gamePresence.state === "unknown");
  const activeManualStatus =
    appSettings.manualWfmStatus || gamePresence?.wfmStatus || "";
  return (
    <aside className="sidebar">
      <div className="brand">
        <span className="brand-title">AWAKENED WF TRADE</span>
        <span className="brand-sub">v0.1.0</span>
      </div>

      <nav className="nav-list">
        <button
          className={`nav-btn ${tab === "search" ? "active" : ""}`}
          onClick={() => onSelectTab("search")}
        >
          <Search size={16} /> Items
        </button>
        <button
          className={`nav-btn ${tab === "orders" ? "active" : ""}`}
          onClick={() => onSelectTab("orders")}
        >
          <ListOrdered size={16} /> My Orders
        </button>
        <button
          className={`nav-btn ${tab === "auctions" ? "active" : ""}`}
          onClick={() => onSelectTab("auctions")}
        >
          <Gavel size={16} /> Auctions
        </button>
        <button
          className={`nav-btn ${tab === "messages" ? "active" : ""}`}
          onClick={() => onSelectTab("messages")}
        >
          <MessageSquare size={16} /> Messages
          {wfmUnreadCount > 0 && (
            <span className="nav-unread-badge">
              {wfmUnreadCount > 99 ? "99+" : wfmUnreadCount}
            </span>
          )}
        </button>
        <button
          className={`nav-btn ${tab === "history" ? "active" : ""}`}
          onClick={() => onSelectTab("history")}
        >
          <History size={16} /> Trade History
        </button>
        <button
          className={`nav-btn ${tab === "settings" ? "active" : ""}`}
          onClick={() => onSelectTab("settings")}
        >
          <Settings size={16} /> Settings
        </button>
      </nav>

      <div className="sidebar-footer">
        {/* Quick Controls — synced live with the System Tray popup */}
        <div className="quick-controls-grid">
          <button
            type="button"
            className={`quick-btn ${
              appSettings.ingameNotifications && !appSettings.dndMode ? "active-ok" : ""
            }`}
            disabled={!inTauri}
            title={
              appSettings.dndMode
                ? "Notifications muted by DND"
                : appSettings.ingameNotifications
                  ? "In-Game Notifications: ON (click to mute)"
                  : "In-Game Notifications: OFF (click to enable)"
            }
            onClick={onToggleNotifications}
          >
            {appSettings.ingameNotifications && !appSettings.dndMode ? (
              <Bell size={12} />
            ) : (
              <BellOff size={12} />
            )}
            Alerts
          </button>

          <button
            type="button"
            className={`quick-btn ${
              appSettings.afkCheckEnabled
                ? gamePresence?.isAfk
                  ? "active-warn"
                  : "active-ok"
                : ""
            }`}
            disabled={!inTauri}
            title={`AFK Auto-Offline (${appSettings.afkTimeoutMinutes}m): ${
              appSettings.afkCheckEnabled ? "ON" : "OFF"
            }`}
            onClick={onToggleAfk}
          >
            <Clock size={12} />
            {gamePresence?.isAfk ? "AFK!" : "AFK"}
          </button>

          <button
            type="button"
            className={`quick-btn ${appSettings.dndMode ? "active-danger" : ""}`}
            disabled={!inTauri}
            title={
              appSettings.dndMode
                ? "Do Not Disturb: ON (WFM Offline & Alerts Muted)"
                : "Do Not Disturb: OFF (click to go Offline & Mute)"
            }
            onClick={onToggleDnd}
          >
            <Moon size={12} />
            DND
          </button>

          <button
            type="button"
            className="quick-btn"
            disabled={!inTauri}
            title="Hide Dashboard to System Tray (left-click tray icon to restore)"
            onClick={onHideToTray}
          >
            <Minimize2 size={12} />
            To Tray
          </button>
        </div>

        {authUser ? (
          <div style={{ display: "flex", flexDirection: "column", gap: 6 }}>
            <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", fontSize: 12 }}>
              <span style={{ display: "flex", alignItems: "center", gap: 6, fontWeight: 600 }}>
                <User size={13} color="var(--accent-primary)" /> {authUser.ingameName}
              </span>
              <button
                className="btn"
                style={{ padding: "3px 7px", fontSize: 11 }}
                onClick={onSignOut}
                title="Sign out"
              >
                <LogOut size={12} />
              </button>
            </div>
          </div>
        ) : (
          <button className="btn btn-primary" onClick={() => onSelectTab("orders")}>
            <LogIn size={14} /> Sign In to WFM
          </button>
        )}

        {canSetManualStatus && (
          <div style={{ display: "flex", flexDirection: "column", gap: 4 }}>
            <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", fontSize: 11 }}>
              <span className="muted">
                {appSettings.adaptiveWfmStatus ? "Waiting for Warframe" : "WFM Status"}
              </span>
              <span className="muted" style={{ fontSize: 10 }}>
                Manual
              </span>
            </div>
            <div style={{ display: "grid", gridTemplateColumns: "repeat(3, 1fr)", gap: 4 }}>
              {(
                [
                  { id: "ingame", label: "In Game" },
                  { id: "online", label: "Online" },
                  { id: "invisible", label: "Offline" },
                ] as const
              ).map((opt) => (
                <button
                  key={opt.id}
                  type="button"
                  disabled={!inTauri}
                  className={`quick-btn ${activeManualStatus === opt.id ? "active-ok" : ""}`}
                  style={{ padding: "5px 4px", fontSize: 10.5 }}
                  onClick={() => onChangeManualWfmStatus(opt.id)}
                  title={`Set Warframe.market status to ${opt.label}`}
                >
                  {opt.label}
                </button>
              ))}
            </div>
          </div>
        )}

        {!canSetManualStatus &&
          (appSettings.adaptiveWfmStatus || appSettings.dndMode || appSettings.afkCheckEnabled) &&
          gamePresence && (
            <div style={{ display: "flex", justifyContent: "space-between", fontSize: 12 }}>
              <span className="muted">
                {appSettings.dndMode
                  ? "Do Not Disturb"
                  : gamePresence.isAfk
                    ? "Idle (AFK)"
                    : gamePresence.locationLabel}
              </span>
              <span
                className={`badge ${
                  appSettings.dndMode
                    ? "warn"
                    : gamePresence.wfmStatus === "ingame" || gamePresence.wfmStatus === "online"
                      ? "ok"
                      : gamePresence.wfmStatus === "invisible"
                        ? "warn"
                        : ""
                }`}
              >
                {appSettings.dndMode
                  ? "DND"
                  : gamePresence.isAfk
                    ? "AFK"
                    : gamePresence.wfmStatus === "ingame"
                      ? "In Game"
                      : gamePresence.wfmStatus === "online"
                        ? "Online"
                        : gamePresence.wfmStatus === "invisible"
                          ? "Offline"
                          : "Standby"}
              </span>
            </div>
          )}
      </div>
    </aside>
  );
}
