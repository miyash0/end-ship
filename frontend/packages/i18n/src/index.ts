import i18next, { type i18n } from "i18next";
import { initReactI18next } from "react-i18next";
import client from "../locales/ja/client.json";
import common from "../locales/ja/common.json";
import server from "../locales/ja/server.json";

export const namespaces = ["common", "client", "server"] as const;

/** UI の言語は日本語のみ（v1）。初期化済みならそのインスタンスを返す */
export function initI18n(): i18n {
  if (!i18next.isInitialized) {
    i18next.use(initReactI18next).init({
      lng: "ja",
      fallbackLng: "ja",
      ns: namespaces,
      defaultNS: "common",
      resources: { ja: { common, client, server } },
      interpolation: { escapeValue: false },
      initAsync: false,
    });
  }
  return i18next;
}

export { useTranslation } from "react-i18next";
