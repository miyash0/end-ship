import i18next, { type i18n } from "i18next";
import { initReactI18next } from "react-i18next";
import enClient from "../locales/en/client.json";
import enCommon from "../locales/en/common.json";
import enServer from "../locales/en/server.json";
import jaClient from "../locales/ja/client.json";
import jaCommon from "../locales/ja/common.json";
import jaServer from "../locales/ja/server.json";

export const namespaces = ["common", "client", "server"] as const;

/** 表示の言語の設定。auto は実行環境の言語に従う */
export type Locale = "auto" | "ja" | "en";
/** 実際に表示する言語 */
export type Language = "ja" | "en";

export const locales: readonly Locale[] = ["auto", "ja", "en"];

/** 言語の名前（その言語自身で書く） */
export const languageNames: Record<Language, string> = { ja: "日本語", en: "English" };

/** 言語タグ（例: ja-JP、en_US.UTF-8）の言語の部分で決める。日本語以外は英語 */
export function languageOf(tag: string | null | undefined): Language {
  const lang = (tag ?? "").split(/[-_.@]/)[0]?.toLowerCase();
  return lang === "ja" ? "ja" : "en";
}

/** 設定と実行環境の言語から、表示する言語を決める */
export function resolveLanguage(setting: Locale, system: string | null | undefined): Language {
  return setting === "auto" ? languageOf(system) : setting;
}

export function isLocale(v: unknown): v is Locale {
  return typeof v === "string" && (locales as readonly string[]).includes(v);
}

/** 言語のプルダウンの選択肢。言語の名前はその言語自身で書き、auto には今使う言語を添える */
export function localeOptions(system: Language): { value: Locale; label: string }[] {
  return locales.map((l) => ({
    value: l,
    label:
      l === "auto"
        ? i18next.t("common:locale.auto", { language: languageNames[system] })
        : languageNames[l],
  }));
}

/** 初期化済みならそのインスタンスを返す。言語を省くとブラウザの言語に従う */
export function initI18n(lng: Language = languageOf(globalThis.navigator?.language)): i18n {
  if (!i18next.isInitialized) {
    i18next.use(initReactI18next).init({
      lng,
      fallbackLng: "en",
      supportedLngs: ["ja", "en"],
      ns: namespaces,
      defaultNS: "common",
      resources: {
        ja: { common: jaCommon, client: jaClient, server: jaServer },
        en: { common: enCommon, client: enClient, server: enServer },
      },
      interpolation: { escapeValue: false },
      initAsync: false,
    });
    setDocumentLang(lng);
  }
  return i18next;
}

/** 表示の言語を変える */
export async function setLanguage(lng: Language): Promise<void> {
  if (i18next.language !== lng) await i18next.changeLanguage(lng);
  setDocumentLang(lng);
}

function setDocumentLang(lng: Language) {
  if (typeof document !== "undefined") document.documentElement.lang = lng;
}

export { useTranslation } from "react-i18next";
