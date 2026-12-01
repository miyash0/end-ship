import { useCallback, useEffect, useState } from "react";

/** カラーテーマ。auto は OS の設定（prefers-color-scheme）に従う */
export type Theme = "auto" | "light" | "dark";

/** クリックごとに切り替える順 */
export const themes: readonly Theme[] = ["auto", "light", "dark"];

const KEY = "end-ship.theme";
/** 切り替えた瞬間だけ色にトランジションを掛ける時間（components.css と合わせる） */
const SWITCH_MS = 300;

export function nextTheme(t: Theme): Theme {
  return themes[(themes.indexOf(t) + 1) % themes.length] ?? "auto";
}

export function loadTheme(): Theme {
  try {
    const v = globalThis.localStorage?.getItem(KEY);
    return v === "light" || v === "dark" ? v : "auto";
  } catch {
    return "auto";
  }
}

function saveTheme(t: Theme) {
  try {
    if (t === "auto") globalThis.localStorage?.removeItem(KEY);
    else globalThis.localStorage?.setItem(KEY, t);
  } catch {
    // 保存できなくても、この画面では切り替える
  }
}

function media(query: string): MediaQueryList | null {
  return typeof window !== "undefined" && typeof window.matchMedia === "function"
    ? window.matchMedia(query)
    : null;
}

/** ルート要素に反映する。auto は属性を外し、tokens.css の prefers-color-scheme に任せる */
export function applyTheme(t: Theme, animate = false) {
  if (typeof document === "undefined") return;
  const root = document.documentElement;
  if (animate && !media("(prefers-reduced-motion: reduce)")?.matches) {
    root.classList.add("theme-switching");
    window.setTimeout(() => root.classList.remove("theme-switching"), SWITCH_MS + 50);
  }
  if (t === "auto") delete root.dataset.theme;
  else root.dataset.theme = t;
}

/** 描画の前に呼ぶ（保存したテーマで最初から描くため） */
export function initTheme() {
  applyTheme(loadTheme());
}

/** 今のテーマと OS がダークかどうか。切り替えると保存して反映する */
export function useTheme(): { theme: Theme; systemDark: boolean; setTheme: (t: Theme) => void } {
  const [theme, setState] = useState<Theme>(loadTheme);
  const [systemDark, setSystemDark] = useState(
    () => media("(prefers-color-scheme: dark)")?.matches ?? false,
  );
  useEffect(() => {
    const m = media("(prefers-color-scheme: dark)");
    if (!m) return;
    const on = (e: MediaQueryListEvent) => setSystemDark(e.matches);
    m.addEventListener("change", on);
    return () => m.removeEventListener("change", on);
  }, []);
  const setTheme = useCallback((t: Theme) => {
    saveTheme(t);
    applyTheme(t, true);
    setState(t);
  }, []);
  return { theme, systemDark, setTheme };
}
