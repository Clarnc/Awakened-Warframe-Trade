import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { isTauriRuntime } from "../api/tauri";
import type { DebugBorderPayload } from "../types/models";

/** Pure TypeScript controller for the transparent OCR Debug Border overlay. */
export function useDebugBorderController() {
  const [info, setInfo] = useState<DebugBorderPayload | null>(null);

  useEffect(() => {
    document.documentElement.classList.add("overlay-mode");
    document.body.classList.add("overlay-mode");
    return () => {
      document.documentElement.classList.remove("overlay-mode");
      document.body.classList.remove("overlay-mode");
    };
  }, []);

  useEffect(() => {
    if (!isTauriRuntime()) return;
    const unlisten = listen<DebugBorderPayload>("debug-border:update", (event) => {
      setInfo(event.payload);
    });
    return () => {
      unlisten.then((fn) => fn());
    };
  }, []);

  return {
    info,
    width: info?.width ?? 720,
    height: info?.height ?? 680,
  };
}
