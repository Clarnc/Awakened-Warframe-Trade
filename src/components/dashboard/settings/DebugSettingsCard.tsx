import { Bug, Copy } from "lucide-react";
import type { AppSettings, EnvironmentInfo, PaddleOcrStatus } from "../../../types/models";
import { ToggleSwitch } from "../../common/ToggleSwitch";

interface DebugSettingsCardProps {
  inTauri: boolean;
  appSettings: AppSettings;
  envInfo: EnvironmentInfo | null;
  paddleStatus: PaddleOcrStatus | null;
  downloadingPaddle: boolean;
  copiedId: string | null;
  onToggleDebugMode: (v: boolean) => void;
  onToggleCaptureBorder: (v: boolean) => void;
  onToggleShowRawOcr: (v: boolean) => void;
  onToggleShowDiagnostics: (v: boolean) => void;
  onFireTestWhisper: () => void;
  onFireTestRelicOverlay: () => void;
  onCopyEnvSnapshot: () => void;
  onDownloadModels: () => void;
}

export function DebugSettingsCard({
  inTauri,
  appSettings,
  envInfo,
  paddleStatus,
  downloadingPaddle,
  copiedId,
  onToggleDebugMode,
  onToggleCaptureBorder,
  onToggleShowRawOcr,
  onToggleShowDiagnostics,
  onFireTestWhisper,
  onFireTestRelicOverlay,
  onCopyEnvSnapshot,
  onDownloadModels,
}: DebugSettingsCardProps) {
  return (
    <div className="card section-stack">
      <div className="order-row" style={{ background: "transparent", border: "none", padding: 0 }}>
        <div className="section-title">
          <Bug size={16} color={appSettings.debugMode ? "var(--accent-primary)" : "var(--text-muted)"} />
          <div>
            <h2 style={{ margin: 0 }}>Debug</h2>
            <div className="muted" style={{ fontSize: 11 }}>
              Enable diagnostic overlays, raw scan text, and bug-report helpers.
            </div>
          </div>
        </div>
        <ToggleSwitch
          label="Enable Debug"
          checked={appSettings.debugMode}
          disabled={!inTauri}
          onChange={onToggleDebugMode}
        />
      </div>

      {appSettings.debugMode && (
        <div className="debug-settings-body">
          <div className="order-row">
            <div>
              <span>Show OCR Reading Border</span>
              <div className="muted" style={{ fontSize: 11 }}>
                Draws capture bounds, locked card box, and rank-pip anchor around the cursor.
              </div>
            </div>
            <ToggleSwitch
              label="Show OCR Reading Border"
              checked={appSettings.debugCaptureBorder}
              disabled={!inTauri}
              onChange={onToggleCaptureBorder}
            />
          </div>

          <div className="order-row">
            <div>
              <span>Show Raw OCR Text</span>
              <div className="muted" style={{ fontSize: 11 }}>
                Shows expandable raw OCR text inside the price-check overlay.
              </div>
            </div>
            <ToggleSwitch
              label="Show Raw OCR Text"
              checked={appSettings.debugShowRawOcr}
              disabled={!inTauri}
              onChange={onToggleShowRawOcr}
            />
          </div>

          <div className="order-row">
            <div>
              <span>Show Diagnostics Strip &amp; Bug Snapshot</span>
              <div className="muted" style={{ fontSize: 11 }}>
                Displays scan timing, OCR pass tag, and 1-click Copy Bug Info in the overlay.
              </div>
            </div>
            <ToggleSwitch
              label="Show Diagnostics Strip in Overlay"
              checked={appSettings.debugShowDiagnostics}
              disabled={!inTauri}
              onChange={onToggleShowDiagnostics}
            />
          </div>

          <div className="order-row">
            <div>
              <span>Test Triggers &amp; Diagnostics Snapshot</span>
              <div className="muted" style={{ fontSize: 11 }}>
                Fire synthetic alerts or copy environment details for bug reports.
              </div>
            </div>
            <div style={{ display: "flex", gap: 6, flexWrap: "wrap" }}>
              <button
                type="button"
                className="btn"
                style={{ padding: "4px 9px", fontSize: 11 }}
                disabled={!inTauri}
                onClick={onFireTestWhisper}
              >
                Test Whisper
              </button>
              <button
                type="button"
                className="btn"
                style={{ padding: "4px 9px", fontSize: 11 }}
                disabled={!inTauri}
                onClick={onFireTestRelicOverlay}
              >
                Test Relic Bar
              </button>
              <button
                type="button"
                className="btn"
                style={{ padding: "4px 9px", fontSize: 11 }}
                onClick={onCopyEnvSnapshot}
              >
                <Copy size={11} /> {copiedId === "debug-env" ? "Copied" : "Copy Env Info"}
              </button>
            </div>
          </div>

          <div className="order-row">
            <span>Operating System</span>
            <span className="badge">{envInfo?.os ?? "Browser Preview"}</span>
          </div>
          <div className="order-row">
            <span>Detected Warframe EE.log Path</span>
            <span className="muted" style={{ fontSize: 11 }}>
              {envInfo?.eeLogPath ?? "Unknown"}
            </span>
          </div>
          <div className="order-row">
            <span>EE.log Present</span>
            <span className={`badge ${envInfo?.eeLogExists ? "ok" : "warn"}`}>
              {envInfo?.eeLogExists ? "Found" : "Not Found"}
            </span>
          </div>
          <div className="order-row">
            <span>Local Recognition Models</span>
            <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
              {downloadingPaddle || paddleStatus?.downloading ? (
                <span className="badge warn">Downloading...</span>
              ) : paddleStatus?.installed ? (
                <span className="badge ok">Ready</span>
              ) : (
                <>
                  <span className="badge warn">Missing</span>
                  <button
                    type="button"
                    className="btn"
                    style={{ padding: "3px 8px", fontSize: 11 }}
                    disabled={!inTauri || downloadingPaddle}
                    onClick={onDownloadModels}
                  >
                    Download
                  </button>
                </>
              )}
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
