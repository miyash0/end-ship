import { useTranslation } from "@end-ship/i18n";
import { IconButton } from "@end-ship/ui";
import { useCallback, useEffect, useState } from "react";
import { AddModal } from "./AddModal";
import { ChangesModal } from "./ChangesModal";
import { DiffModal } from "./DiffModal";
import { GatewaySettingsModal } from "./GatewaySettingsModal";
import { GatewayTable } from "./GatewayTable";
import { LaunchFlow } from "./LaunchFlow";
import { ModInspector, type ModTab } from "./ModInspector";
import { ServerInspector } from "./ServerInspector";
import {
  type GatewayRow,
  type ProgressEvent,
  type Status,
  api,
  displayName,
  errorMessage,
} from "./api";

export type Dialog =
  | { kind: "add" }
  | { kind: "changes"; key: string }
  | { kind: "mods"; key: string; tab: ModTab }
  | { kind: "launch"; key: string }
  | { kind: "diff"; key: string }
  | { kind: "settings"; key: string }
  | { kind: "server"; key: string };

export function App() {
  const { t } = useTranslation("client");
  const [rows, setRows] = useState<GatewayRow[] | null>(null);
  const [status, setStatus] = useState<Record<string, Status>>({});
  const [progress, setProgress] = useState<Record<string, ProgressEvent>>({});
  const [dialog, setDialog] = useState<Dialog | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [update, setUpdate] = useState<{ version: string; url: string } | null>(null);
  useEffect(() => {
    api
      .updateAvailable()
      .then(setUpdate)
      .catch(() => {});
  }, []);

  const load = useCallback(async () => {
    const list = await api.list();
    setRows(list);
    for (const r of list) {
      api
        .status(r.key)
        .then((s) => {
          setStatus((m) => ({ ...m, [r.key]: s }));
          // Gateway で表示名が変わっていたら、一覧にもすぐ反映する
          const name = s.server_name;
          if (name && name !== r.server_name)
            setRows((rs) =>
              rs ? rs.map((x) => (x.key === r.key ? { ...x, server_name: name } : x)) : rs,
            );
        })
        .catch(() =>
          setStatus((m) => ({ ...m, [r.key]: { kind: "unreachable", count: 0, message: null } })),
        );
    }
  }, []);

  useEffect(() => {
    load().catch((e) => setError(String(e)));
    const un = api.onProgress((e) => setProgress((m) => ({ ...m, [e.key]: e })));
    return () => {
      un.then((f) => f());
    };
  }, [load]);

  const close = useCallback(() => {
    setDialog(null);
    load().catch((e) => setError(String(e)));
  }, [load]);
  const started = useCallback((key: string) => {
    setDialog(null);
    // 最初の進捗が届く前から、その行を同期中として扱う
    setProgress((m) => ({
      ...m,
      [key]: { key, phase: "download", done: 0, total: 0, file: null },
    }));
  }, []);
  const finished = useCallback(
    (key: string) => {
      setProgress((m) => {
        const { [key]: _, ...rest } = m;
        return rest;
      });
      load().catch((e) => setError(String(e)));
    },
    [load],
  );

  return (
    <div className="app">
      <div className="main">
        <div className="head">
          <h1>{t("gateways.title")}</h1>
          <IconButton
            icon="plus"
            label={t("gateways.add")}
            onClick={() => setDialog({ kind: "add" })}
          />
        </div>
        {error && (
          <p className="error" role="alert">
            {error}
          </p>
        )}
        {update && (
          <p className="s muted">
            {t("update.available", { version: update.version })}{" "}
            <span className="mono">{update.url}</span>
          </p>
        )}
        {rows && rows.length === 0 && <p className="muted">{t("gateways.empty")}</p>}
        {rows && rows.length > 0 && (
          <GatewayTable
            rows={rows}
            status={status}
            progress={progress}
            onOpen={setDialog}
            onFolder={(key) => api.openFolder(key, false).catch((e) => setError(String(e)))}
          />
        )}
      </div>
      {dialog?.kind === "add" && <AddModal onClose={close} />}
      {dialog?.kind === "changes" && <ChangesModal gwKey={dialog.key} onClose={close} />}
      {dialog?.kind === "mods" && (
        <ModInspector
          gwKey={dialog.key}
          tab={dialog.tab}
          name={(() => {
            const r = rows?.find((x) => x.key === dialog.key);
            return r ? displayName(r) : "";
          })()}
          onClose={close}
        />
      )}
      {dialog?.kind === "settings" && <GatewaySettingsModal gwKey={dialog.key} onClose={close} />}
      {dialog?.kind === "server" && <ServerInspector gwKey={dialog.key} onClose={close} />}
      {dialog?.kind === "diff" && (
        <DiffModal
          gwKey={dialog.key}
          onLater={() => {
            // あとで: 自分の版のまま起動し、差分は次の機会に選ぶ
            const key = dialog.key;
            started(key);
            api
              .launch(key, false)
              .then(() => finished(key))
              .catch((e) => {
                finished(key);
                setError(errorMessage(t, e));
              });
          }}
          onDone={() => {
            const key = dialog.key;
            started(key);
            api
              .launch(key, false)
              .then(() => finished(key))
              .catch((e) => {
                finished(key);
                setError(errorMessage(t, e));
              });
          }}
        />
      )}
      {dialog?.kind === "launch" && (
        <LaunchFlow
          gwKey={dialog.key}
          onClose={close}
          onStarted={started}
          onFinished={finished}
          onError={setError}
          onConflicts={(key) => setDialog({ kind: "diff", key })}
        />
      )}
    </div>
  );
}
