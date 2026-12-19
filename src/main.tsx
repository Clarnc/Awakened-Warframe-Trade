import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import "./styles.css";
import { applyAppTheme, loadCachedAppThemeState } from "./utils/dashboardHelpers";

// Apply cached theme immediately before React mounts to prevent any flash.
const cachedTheme = loadCachedAppThemeState();
applyAppTheme(cachedTheme.theme, cachedTheme.custom);

// Disable the browser right-click context menu ("Back / Refresh / Save as / Print / More tools")
// and browser DevTools / navigation shortcuts inside the desktop app.
window.addEventListener(
  "contextmenu",
  (e) => {
    e.preventDefault();
  },
  { capture: true },
);

window.addEventListener(
  "keydown",
  (e) => {
    const key = e.key.toLowerCase();
    const ctrlOrMeta = e.ctrlKey || e.metaKey;
    const isDevTools =
      e.key === "F12" ||
      (ctrlOrMeta && e.shiftKey && (key === "i" || key === "j" || key === "c")) ||
      (ctrlOrMeta && key === "u");
    const isBrowserAction =
      e.key === "F5" ||
      (ctrlOrMeta && (key === "r" || key === "p" || key === "s")) ||
      (e.altKey && (e.key === "ArrowLeft" || e.key === "ArrowRight"));
    if (isDevTools || isBrowserAction) {
      e.preventDefault();
      e.stopPropagation();
    }
  },
  { capture: true },
);

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>,
);
