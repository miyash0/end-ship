import "@end-ship/ui/tokens.css";
import "@end-ship/ui/components.css";
import "./client.css";
import { initI18n } from "@end-ship/i18n";
import { initMotion, initTheme } from "@end-ship/ui";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";

if (import.meta.env.DEV && !("__TAURI_INTERNALS__" in window)) {
  const { installMockIPC } = await import("./mock/ipc");
  installMockIPC();
}

initI18n();
// 保存したテーマで最初から描く（一瞬だけ別の色になるのを防ぐ）
initTheme();
initMotion();

const root = document.getElementById("root");
if (!root) throw new Error("#root not found");
createRoot(root).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
