import "@end-ship/ui/tokens.css";
import "@end-ship/ui/components.css";
import "./client.css";
import { initI18n } from "@end-ship/i18n";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";

initI18n();

const root = document.getElementById("root");
if (!root) throw new Error("#root not found");
createRoot(root).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
