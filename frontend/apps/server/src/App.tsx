import type { ConfigResponse, GatewaySummary, UpdateInfo } from "@end-ship/api-types";
import {
  type Locale,
  isLocale,
  languageOf,
  localeOptions,
  resolveLanguage,
  setLanguage,
  useTranslation,
} from "@end-ship/i18n";
import {
  EmptyState,
  IconButton,
  ListHead,
  type Motion,
  SettingsModal,
  ThemeToggle,
  ToastProvider,
  TopBar,
  nextTheme,
  useMotion,
  useTheme,
  useToast,
} from "@end-ship/ui";
import { useCallback, useEffect, useState } from "react";
import { CodeModal } from "./CodeModal";
import { ConnectModal } from "./ConnectModal";
import { FilesModal } from "./FilesModal";
import { ModsModal } from "./ModsModal";
import { PublishModal } from "./PublishModal";
import { RegSettingsModal } from "./RegSettingsModal";
import { RegisterModal } from "./RegisterModal";
import { ServerTable } from "./ServerTable";
import { ApiError, api, login } from "./api";
import { errorText } from "./util";

export type Dialog =
  | { kind: "register" }
  | { kind: "code"; code: string }
  | { kind: "app-settings" }
  | { kind: "mods"; id: string }
  | { kind: "files"; id: string }
  | { kind: "connect"; id: string }
  | { kind: "publish"; id: string }
  | { kind: "settings"; id: string };

export function App() {
  const { t } = useTranslation("server");
  return (
    <ToastProvider closeLabel={t("common.close")}>
      <Main />
    </ToastProvider>
  );
}

const FLASH_MS = 1300;

function Main() {
  const { t } = useTranslation("server");
  const toast = useToast();
  const [ready, setReady] = useState(false);
  const [rows, setRows] = useState<GatewaySummary[] | null>(null);
  const [untracked, setUntracked] = useState<Record<string, number>>({});
  const [config, setConfig] = useState<ConfigResponse | null>(null);
  const [update, setUpdate] = useState<UpdateInfo | null>(null);
  const [flash, setFlash] = useState<ReadonlySet<string>>(new Set());
  const [dialog, setDialog] = useState<Dialog | null>(null);
  const [locale, setLocale] = useState<Locale | null>(null);
  const [loginError, setLoginError] = useState(false);
  const { theme, systemDark, setTheme } = useTheme();
  const { motion, setMotion } = useMotion();
  const system = languageOf(navigator.language);

  const fail = useCallback((e: unknown) => toast.error(errorText(t, e)), [toast, t]);

  const applyLocale = useCallback(
    (l: unknown) => {
      if (!isLocale(l)) return;
      setLocale(l);
      return setLanguage(resolveLanguage(l, system));
    },
    [system],
  );

  const highlight = useCallback((id: string) => {
    setFlash((s) => new Set(s).add(id));
    setTimeout(
      () =>
        setFlash((s) => {
          const n = new Set(s);
          n.delete(id);
          return n;
        }),
      FLASH_MS,
    );
  }, []);

  const load = useCallback(async () => {
    const [list, cfg] = await Promise.all([api.list(), api.config()]);
    setRows(list);
    setConfig(cfg);
    for (const r of list)
      api
        .untracked(r.gateway_id)
        .then((u) => setUntracked((m) => ({ ...m, [r.gateway_id]: u.files.length })))
        .catch(() => setUntracked((m) => ({ ...m, [r.gateway_id]: 0 })));
    return cfg;
  }, []);

  useEffect(() => {
    login()
      .then(() => load())
      .then((cfg) => applyLocale(cfg.locale))
      .catch((e) => {
        if (e instanceof ApiError && e.status === 401) setLoginError(true);
        else fail(e);
      })
      .finally(() => setReady(true));
    api
      .releaseInfo()
      .then(setUpdate)
      .catch(() => {});
  }, [load, applyLocale, fail]);

  const refresh = useCallback(
    (id?: string) =>
      load()
        .then(() => {
          if (id) highlight(id);
        })
        .catch(fail),
    [load, highlight, fail],
  );
  const close = useCallback(() => {
    setDialog(null);
    refresh();
  }, [refresh]);

  const row = (id: string) => rows?.find((r) => r.gateway_id === id);
  const opened = dialog && "id" in dialog ? row(dialog.id) : undefined;

  return (
    <div className="app">
      <TopBar
        logo={<img src="/icon.svg" alt="" width={28} height={28} />}
        title={t("common:product.server")}
      >
        <ThemeToggle
          theme={theme}
          systemDark={systemDark}
          label={t("common:theme.label", { theme: t(`common:theme.${theme}`) })}
          onClick={() => setTheme(nextTheme(theme))}
        />
        <IconButton
          icon="settings"
          label={t("common:settings.button")}
          align="end"
          onClick={() => setDialog({ kind: "app-settings" })}
        />
      </TopBar>
      {update && (
        <p className="notice-row s">
          {t("common.update", { version: update.version })}{" "}
          <a href={update.url} target="_blank" rel="noreferrer">
            {update.url}
          </a>
        </p>
      )}
      <ListHead title={t("servers.title")}>
        <IconButton
          icon="plus"
          label={t("servers.add")}
          align="end"
          disabled={!ready || loginError}
          onClick={() => setDialog({ kind: "register" })}
        />
      </ListHead>
      {loginError && (
        <p className="error body-note" role="alert">
          {t("common.loginExpired")}
        </p>
      )}
      {rows && rows.length === 0 && (
        <EmptyState
          text={t("servers.empty")}
          addLabel={t("servers.add")}
          onAdd={() => setDialog({ kind: "register" })}
        />
      )}
      {rows && rows.length > 0 && (
        <ServerTable
          rows={rows}
          untracked={untracked}
          publicUrlSet={Boolean(config?.public_url)}
          flash={flash}
          onOpen={setDialog}
        />
      )}
      {dialog?.kind === "register" && (
        <RegisterModal
          publicUrl={config?.public_url ?? null}
          onClose={() => setDialog(null)}
          onDone={(code, id) => {
            setDialog({ kind: "code", code });
            refresh(id);
          }}
        />
      )}
      {dialog?.kind === "code" && <CodeModal code={dialog.code} onClose={close} />}
      {dialog?.kind === "app-settings" && locale && (
        <SettingsModal
          title={t("common:settings.title")}
          closeLabel={t("common.close")}
          onClose={() => setDialog(null)}
          language={{
            label: t("common:settings.language"),
            value: locale,
            options: localeOptions(system),
            onChange: (v) =>
              api
                .setConfig("locale", v)
                .then((c) => applyLocale(c.locale))
                .catch(fail),
          }}
          motion={{
            label: t("common:settings.motion"),
            value: motion,
            options: (["auto", "reduce", "full"] as Motion[]).map((m) => ({
              value: m,
              label: t(
                `common:settings.motion${m === "auto" ? "Auto" : m === "reduce" ? "Reduce" : "Full"}`,
              ),
            })),
            onChange: setMotion,
          }}
        />
      )}
      {dialog?.kind === "mods" && opened && (
        <ModsModal
          id={opened.gateway_id}
          name={opened.display_name}
          onClose={close}
          onChanged={() => refresh(opened.gateway_id)}
        />
      )}
      {dialog?.kind === "files" && opened && (
        <FilesModal
          id={opened.gateway_id}
          name={opened.display_name}
          onClose={close}
          onChanged={() => refresh(opened.gateway_id)}
        />
      )}
      {dialog?.kind === "connect" && opened && (
        <ConnectModal
          summary={opened}
          publicUrl={config?.public_url ?? null}
          onClose={close}
          onSaved={() => refresh()}
          onCode={(code) => {
            setDialog({ kind: "code", code });
            refresh(opened.gateway_id);
          }}
        />
      )}
      {dialog?.kind === "publish" && opened && (
        <PublishModal
          summary={opened}
          onClose={close}
          onDone={() => {
            setDialog(null);
            refresh(opened.gateway_id);
          }}
        />
      )}
      {dialog?.kind === "settings" && opened && (
        <RegSettingsModal
          summary={opened}
          onClose={close}
          onChanged={() => refresh()}
          onDeleted={() => {
            setDialog(null);
            refresh();
          }}
        />
      )}
    </div>
  );
}
