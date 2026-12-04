import { localeOptions, resolveLanguage, setLanguage, useTranslation } from "@end-ship/i18n";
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
import { useCallback, useEffect, useRef, useState } from "react";
import { AddModal } from "./AddModal";
import { DiffModal } from "./DiffModal";
import { GatewaySettingsModal } from "./GatewaySettingsModal";
import { GatewayTable } from "./GatewayTable";
import { ModsModal } from "./ModsModal";
import { ServerInfoModal } from "./ServerInfoModal";
import { SyncFlow } from "./SyncFlow";
import {
  type GatewayRow,
  type LocaleState,
  type ProgressEvent,
  type Status,
  api,
  displayName,
  errorMessage,
} from "./api";

export type Dialog =
  | { kind: "add" }
  | { kind: "app-settings" }
  | { kind: "mods"; key: string }
  | { kind: "gw-settings"; key: string }
  | { kind: "server"; key: string }
  | { kind: "sync"; key: string; mode: "sync" | "launch" }
  | { kind: "diff"; key: string; launchAfter: boolean };

export function App() {
  const { t } = useTranslation("client");
  return (
    <ToastProvider closeLabel={t("common.close")}>
      <Main />
    </ToastProvider>
  );
}

const RECHECK_MS = 60_000;
const FLASH_MS = 1300;

function Main() {
  const { t } = useTranslation("client");
  const toast = useToast();
  const [rows, setRows] = useState<GatewayRow[] | null>(null);
  const [status, setStatus] = useState<Record<string, Status>>({});
  const [progress, setProgress] = useState<Record<string, ProgressEvent>>({});
  const [preparing, setPreparing] = useState<ReadonlySet<string>>(new Set());
  const [flash, setFlash] = useState<ReadonlySet<string>>(new Set());
  const [dialog, setDialog] = useState<Dialog | null>(null);
  const [update, setUpdate] = useState<{ version: string; url: string } | null>(null);
  const [locale, setLocale] = useState<LocaleState | null>(null);
  const { theme, systemDark, setTheme } = useTheme();
  const { motion, setMotion } = useMotion();
  const statusOf = useRef<Record<string, Promise<Status>>>({});

  const fail = useCallback((e: unknown) => toast.error(errorMessage(t, e)), [toast, t]);

  const applyLocale = useCallback((l: LocaleState) => {
    setLocale(l);
    return setLanguage(resolveLanguage(l.setting, l.system));
  }, []);
  useEffect(() => {
    api
      .getLocale()
      .then(applyLocale)
      .catch(() => {});
  }, [applyLocale]);
  useEffect(() => {
    api
      .updateAvailable()
      .then(setUpdate)
      .catch(() => {});
  }, []);

  const highlight = useCallback((key: string) => {
    setFlash((s) => new Set(s).add(key));
    setTimeout(
      () =>
        setFlash((s) => {
          const n = new Set(s);
          n.delete(key);
          return n;
        }),
      FLASH_MS,
    );
  }, []);

  const load = useCallback(async () => {
    const list = await api.list();
    setRows(list);
    for (const r of list) {
      const p = api
        .status(r.key)
        .catch((): Status => ({ kind: "unreachable", count: 0, message: null }));
      statusOf.current[r.key] = p;
      p.then((s) => {
        setStatus((m) => {
          if (m[r.key] && m[r.key]?.kind !== s.kind) highlight(r.key);
          return { ...m, [r.key]: s };
        });
        // Gateway で表示名が変わっていたら、一覧にもすぐ反映する
        const name = s.server_name;
        if (name && name !== r.server_name)
          setRows((rs) =>
            rs ? rs.map((x) => (x.key === r.key ? { ...x, server_name: name } : x)) : rs,
          );
      });
    }
    return list;
  }, [highlight]);

  useEffect(() => {
    load().catch(fail);
    const un = api.onProgress((e) => setProgress((m) => ({ ...m, [e.key]: e })));
    const recheck = () => {
      if (document.visibilityState === "visible") load().catch(() => {});
    };
    const timer = setInterval(recheck, RECHECK_MS);
    window.addEventListener("focus", recheck);
    return () => {
      un.then((f) => f());
      clearInterval(timer);
      window.removeEventListener("focus", recheck);
    };
  }, [load, fail]);

  const close = useCallback(() => {
    setDialog(null);
    load().catch(fail);
  }, [load, fail]);

  const begin = useCallback((key: string, phase: string) => {
    // 最初の進み具合が届く前から、その行を処理中として扱う
    setProgress((m) => ({
      ...m,
      [key]: { key, phase, done: 0, total: 0, file: null, files_done: 0, files_total: 0 },
    }));
  }, []);
  const end = useCallback((key: string) => {
    setProgress((m) => {
      const { [key]: _, ...rest } = m;
      return rest;
    });
  }, []);

  /** 手元の構成で起動する */
  const launch = useCallback(
    (key: string) => {
      begin(key, "launching");
      api
        .launch(key, false)
        .catch(fail)
        .finally(() => {
          end(key);
          load().catch(fail);
        });
    },
    [begin, end, fail, load],
  );

  /** 確認した計画で同期する。続けて起動するなら、差分の選択のあとに起動する */
  const runSync = useCallback(
    (key: string, thenLaunch: boolean) => {
      setDialog(null);
      begin(key, "download");
      api
        .syncGateway(key)
        .then((r) => {
          end(key);
          if (r.jvm_args_change) {
            const join = (kind: string) =>
              r.jvm_args_change?.diff
                .filter((x) => x.kind === kind)
                .map((x) => x.token)
                .join(" ") ?? "";
            toast.success(
              t(r.jvm_args_overridden ? "sync.jvmChangedOverridden" : "sync.jvmChanged", {
                added: join("added") || "—",
                removed: join("removed") || "—",
              }),
            );
          }
          if (r.conflicts) setDialog({ kind: "diff", key, launchAfter: thenLaunch });
          else if (thenLaunch) launch(key);
          else {
            highlight(key);
            load().catch(fail);
          }
        })
        .catch((e) => {
          end(key);
          fail(e);
          load().catch(fail);
        });
    },
    [begin, end, launch, highlight, fail, load, toast, t],
  );

  const play = useCallback(
    async (key: string) => {
      // 状態の確認中に押したときは、確認が済んでから決める
      const s = await (statusOf.current[key] ?? Promise.resolve(undefined));
      if (s?.kind === "changes") setDialog({ kind: "sync", key, mode: "launch" });
      else launch(key);
    },
    [launch],
  );

  const name = (key: string) => {
    const r = rows?.find((x) => x.key === key);
    return r ? displayName(r) : "";
  };

  return (
    <div className="app">
      <TopBar
        logo={<img src="/icon.svg" alt="" width={28} height={28} />}
        title={t("common:product.client")}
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
          {t("update.available", { version: update.version })}{" "}
          <span className="mono">{update.url}</span>
        </p>
      )}
      <ListHead title={t("gateways.title")}>
        <IconButton
          icon="plus"
          label={t("gateways.add")}
          align="end"
          onClick={() => setDialog({ kind: "add" })}
        />
      </ListHead>
      {rows && rows.length === 0 && (
        <EmptyState
          text={t("gateways.empty")}
          addLabel={t("gateways.add")}
          onAdd={() => setDialog({ kind: "add" })}
        />
      )}
      {rows && rows.length > 0 && (
        <GatewayTable
          rows={rows}
          status={status}
          progress={progress}
          preparing={preparing}
          flash={flash}
          onOpen={setDialog}
          onSync={(key) => setDialog({ kind: "sync", key, mode: "sync" })}
          onPlay={play}
        />
      )}
      {dialog?.kind === "add" && (
        <AddModal
          onClose={close}
          onAdded={(key) => {
            load()
              .then(() => highlight(key))
              .catch(fail);
          }}
        />
      )}
      {dialog?.kind === "app-settings" && locale && (
        <SettingsModal
          title={t("common:settings.title")}
          closeLabel={t("common.close")}
          onClose={() => setDialog(null)}
          language={{
            label: t("common:settings.language"),
            value: locale.setting,
            options: localeOptions(locale.system),
            onChange: (v) => api.setLocale(v).then(applyLocale).catch(fail),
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
      {dialog?.kind === "mods" && (
        <ModsModal gwKey={dialog.key} name={name(dialog.key)} onClose={close} />
      )}
      {dialog?.kind === "gw-settings" && (
        <GatewaySettingsModal gwKey={dialog.key} onClose={close} />
      )}
      {dialog?.kind === "server" && <ServerInfoModal gwKey={dialog.key} onClose={close} />}
      {dialog?.kind === "sync" && (
        <SyncFlow
          gwKey={dialog.key}
          mode={dialog.mode}
          onClose={close}
          onPreparing={(on) =>
            setPreparing((s) => {
              const n = new Set(s);
              if (on) n.add(dialog.key);
              else n.delete(dialog.key);
              return n;
            })
          }
          onSync={(thenLaunch) => runSync(dialog.key, thenLaunch)}
          onLaunch={() => {
            const key = dialog.key;
            setDialog(null);
            launch(key);
          }}
          onError={fail}
        />
      )}
      {dialog?.kind === "diff" && (
        <DiffModal
          gwKey={dialog.key}
          onLater={() => {
            // あとで: 自分の版のまま続け、差分は次の機会に選ぶ
            const { key, launchAfter } = dialog;
            setDialog(null);
            if (launchAfter) launch(key);
            else load().catch(fail);
          }}
          onDone={() => {
            const { key, launchAfter } = dialog;
            setDialog(null);
            if (launchAfter) launch(key);
            else {
              highlight(key);
              load().catch(fail);
            }
          }}
        />
      )}
    </div>
  );
}
