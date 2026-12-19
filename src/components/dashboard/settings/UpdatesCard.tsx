import { Download, ExternalLink, RefreshCw } from "lucide-react";
import type { UpdateCheckResult } from "../../../types/models";

interface UpdatesCardProps {
  inTauri: boolean;
  updateInfo: UpdateCheckResult | null;
  checking: boolean;
  installing: boolean;
  onCheck: () => void;
  onInstall: () => void;
  onOpenRelease: () => void;
}

export function UpdatesCard({
  inTauri,
  updateInfo,
  checking,
  installing,
  onCheck,
  onInstall,
  onOpenRelease,
}: UpdatesCardProps) {
  return (
    <div className="card section-stack">
      <div className="section-header-row">
        <div className="section-title">
          <Download size={16} color="var(--accent-primary)" />
          <h2>Updates</h2>
        </div>
        <span className="badge">v{updateInfo?.currentVersion ?? "0.1.0"}</span>
      </div>

      <div className="order-row">
        <div>
          <span>GitHub Auto-Update</span>
          <div className="muted" style={{ fontSize: 11 }}>
            {!updateInfo
              ? "Checks GitHub Releases for newer installers automatically on startup."
              : !updateInfo.configured
                ? `Set GITHUB_REPO in src-tauri/src/updater.rs (currently ${updateInfo.repo}).`
                : updateInfo.updateAvailable
                  ? `New release v${updateInfo.latestVersion} is ready to install.`
                  : `You are on the latest version (v${updateInfo.currentVersion}).`}
          </div>
        </div>
        <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
          <button
            type="button"
            className="btn"
            style={{ padding: "5px 10px", fontSize: 12 }}
            disabled={!inTauri || checking}
            onClick={onCheck}
          >
            <RefreshCw size={12} />
            {checking ? "Checking..." : "Check Now"}
          </button>
          {updateInfo?.updateAvailable &&
            (updateInfo.assetUrl && updateInfo.assetName ? (
              <button
                type="button"
                className="btn btn-primary"
                style={{ padding: "5px 10px", fontSize: 12 }}
                disabled={!inTauri || installing}
                onClick={onInstall}
              >
                <Download size={12} />
                {installing ? "Downloading..." : `Install v${updateInfo.latestVersion}`}
              </button>
            ) : (
              <button
                type="button"
                className="btn btn-primary"
                style={{ padding: "5px 10px", fontSize: 12 }}
                onClick={onOpenRelease}
              >
                <ExternalLink size={12} /> Open Release
              </button>
            ))}
        </div>
      </div>
    </div>
  );
}
