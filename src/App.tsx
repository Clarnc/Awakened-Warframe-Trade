import { DashboardView } from "./components/DashboardView";
import { DebugBorderView } from "./components/DebugBorderView";
import { OverlayView } from "./components/OverlayView";
import { RelicOverlayView } from "./components/RelicOverlayView";

export default function App() {
  const hash = window.location.hash;
  if (hash === "#overlay") return <OverlayView />;
  if (hash === "#debug-border") return <DebugBorderView />;
  if (hash === "#relic-overlay") return <RelicOverlayView />;
  return <DashboardView />;
}
