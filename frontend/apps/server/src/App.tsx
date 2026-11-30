import type { UpdateInfo } from "@end-ship/api-types";
import { useTranslation } from "@end-ship/i18n";
import { useEffect, useState } from "react";
import { ServerDetail } from "./ServerDetail";
import { ServerList } from "./ServerList";
import { ApiError, api, login } from "./api";

export type View = { kind: "list" } | { kind: "detail"; id: string };

export function App() {
  const { t } = useTranslation("server");
  const [view, setView] = useState<View>({ kind: "list" });
  const [ready, setReady] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [update, setUpdate] = useState<UpdateInfo | null>(null);
  useEffect(() => {
    login()
      .then(() => {
        setReady(true);
        api
          .releaseInfo()
          .then(setUpdate)
          .catch(() => {});
      })
      .catch((e) => {
        setError(e instanceof ApiError && e.status === 401 ? t("common.loginExpired") : String(e));
        setReady(true);
      });
  }, [t]);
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
      </div>
      <div className="body">
        {error && <p className="error">{error}</p>}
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
