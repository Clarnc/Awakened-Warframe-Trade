import {
  downloadPaddleOcrModels,
  getPaddleOcrStatus,
  hideMainToTray,
  reregisterGlobalShortcut,
  setAdaptiveWfmStatus,
  setAfkCheckEnabled,
  setAfkTimeoutMinutes,
  setAppTheme,
  setAutoBumpEnabled,
  setAutoBumpMode,
  setAutoBumpRaiseToNext,
  setAutoSyncTrades,
  setCustomThemeColors,
  setDebugCaptureBorder,
  setDebugMode,
  setDebugShowDiagnostics,
  setDebugShowRawOcr,
  setDndMode,
  setExcludeOverlayFromCapture,
  setHideToTray,
  setIngameNotifications,
  setPriceCheckHotkey,
  setRelicRewardOverlay,
  setSmaPrettyRounding,
  setStartWithWindows,
  triggerTestRelicOverlay,
  triggerTestWhisper,
} from "../api/tauri";
import type {
  AppSettings,
  EnvironmentInfo,
  GamePresenceState,
  PaddleOcrStatus,
} from "../types/models";
import {
  applyAppTheme,
  getThemeBaseColors,
  normalizeAppTheme,
  sanitizeHexColor,
  type AppThemeId,
} from "../utils/dashboardHelpers";

interface UseSettingsControllerArgs {
  appSettings: AppSettings;
  envInfo: EnvironmentInfo | null;
  paddleStatus: PaddleOcrStatus | null;
  gamePresence: GamePresenceState | null;
  onUpdateSettings: (s: AppSettings) => void;
  onUpdatePaddleStatus: (st: PaddleOcrStatus) => void;
  onSetDownloadingPaddle: (v: boolean) => void;
  onSetRecordingHotkey: (updater: boolean | ((v: boolean) => boolean)) => void;
  onCopyId: (id: string) => void;
  onError: (msg: string | null) => void;
}

/** Pure TypeScript controller for the Settings & Diagnostics tab. */
export function useSettingsController({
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
}: UseSettingsControllerArgs) {
  const applySetting = async (action: () => Promise<AppSettings>) => {
    try {
      onUpdateSettings(await action());
    } catch (err) {
      onError(String(err));
    }
  };

  return {
    toggleRecordHotkey: () => onSetRecordingHotkey((v) => !v),
    rebindGlobalShortcut: () => reregisterGlobalShortcut().catch((e) => onError(String(e))),
    resetHotkeyToDefault: () => {
      onSetRecordingHotkey(false);
      applySetting(() => setPriceCheckHotkey("Alt+D"));
    },
    toggleExcludeOverlayFromCapture: (next: boolean) =>
      applySetting(() => setExcludeOverlayFromCapture(next)),
    toggleIngameNotifications: (next: boolean) =>
      applySetting(() => setIngameNotifications(next)),
    hideToTrayNow: () => hideMainToTray().catch((e) => onError(String(e))),
    toggleHideToTray: (next: boolean) => applySetting(() => setHideToTray(next)),
    toggleStartWithWindows: (next: boolean) => applySetting(() => setStartWithWindows(next)),
    changeAfkTimeout: (minutes: number) =>
      applySetting(() => setAfkTimeoutMinutes(minutes || 5)),
    toggleAfkCheck: (next: boolean) => applySetting(() => setAfkCheckEnabled(next)),
    toggleDndMode: (next: boolean) => applySetting(() => setDndMode(next)),
    toggleAdaptiveWfmStatus: (next: boolean) => applySetting(() => setAdaptiveWfmStatus(next)),
    toggleRelicRewardOverlay: (next: boolean) => applySetting(() => setRelicRewardOverlay(next)),
    toggleAutoSyncTrades: (next: boolean) => applySetting(() => setAutoSyncTrades(next)),
    toggleSmaPrettyRounding: (next: boolean) => applySetting(() => setSmaPrettyRounding(next)),
    toggleAutoBumpEnabled: (next: boolean) => applySetting(() => setAutoBumpEnabled(next)),
    changeAutoBumpMode: (mode: "undercut" | "sma") => applySetting(() => setAutoBumpMode(mode)),
    toggleAutoBumpRaiseToNext: (next: boolean) => applySetting(() => setAutoBumpRaiseToNext(next)),
    changeTheme: (theme: AppThemeId) => {
      if (theme === "custom") {
        const currentTheme = normalizeAppTheme(appSettings.theme);
        const base =
          currentTheme === "custom"
            ? {
                bg: sanitizeHexColor(appSettings.customThemeBg, "#131316"),
                accent: sanitizeHexColor(appSettings.customThemeAccent, "#eceef4"),
              }
            : getThemeBaseColors(currentTheme);
        applyAppTheme("custom", base);
        onUpdateSettings({
          ...appSettings,
          theme: "custom",
          customThemeBg: base.bg,
          customThemeAccent: base.accent,
        });
        applySetting(() => setCustomThemeColors(base.bg, base.accent));
        return;
      }
      applyAppTheme(theme);
      onUpdateSettings({ ...appSettings, theme });
      applySetting(() => setAppTheme(theme));
    },
    updateCustomThemeColors: (bg: string, accent: string) => {
      const nextBg = sanitizeHexColor(bg, appSettings.customThemeBg || "#131316");
      const nextAccent = sanitizeHexColor(accent, appSettings.customThemeAccent || "#eceef4");
      applyAppTheme("custom", { bg: nextBg, accent: nextAccent });
      onUpdateSettings({
        ...appSettings,
        theme: "custom",
        customThemeBg: nextBg,
        customThemeAccent: nextAccent,
      });
      applySetting(() => setCustomThemeColors(nextBg, nextAccent));
    },
    toggleDebugMode: (next: boolean) => applySetting(() => setDebugMode(next)),
    toggleDebugCaptureBorder: (next: boolean) => applySetting(() => setDebugCaptureBorder(next)),
    toggleDebugShowRawOcr: (next: boolean) => applySetting(() => setDebugShowRawOcr(next)),
    toggleDebugShowDiagnostics: (next: boolean) =>
      applySetting(() => setDebugShowDiagnostics(next)),
    fireTestWhisper: () => triggerTestWhisper().catch((e) => onError(String(e))),
    fireTestRelicOverlay: () => triggerTestRelicOverlay().catch((e) => onError(String(e))),
    copyEnvSnapshot: async () => {
      const snap = {
        version: "0.1.0",
        os: envInfo?.os ?? "unknown",
        eeLogExists: envInfo?.eeLogExists ?? false,
        ocrReady: paddleStatus?.installed ?? false,
        presence: gamePresence,
        settings: appSettings,
      };
      await navigator.clipboard.writeText(JSON.stringify(snap, null, 2));
      onCopyId("debug-env");
    },
    downloadModels: async () => {
      onError(null);
      onSetDownloadingPaddle(true);
      try {
        onUpdatePaddleStatus(await downloadPaddleOcrModels());
      } catch (err) {
        onError(String(err));
        getPaddleOcrStatus().then(onUpdatePaddleStatus).catch(() => {});
      } finally {
        onSetDownloadingPaddle(false);
      }
    },
  };
}
