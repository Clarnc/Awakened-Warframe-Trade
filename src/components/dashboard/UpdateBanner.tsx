import { Download, ExternalLink, Sparkles, X } from "lucide-react";
import type { UpdateCheckResult } from "../../types/models";

interface UpdateBannerProps {
  updateInfo: UpdateCheckResult;
  installing: boolean;
  onInstall: () => void;
  onOpenRelease: () => void;
  onDismiss: () => void;
}

export function UpdateBanner({
  updateInfo,
  installing,
  onInstall,
  onOpenRelease,
  onDismiss,
}: UpdateBannerProps) {
  return (
    <div className="update-banner">
      <div className="update-banner-info">
        <Sparkles size={15} color="var(--accent-primary)" />
        <span>
          Update available: <strong>v{updateInfo.latestVersion}</strong>{" "}
          <span className="muted">(current v{updateInfo.currentVersion})</span>
        </span>
      </div>
      <div className="update-banner-actions">
        {updateInfo.assetUrl && updateInfo.assetName ? (
          <button
            type="button"
            className="btn btn-primary"
            style={{ padding: "5px 10px", fontSize: 12 }}
            disabled={installing}
            onClick={onInstall}
          >
            <Download size={13} />
            {installing ? "Downloading..." : "Download & Install"}
          </button>
        ) : (
          <button
            type="button"
            className="btn btn-primary"
            style={{ padding: "5px 10px", fontSize: 12 }}
            onClick={onOpenRelease}
          >
            <ExternalLink size={13} /> View Release
          </button>
        )}
        <button
          type="button"
          className="icon-ghost-btn"
          title="Dismiss update notice"
          onClick={onDismiss}
        >
          <X size={14} />
        </button>
      </div>
    </div>
  );
}
