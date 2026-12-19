import { Check, Palette, Sliders } from "lucide-react";
import {
  APP_THEMES,
  getThemeBaseColors,
  normalizeAppTheme,
  sanitizeHexColor,
  type AppThemeId,
} from "../../../utils/dashboardHelpers";
import type { AppSettings } from "../../../types/models";

interface ThemePickerCardProps {
  appSettings: AppSettings;
  onChangeTheme: (theme: AppThemeId) => void;
  onUpdateCustomColors: (bg: string, accent: string) => void;
}

export function ThemePickerCard({
  appSettings,
  onChangeTheme,
  onUpdateCustomColors,
}: ThemePickerCardProps) {
  const activeTheme = normalizeAppTheme(appSettings.theme);
  const customColors =
    activeTheme === "custom"
      ? {
          bg: sanitizeHexColor(appSettings.customThemeBg, "#131316"),
          accent: sanitizeHexColor(appSettings.customThemeAccent, "#eceef4"),
        }
      : getThemeBaseColors(activeTheme);

  return (
    <div className="card section-stack">
      <div className="section-header-row">
        <div className="section-title">
          <Palette size={16} color="var(--accent-primary)" />
          <h2>Appearance &amp; Theme</h2>
        </div>
        <span className="muted" style={{ fontSize: 11 }}>
          2-color themes • applies live to Dashboard &amp; Overlays
        </span>
      </div>

      <div className="theme-grid">
        {APP_THEMES.map((theme) => {
          const isSelected = activeTheme === theme.id;
          return (
            <button
              key={theme.id}
              type="button"
              className={`theme-card ${isSelected ? "active" : ""}`}
              onClick={() => onChangeTheme(theme.id)}
            >
              <div className="theme-card-top">
                <div className="theme-swatches" aria-hidden="true">
                  {theme.colors.map((hex, i) => (
                    <span
                      key={`${theme.id}-${i}`}
                      className="theme-swatch"
                      style={{ backgroundColor: hex }}
                    />
                  ))}
                </div>
                {isSelected && (
                  <span className="badge theme-active-badge">
                    <Check size={10} /> Active
                  </span>
                )}
              </div>
              <div className="theme-card-name">{theme.label}</div>
              <div className="muted theme-card-desc">{theme.description}</div>
            </button>
          );
        })}

        <button
          type="button"
          className={`theme-card ${activeTheme === "custom" ? "active" : ""}`}
          onClick={() => onChangeTheme("custom")}
        >
          <div className="theme-card-top">
            <div className="theme-swatches" aria-hidden="true">
              <span className="theme-swatch" style={{ backgroundColor: customColors.bg }} />
              <span className="theme-swatch" style={{ backgroundColor: customColors.accent }} />
            </div>
            {activeTheme === "custom" ? (
              <span className="badge theme-active-badge">
                <Check size={10} /> Active
              </span>
            ) : (
              <Sliders size={13} color="var(--text-muted)" />
            )}
          </div>
          <div className="theme-card-name">Custom</div>
          <div className="muted theme-card-desc">
            Starts from your current theme — pick any Background &amp; Accent color.
          </div>
        </button>
      </div>

      {activeTheme === "custom" && (
        <div className="custom-theme-editor">
          <div style={{ display: "flex", flexDirection: "column", gap: 2 }}>
            <span style={{ fontSize: 12, fontWeight: 600 }}>Custom 2-Color Palette</span>
            <span className="muted" style={{ fontSize: 11 }}>
              Surfaces, borders, text, toggles, and overlays adapt automatically.
            </span>
          </div>
          <div style={{ display: "flex", flexWrap: "wrap", alignItems: "center", gap: 14 }}>
            <label className="theme-color-control">
              <span className="muted" style={{ fontSize: 12 }}>
                Background
              </span>
              <input
                type="color"
                className="theme-color-input"
                value={customColors.bg}
                onChange={(e) => onUpdateCustomColors(e.target.value, customColors.accent)}
              />
              <input
                key={`bg-${customColors.bg}`}
                type="text"
                className="input theme-hex-input"
                maxLength={7}
                defaultValue={customColors.bg}
                onChange={(e) => {
                  const val = e.target.value.trim();
                  if (/^#[0-9a-fA-F]{6}$/.test(val)) {
                    onUpdateCustomColors(val, customColors.accent);
                  }
                }}
              />
            </label>
            <label className="theme-color-control">
              <span className="muted" style={{ fontSize: 12 }}>
                Accent
              </span>
              <input
                type="color"
                className="theme-color-input"
                value={customColors.accent}
                onChange={(e) => onUpdateCustomColors(customColors.bg, e.target.value)}
              />
              <input
                key={`accent-${customColors.accent}`}
                type="text"
                className="input theme-hex-input"
                maxLength={7}
                defaultValue={customColors.accent}
                onChange={(e) => {
                  const val = e.target.value.trim();
                  if (/^#[0-9a-fA-F]{6}$/.test(val)) {
                    onUpdateCustomColors(customColors.bg, val);
                  }
                }}
              />
            </label>
          </div>
        </div>
      )}
    </div>
  );
}
