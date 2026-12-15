import { StrictMode } from "react";
import { createRoot } from "react-dom/client";

import App from "./App";
import { LicenseProvider } from "./lib/useLicense";
import { TooltipProvider } from "./components/ui/tooltip";
import { Toaster } from "./components/ui/sonner";
// Be Vietnam Pro, bundled with the app (works offline); each file covers Vietnamese.
import "@fontsource/be-vietnam-pro/400.css";
import "@fontsource/be-vietnam-pro/500.css";
import "@fontsource/be-vietnam-pro/600.css";
import "@fontsource/be-vietnam-pro/700.css";
import "./app.css";

const container = document.getElementById("root");

if (!container) {
  throw new Error("missing #root element");
}

createRoot(container).render(
  <StrictMode>
    <LicenseProvider>
      <TooltipProvider delayDuration={400}>
        <App />
        {/* Owner 15/12/2026: a toast closes by itself after 3 s (paused while hovered), or from its Đóng button. */}
        <Toaster position="bottom-right" richColors duration={3000} />
      </TooltipProvider>
    </LicenseProvider>
  </StrictMode>,
);
