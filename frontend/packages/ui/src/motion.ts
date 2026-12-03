import { useCallback, useEffect, useRef, useState } from "react";

/** 視差効果を減らす設定。auto は OS の設定（prefers-reduced-motion）に従う */
export type Motion = "auto" | "reduce" | "full";

export const motions: readonly Motion[] = ["auto", "reduce", "full"];

const KEY = "end-ship.motion";

export function loadMotion(): Motion {
  try {
    const v = globalThis.localStorage?.getItem(KEY);
    return v === "reduce" || v === "full" ? v : "auto";
  } catch {
    return "auto";
  }
}

function saveMotion(m: Motion) {
  try {
    if (m === "auto") globalThis.localStorage?.removeItem(KEY);
    else globalThis.localStorage?.setItem(KEY, m);
  } catch {
    // 保存できなくても、この画面では反映する
  }
}

/** ルート要素に反映する。auto は属性を外し、tokens.css の prefers-reduced-motion に任せる */
export function applyMotion(m: Motion) {
  if (typeof document === "undefined") return;
  const root = document.documentElement;
  if (m === "auto") delete root.dataset.motion;
  else root.dataset.motion = m;
}

/** 描画の前に呼ぶ */
export function initMotion() {
  applyMotion(loadMotion());
}

export function useMotion(): { motion: Motion; setMotion: (m: Motion) => void } {
  const [motion, setState] = useState<Motion>(loadMotion);
  const setMotion = useCallback((m: Motion) => {
    saveMotion(m);
    applyMotion(m);
    setState(m);
  }, []);
  return { motion, setMotion };
}

/**
 * 待ちの表示の出し入れ。on になって delay を過ぎたら出し、
 * 出してから minHold の間は出しておく（ちらつきを防ぐ）
 */
export function useDelayedFlag(on: boolean, delay = 400, minHold = 500): boolean {
  const [shown, setShown] = useState(false);
  const since = useRef(0);
  useEffect(() => {
    if (on && !shown) {
      const t = setTimeout(() => {
        since.current = Date.now();
        setShown(true);
      }, delay);
      return () => clearTimeout(t);
    }
    if (!on && shown) {
      const t = setTimeout(
        () => setShown(false),
        Math.max(0, minHold - (Date.now() - since.current)),
      );
      return () => clearTimeout(t);
    }
  }, [on, shown, delay, minHold]);
  return shown;
}
