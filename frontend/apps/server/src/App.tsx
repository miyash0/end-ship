import type { UpdateInfo } from "@end-ship/api-types";
import {
  type Locale,
  isLocale,
  languageOf,
  localeOptions,
  resolveLanguage,
  setLanguage,
  useTranslation,
} from "@end-ship/i18n";
import { LanguageSelect, ThemeToggle, nextTheme, useTheme } from "@end-ship/ui";
import { useCallback, useEffect, useState } from "react";
import { ServerDetail } from "./ServerDetail";
import { ServerList } from "./ServerList";
import { ApiError, api, login } from "./api";

export type View = { kind: "list" } | { kind: "detail"; id: string };

export function App() {
  const { t } = useTranslation("server");
  const [view, setView] = useState<View>({ kind: "list" });
  const [ready, setReady] = useState(false);
  // 言語を変えても訳し直せるよう、訳すものはキーで持つ
  const [error, setError] = useState<{ key: string } | { raw: string } | null>(null);
  const [update, setUpdate] = useState<UpdateInfo | null>(null);
  // Gateway の設定（CLI と共有する）。auto はブラウザの言語に従う
  const [locale, setLocale] = useState<Locale | null>(null);
  const { theme, systemDark, setTheme } = useTheme();
  const system = languageOf(navigator.language);
  const applyLocale = useCallback(
    (l: unknown) => {
      if (!isLocale(l)) return;
      setLocale(l);
      return setLanguage(resolveLanguage(l, system));
    },
    [system],
  );
  useEffect(() => {
    login()
      .then(() => {
        setReady(true);
        api
          .config()
          .then((c) => applyLocale(c.locale))
          .catch(() => {});
        api
          .releaseInfo()
          .then(setUpdate)
          .catch(() => {});
      })
      .catch((e) => {
        setError(
          e instanceof ApiError && e.status === 401
            ? { key: "common.loginExpired" }
            : { raw: String(e) },
        );
        setReady(true);
      });
  }, [applyLocale]);
  return (
    <div className="wrap">
      <div className="top">
        <strong>{t("common:product.server")}</strong>
        {update && (
          <span className="s muted">
            {t("common.update", { version: update.version })}{" "}
            <a href={update.url} target="_blank" rel="noreferrer">
              {update.url}
            </a>
          </span>
        )}
        <span className="top-end">
          {locale && (
            <LanguageSelect
              value={locale}
              options={localeOptions(system)}
              label={t("common:locale.label")}
              onChange={(v) =>
                api
                  .setConfig("locale", v)
                  .then((c) => applyLocale(c.locale))
                  .catch((e) => setError({ raw: String(e) }))
              }
            />
          )}
          <ThemeToggle
            theme={theme}
            systemDark={systemDark}
            label={t("common:theme.label", { theme: t(`common:theme.${theme}`) })}
            onClick={() => setTheme(nextTheme(theme))}
          />
        </span>
      </div>
      <div className="body">
        {error && <p className="error">{"key" in error ? t(error.key) : error.raw}</p>}
        {ready && view.kind === "list" && (
          <ServerList onOpen={(id) => setView({ kind: "detail", id })} />
        )}
        {ready && view.kind === "detail" && (
          <ServerDetail id={view.id} onBack={() => setView({ kind: "list" })} />
        )}
      </div>
    </div>
  );
}
