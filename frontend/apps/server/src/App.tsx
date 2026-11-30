import { useTranslation } from "@end-ship/i18n";
import { useEffect, useState } from "react";
import { ServerDetail } from "./ServerDetail";
import { ServerList } from "./ServerList";
import { ApiError, login } from "./api";

export type View = { kind: "list" } | { kind: "detail"; id: string };

export function App() {
  const { t } = useTranslation("server");
  const [view, setView] = useState<View>({ kind: "list" });
  const [ready, setReady] = useState(false);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    login()
      .then(() => setReady(true))
      .catch((e) => {
        setError(e instanceof ApiError && e.status === 401 ? t("common.loginExpired") : String(e));
        setReady(true);
      });
  }, [t]);
  return (
    <div className="wrap">
      <div className="top">
        <strong>{t("common:product.server")}</strong>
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
