import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { getAppSettings, getLatestRelicRewards, isTauriRuntime } from "../api/tauri";
import type { AppSettings, RelicOverlayPayload } from "../types/models";
import { applyAppTheme } from "../utils/dashboardHelpers";

/** Pure TypeScript controller for the click-through Void Fissure Relic Reward overlay. */
export function useRelicOverlayController() {
  const [payload, setPayload] = useState<RelicOverlayPayload | null>(null);
  const inTauri = isTauriRuntime();

  useEffect(() => {
    document.documentElement.classList.add("overlay-mode");
    document.body.classList.add("overlay-mode");
    return () => {
      document.documentElement.classList.remove("overlay-mode");
      document.body.classList.remove("overlay-mode");
    };
  }, []);

  useEffect(() => {
    if (!inTauri) return;
    getAppSettings()
      .then((s) =>
        applyAppTheme(s.theme, { bg: s.customThemeBg, accent: s.customThemeAccent }),
      )
      .catch(() => {});
    getLatestRelicRewards()
      .then((latest) => {
        if (latest) setPayload(latest);
      })
      .catch(() => {});
    const unlisten = listen<RelicOverlayPayload>("relic:rewards", (event) => {
      setPayload(event.payload);
    });
    const unlistenSettings = listen<AppSettings>("settings:updated", (event) => {
      applyAppTheme(event.payload.theme, {
        bg: event.payload.customThemeBg,
        accent: event.payload.customThemeAccent,
      });
    });
    return () => {
      unlisten.then((fn) => fn());
      unlistenSettings.then((fn) => fn());
    };
  }, [inTauri]);

  return { payload };
}
