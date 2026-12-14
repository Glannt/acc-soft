import { StrictMode } from "react";
import { createRoot } from "react-dom/client";

import App from "./App";
import { LicenseProvider } from "./lib/useLicense";
import { TooltipProvider } from "./components/ui/tooltip";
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
      </TooltipProvider>
    </LicenseProvider>
  </StrictMode>,
);
