import type { GatewaySummary } from "@end-ship/api-types";
import { useTranslation } from "@end-ship/i18n";
import { useCallback, useEffect, useState } from "react";
import { CodeModal } from "./CodeModal";
import { RegisterModal } from "./RegisterModal";
import { api } from "./api";
import { errorText, targetText } from "./util";

export function ServerList({ onOpen }: { onOpen: (id: string) => void }) {
  const { t } = useTranslation("server");
  const [list, setList] = useState<GatewaySummary[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [registering, setRegistering] = useState(false);
  const [code, setCode] = useState<string | null>(null);
  const load = useCallback(() => {
    api
      .list()
      .then(setList)
      .catch((e) => setError(errorText(e)));
  }, []);
  useEffect(() => {
    load();
  }, [load]);
  return (
    <>
      <div className="row">
        <h1>{t("servers.title")}</h1>
        <button type="button" className="primary" onClick={() => setRegistering(true)}>
          {t("servers.register")}
        </button>
      </div>
      {error && <p className="error">{t("common.error", { message: error })}</p>}
      {list && list.length === 0 && <p className="muted">{t("servers.empty")}</p>}
      {list && list.length > 0 && (
        <div className="tw">
          <table>
            <thead>
              <tr>
                <th>{t("servers.name")}</th>
                <th>{t("servers.gatewayId")}</th>
                <th>{t("servers.version")}</th>
                <th className="num">{t("servers.mods")}</th>
                <th>{t("servers.state")}</th>
              </tr>
            </thead>
            <tbody>
              {list.map((s) => (
                <tr key={s.gateway_id}>
                  <td>
                    <a
                      href={`#${s.gateway_id}`}
                      onClick={(e) => {
                        e.preventDefault();
                        onOpen(s.gateway_id);
                      }}
                    >
                      {s.display_name}
                    </a>
                  </td>
                  <td>
                    <code>{s.gateway_id}</code>
                  </td>
                  <td>{targetText(s.target)}</td>
                  <td className="num">{s.mod_count}</td>
                  <td>
                    {!s.enabled ? (
                      <span className="muted">{t("servers.disabled")}</span>
                    ) : s.written_revision != null ? (
                      <span className="warn">{t("servers.pending")}</span>
                    ) : (
                      <span className="ok">{t("servers.published")}</span>
                    )}{" "}
                    <span className="s faint">
                      {t("servers.rev", { rev: s.published_revision })}
                    </span>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
      {registering && (
        <RegisterModal
          onClose={() => setRegistering(false)}
          onDone={(c) => {
            setRegistering(false);
            setCode(c);
            load();
          }}
        />
      )}
      {code && <CodeModal code={code} onClose={() => setCode(null)} />}
    </>
  );
}
