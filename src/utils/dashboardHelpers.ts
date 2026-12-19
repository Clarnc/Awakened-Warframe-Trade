import { AppSettings } from "../api/tauri";

export type DashboardTab = "search" | "orders" | "auctions" | "messages" | "history" | "settings";

export type AppThemeId = "obsidian" | "orokin" | "void" | "corpus" | "light" | "custom";

export interface CustomThemeColors {
  bg: string;
  accent: string;
}

export interface AppThemeOption {
  id: Exclude<AppThemeId, "custom">;
  label: string;
  description: string;
  colors: [string, string];
}

export const APP_THEMES: AppThemeOption[] = [
  {
    id: "obsidian",
    label: "Obsidian",
    description: "Default sleek charcoal surfaces with crisp pure white accents.",
    colors: ["#131316", "#eceef4"],
  },
  {
    id: "orokin",
    label: "Orokin Gold",
    description: "Classic deep slate with warm gilded Orokin gold highlights.",
    colors: ["#0b0e14", "#d9b566"],
  },
  {
    id: "void",
    label: "Void Amethyst",
    description: "Deep obsidian with luminous violet Riven and Void accents.",
    colors: ["#0e0c15", "#b388ff"],
  },
  {
    id: "corpus",
    label: "Corpus Cyan",
    description: "Cold high-contrast slate with holographic Corpus cyan accents.",
    colors: ["#0a1016", "#38bdf8"],
  },
  {
    id: "light",
    label: "Daylight",
    description: "Clean neutral light workspace with sharp cobalt accents.",
    colors: ["#f5f6f8", "#2563eb"],
  },
];

const THEME_STORAGE_KEY = "awt_theme";
const CUSTOM_THEME_STORAGE_KEY = "awt_custom_theme_colors";
const VALID_THEMES = new Set<string>([...APP_THEMES.map((t) => t.id), "custom"]);

const CUSTOM_CSS_VAR_KEYS = [
  "--bg-base",
  "--bg-panel",
  "--bg-elevated",
  "--border",
  "--border-strong",
  "--text-primary",
  "--text-muted",
  "--accent-primary",
  "--accent-primary-soft",
  "--accent-primary-border",
  "--accent-primary-text",
  "--accent-contrast",
  "--accent-cyan",
  "--toggle-track",
  "--toggle-thumb",
  "--overlay-bg",
  "--overlay-border",
  "--toast-bg",
  "--pill-bg",
  "--stat-row-bg",
  "--grade-tile-bg",
  "--grade-panel-bg",
  "--shadow-elevated",
  "--floating-dm-bg",
  "--floating-dm-glow",
] as const;

export function sanitizeHexColor(raw?: string | null, fallback = "#131316"): string {
  const trimmed = (raw ?? "").trim().toLowerCase();
  return /^#[0-9a-f]{6}$/.test(trimmed) ? trimmed : fallback;
}

function hexToRgb(hex: string): [number, number, number] {
  const clean = sanitizeHexColor(hex);
  return [
    parseInt(clean.slice(1, 3), 16),
    parseInt(clean.slice(3, 5), 16),
    parseInt(clean.slice(5, 7), 16),
  ];
}

function rgbToHex(r: number, g: number, b: number): string {
  const clamp = (n: number) => Math.max(0, Math.min(255, Math.round(n)));
  return (
    "#" +
    [clamp(r), clamp(g), clamp(b)]
      .map((v) => v.toString(16).padStart(2, "0"))
      .join("")
  );
}

function mixHex(a: string, b: string, weightB: number): string {
  const [ar, ag, ab] = hexToRgb(a);
  const [br, bg, bb] = hexToRgb(b);
  const t = Math.max(0, Math.min(1, weightB));
  return rgbToHex(ar + (br - ar) * t, ag + (bg - ag) * t, ab + (bb - ab) * t);
}

function rgba(hex: string, alpha: number): string {
  const [r, g, b] = hexToRgb(hex);
  return `rgba(${r}, ${g}, ${b}, ${alpha})`;
}

function relativeLuminance(hex: string): number {
  const [r, g, b] = hexToRgb(hex).map((v) => v / 255);
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

export function getThemeBaseColors(
  themeId?: string | null,
  custom?: CustomThemeColors | null,
): CustomThemeColors {
  const resolved = normalizeAppTheme(themeId);
  if (resolved === "custom") {
    return {
      bg: sanitizeHexColor(custom?.bg, "#131316"),
      accent: sanitizeHexColor(custom?.accent, "#eceef4"),
    };
  }
  const preset = APP_THEMES.find((t) => t.id === resolved) ?? APP_THEMES[0];
  return { bg: preset.colors[0], accent: preset.colors[1] };
}

function buildTwoColorVars(bgHex: string, accentHex: string): Record<string, string> {
  const bg = sanitizeHexColor(bgHex, "#131316");
  const accent = sanitizeHexColor(accentHex, "#eceef4");
  const isLight = relativeLuminance(bg) >= 0.48;
  const accentIsLight = relativeLuminance(accent) >= 0.5;

  const panel = isLight ? mixHex(bg, "#ffffff", 0.72) : mixHex(bg, "#ffffff", 0.045);
  const elevated = isLight ? mixHex(bg, "#000000", 0.055) : mixHex(bg, "#ffffff", 0.095);
  const border = isLight ? mixHex(bg, "#000000", 0.14) : mixHex(bg, "#ffffff", 0.15);
  const borderStrong = isLight ? mixHex(bg, "#000000", 0.24) : mixHex(bg, "#ffffff", 0.24);
  const accentText = isLight ? mixHex(accent, "#000000", 0.14) : mixHex(accent, "#ffffff", 0.14);

  return {
    "--bg-base": bg,
    "--bg-panel": panel,
    "--bg-elevated": elevated,
    "--border": border,
    "--border-strong": borderStrong,
    "--text-primary": isLight ? "#181a20" : "#eceef4",
    "--text-muted": isLight ? "#5c6474" : "#9398a6",
    "--accent-primary": accent,
    "--accent-primary-soft": rgba(accent, isLight ? 0.11 : 0.14),
    "--accent-primary-border": rgba(accent, 0.45),
    "--accent-primary-text": accentText,
    "--accent-contrast": accentIsLight ? "#111216" : "#ffffff",
    "--accent-cyan": accent,
    "--toggle-track": isLight ? mixHex(bg, "#000000", 0.15) : mixHex(bg, "#ffffff", 0.12),
    "--toggle-thumb": isLight ? "#ffffff" : "#a1a7b5",
    "--overlay-bg": rgba(isLight ? panel : bg, isLight ? 0.94 : 0.92),
    "--overlay-border": rgba(accent, 0.4),
    "--toast-bg": rgba(panel, 0.97),
    "--pill-bg": rgba(elevated, isLight ? 0.95 : 0.85),
    "--stat-row-bg": isLight ? "rgba(24, 26, 32, 0.04)" : "rgba(255, 255, 255, 0.035)",
    "--grade-tile-bg": isLight ? "rgba(24, 26, 32, 0.08)" : rgba(bg, 0.9),
    "--grade-panel-bg": isLight ? rgba(accent, 0.05) : "rgba(255, 255, 255, 0.025)",
    "--shadow-elevated": isLight
      ? "0 10px 26px rgba(15, 23, 42, 0.12)"
      : "0 10px 28px rgba(0, 0, 0, 0.55)",
    "--floating-dm-bg": isLight
      ? `linear-gradient(135deg, #ffffff 0%, ${elevated} 100%)`
      : `linear-gradient(135deg, ${elevated} 0%, ${bg} 100%)`,
    "--floating-dm-glow": rgba(accent, isLight ? 0.24 : 0.32),
  };
}

export function normalizeAppTheme(theme?: string | null): AppThemeId {
  const cleaned = (theme ?? "").trim().toLowerCase();
  if (cleaned === "antigravity") return "obsidian";
  return (VALID_THEMES.has(cleaned) ? cleaned : "obsidian") as AppThemeId;
}

export function applyAppTheme(
  theme?: string | null,
  customColors?: CustomThemeColors | null,
): AppThemeId {
  const resolved = normalizeAppTheme(theme);
  if (typeof document !== "undefined") {
    const root = document.documentElement;
    root.dataset.theme = resolved;
    if (resolved === "custom") {
      const bg = sanitizeHexColor(customColors?.bg, "#131316");
      const accent = sanitizeHexColor(customColors?.accent, "#eceef4");
      const vars = buildTwoColorVars(bg, accent);
      for (const [key, value] of Object.entries(vars)) {
        root.style.setProperty(key, value);
      }
      root.style.colorScheme = relativeLuminance(bg) >= 0.48 ? "light" : "dark";
    } else {
      for (const key of CUSTOM_CSS_VAR_KEYS) {
        root.style.removeProperty(key);
      }
      root.style.removeProperty("color-scheme");
    }
  }
  try {
    localStorage.setItem(THEME_STORAGE_KEY, resolved);
    if (customColors) {
      localStorage.setItem(
        CUSTOM_THEME_STORAGE_KEY,
        JSON.stringify({
          bg: sanitizeHexColor(customColors.bg, "#131316"),
          accent: sanitizeHexColor(customColors.accent, "#eceef4"),
        }),
      );
    }
  } catch {
    // Ignore storage quota / privacy errors
  }
  return resolved;
}

export function loadCachedAppThemeState(): { theme: AppThemeId; custom: CustomThemeColors } {
  let theme: AppThemeId = "obsidian";
  let custom: CustomThemeColors = { bg: "#131316", accent: "#eceef4" };
  try {
    theme = normalizeAppTheme(localStorage.getItem(THEME_STORAGE_KEY));
    const raw = localStorage.getItem(CUSTOM_THEME_STORAGE_KEY);
    if (raw) {
      const parsed = JSON.parse(raw) as Partial<CustomThemeColors>;
      custom = {
        bg: sanitizeHexColor(parsed.bg, "#131316"),
        accent: sanitizeHexColor(parsed.accent, "#eceef4"),
      };
    }
  } catch {
    // Ignore parse/storage errors
  }
  return { theme, custom };
}

export const DEFAULT_APP_SETTINGS: AppSettings = {
  priceCheckHotkey: "Alt+D",
  debugMode: false,
  debugCaptureBorder: false,
  debugShowRawOcr: false,
  debugShowDiagnostics: false,
  excludeOverlayFromCapture: false,
  usePaddleOcr: true,
  ingameNotifications: true,
  adaptiveWfmStatus: false,
  autoSyncTrades: true,
  smaPriceOffset: 0,
  smaPrettyRounding: false,
  autoBumpEnabled: false,
  autoBumpMode: "undercut",
  autoBumpRaiseToNext: true,
  relicRewardOverlay: true,
  hideToTray: false,
  startWithWindows: false,
  afkCheckEnabled: false,
  afkTimeoutMinutes: 5,
  dndMode: false,
  theme: "obsidian",
  customThemeBg: "#131316",
  customThemeAccent: "#eceef4",
  manualWfmStatus: "",
};

/**
 * Converts a browser `KeyboardEvent` into a Tauri global-shortcut string
 * (e.g. `"Alt+D"`, `"Ctrl+Shift+Q"`, `"F3"`). Returns `null` for modifier-only
 * or unsupported keys.
 */
export function keyboardEventToShortcut(e: globalThis.KeyboardEvent): string | null {
  const ignoredKeys = new Set(["Control", "Alt", "Shift", "Meta", "OS", "Dead", "Process"]);
  if (ignoredKeys.has(e.key)) return null;

  const mods: string[] = [];
  if (e.ctrlKey) mods.push("Ctrl");
  if (e.altKey) mods.push("Alt");
  if (e.shiftKey) mods.push("Shift");
  if (e.metaKey) mods.push("Super");

  let keyPart: string | null = null;
  if (/^Key[A-Z]$/.test(e.code)) {
    keyPart = e.code.slice(3);
  } else if (/^Digit[0-9]$/.test(e.code)) {
    keyPart = e.code.slice(5);
  } else if (/^F([1-9]|1[0-9]|2[0-4])$/.test(e.code)) {
    keyPart = e.code;
  } else if (
    [
      "Space",
      "Tab",
      "Backquote",
      "Minus",
      "Equal",
      "BracketLeft",
      "BracketRight",
      "Semicolon",
      "Quote",
      "Comma",
      "Period",
      "Slash",
      "Insert",
      "Delete",
      "Home",
      "End",
    ].includes(e.code)
  ) {
    keyPart = e.code;
  }

  if (!keyPart) return null;
  if (mods.length === 0 && !/^F\d+$/.test(keyPart)) {
    return null;
  }
  return [...mods, keyPart].join("+");
}

let sharedAudioCtx: AudioContext | null = null;

/** Plays a soft two-tone chime for incoming Warframe whispers while reusing a single AudioContext. */
export function playWhisperChime(): void {
  try {
    const AudioCtx =
      window.AudioContext ||
      (window as unknown as { webkitAudioContext: typeof AudioContext }).webkitAudioContext;
    if (!AudioCtx) return;
    if (!sharedAudioCtx || sharedAudioCtx.state === "closed") {
      sharedAudioCtx = new AudioCtx();
    }
    if (sharedAudioCtx.state === "suspended") {
      sharedAudioCtx.resume().catch(() => {});
    }
    const ctx = sharedAudioCtx;
    const now = ctx.currentTime;
    const notes = [660, 880];
    notes.forEach((freq, idx) => {
      const osc = ctx.createOscillator();
      const gain = ctx.createGain();
      osc.type = "sine";
      osc.frequency.setValueAtTime(freq, now + idx * 0.09);
      gain.gain.setValueAtTime(0.001, now + idx * 0.09);
      gain.gain.exponentialRampToValueAtTime(0.08, now + idx * 0.09 + 0.015);
      gain.gain.exponentialRampToValueAtTime(0.0001, now + idx * 0.09 + 0.22);
      osc.connect(gain);
      gain.connect(ctx.destination);
      osc.start(now + idx * 0.09);
      osc.stop(now + idx * 0.09 + 0.24);
    });
  } catch {
    // Audio playback is best-effort
  }
}

/** Formats an ISO timestamp string into a concise local date/time label. */
export function formatTradeTimestamp(iso: string): string {
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso;
  return d.toLocaleString([], {
    month: "short",
    day: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  });
}

/** Formats an ISO timestamp into a compact relative label ("just now", "12m ago", "3h ago", "5d ago"). */
export function formatRelativeTime(iso?: string | null): string | null {
  if (!iso) return null;
  const ts = Date.parse(iso);
  if (!Number.isFinite(ts)) return null;
  const diffSec = Math.max(0, Math.floor((Date.now() - ts) / 1000));
  if (diffSec < 60) return "just now";
  const mins = Math.floor(diffSec / 60);
  if (mins < 60) return `${mins}m ago`;
  const hrs = Math.floor(mins / 60);
  if (hrs < 24) return `${hrs}h ago`;
  const days = Math.floor(hrs / 24);
  if (days < 30) return `${days}d ago`;
  const months = Math.floor(days / 30);
  if (months < 12) return `${months}mo ago`;
  return `${Math.floor(days / 365)}y ago`;
}

export function formatExactDate(iso?: string | null): string | undefined {
  if (!iso) return undefined;
  const d = new Date(iso);
  return Number.isNaN(d.getTime()) ? undefined : d.toLocaleString();
}

/** Strips HTML tags (such as WFM `<p>...</p>` wrappers) and decodes common HTML entities. */
export function stripHtmlToText(raw?: string | null): string {
  if (!raw) return "";
  return raw
    .replace(/<\/p>\s*<p[^>]*>/gi, "\n")
    .replace(/<br\s*\/?>/gi, "\n")
    .replace(/<[^>]+>/g, "")
    .replace(/&amp;/g, "&")
    .replace(/&lt;/g, "<")
    .replace(/&gt;/g, ">")
    .replace(/&quot;/g, '"')
    .replace(/&#39;|&#x27;/g, "'")
    .replace(/&nbsp;/g, " ")
    .trim();
}
