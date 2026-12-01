import { useTranslation } from "@end-ship/i18n";
import { Modal } from "@end-ship/ui";
import { useEffect, useState } from "react";
import { type GatewayDetails, api, displayName, errorMessage } from "./api";
import { type Endpoint, formatEndpoint, parseEndpoint } from "./endpoint";

const blank: Endpoint = { scheme: "https", host: "", port: "", path: "" };

/** Rust 側のエラー文字列（"too_old:0.2.0" など）を、この画面の文にする */
function reason(t: (k: string, o?: Record<string, unknown>) => string, e: unknown): string {
  const s = String(e);
  const i = s.indexOf(":");
  const kind = i > 0 ? s.slice(0, i) : s;
  const detail = i > 0 ? s.slice(i + 1) : s;
  const known = [
    "unreachable",
    "unauthorized",
    "too_old",
    "gateway_id_mismatch",
    "invalid_url",
    "disabled",
  ];
  return known.includes(kind)
    ? t(`settings.errors.${kind}`, { detail })
    : t("settings.errors.generic", { detail: s });
}

/** Gateway に関する情報と設定。Minecraft サーバ本体の情報はサーバインスペクタに分ける */
export function GatewaySettingsModal({ gwKey, onClose }: { gwKey: string; onClose: () => void }) {
  const { t } = useTranslation("client");
  const [d, setD] = useState<GatewayDetails | null>(null);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [name, setName] = useState("");
  const [url, setUrl] = useState("");
  const [ep, setEp] = useState<Endpoint>(blank);
  const [badUrl, setBadUrl] = useState(false);
  const [token, setToken] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [failed, setFailed] = useState(false);
  const [warning, setWarning] = useState(false);
  const [busy, setBusy] = useState(false);
  const [removing, setRemoving] = useState(false);

  useEffect(() => {
    api
      .details(gwKey)
      .then((x) => {
        setD(x);
        setName(x.custom_name ?? "");
        setUrl(x.base_url);
        setEp(parseEndpoint(x.base_url) ?? blank);
      })
      .catch((e) => setLoadError(errorMessage(t, e)));
  }, [gwKey, t]);

  const editUrl = (v: string) => {
    // 試していない接続先を「確認せずに保存」させない
    setFailed(false);
    setUrl(v);
    const e = parseEndpoint(v);
    setBadUrl(e === null);
    if (e) setEp(e);
  };
  const editPart = (change: Partial<Endpoint>) => {
    const e = { ...ep, ...change };
    const next = formatEndpoint(e);
    setFailed(false);
    setEp(e);
    setUrl(next);
    // 欄の組み合わせが URL として読めるか（ポートの範囲、ホストの書き方など）
    setBadUrl(parseEndpoint(next) === null);
  };
  const save = (verify: boolean) => {
    setBusy(true);
    setError(null);
    api
      .update(gwKey, url.trim(), name, token.trim() ? token.trim() : null, verify)
      .then((r) => {
        if (r.plain_http) setWarning(true);
        else onClose();
      })
      .catch((e) => {
        setError(reason(t, e));
        setFailed(verify);
      })
      .finally(() => setBusy(false));
  };
  const remove = () => {
    setBusy(true);
    api
      .remove(gwKey)
      .then(onClose)
      .catch((e) => setError(reason(t, e)))
      .finally(() => setBusy(false));
  };

  const title = t("settings.title", { name: d ? displayName(d) : "" });
  const field = (label: string, input: React.ReactNode) => (
    <div style={{ display: "grid", gridTemplateColumns: "9em 1fr", alignItems: "center" }}>
      <span className="muted s">{label}</span>
      {input}
    </div>
  );

  let actions: React.ReactNode;
  if (warning) {
    actions = (
      <button type="button" className="primary" onClick={onClose}>
        {t("common.close")}
      </button>
    );
  } else if (removing) {
    actions = (
      <>
        <button type="button" onClick={() => setRemoving(false)}>
          {t("settings.removeNo")}
        </button>
        <button type="button" className="danger" disabled={busy} onClick={remove}>
          {t("settings.removeYes")}
        </button>
      </>
    );
  } else {
    actions = (
      <>
        <button type="button" className="danger" disabled={!d} onClick={() => setRemoving(true)}>
          {t("settings.remove")}
        </button>
        {failed && (
          <button type="button" disabled={busy || badUrl} onClick={() => save(false)}>
            {t("settings.saveAnyway")}
          </button>
        )}
        <button
          type="button"
          className="primary"
          disabled={!d || busy || badUrl}
          onClick={() => save(true)}
        >
          {t("settings.save")}
        </button>
      </>
    );
  }

  return (
    <Modal title={title} onClose={onClose} closeLabel={t("common.close")} wide actions={actions}>
      {loadError && <p className="error">{loadError}</p>}
      {d && removing && (
        <p className="warn">{t("settings.removeConfirm", { name: displayName(d) })}</p>
      )}
      {d && !removing && (
        <div style={{ display: "grid", gap: 8 }}>
          <h3 className="s muted">{t("settings.connection")}</h3>
          {field(
            t("settings.name"),
            <input
              type="text"
              aria-label={t("settings.name")}
              placeholder={t("settings.namePlaceholder", { name: d.server_name })}
              value={name}
              onChange={(e) => setName(e.target.value)}
            />,
          )}
          {field(
            t("settings.url"),
            <input
              type="text"
              className="mono"
              aria-label={t("settings.url")}
              value={url}
              onChange={(e) => editUrl(e.target.value)}
            />,
          )}
          {badUrl && <p className="error s">{t("settings.badUrl")}</p>}
          <div style={{ display: "grid", gap: 8, paddingLeft: "1.5em" }}>
            <div style={{ display: "grid", gridTemplateColumns: "9em 1fr", alignItems: "center" }}>
              <span className="muted s">{t("settings.scheme")}</span>
              <span style={{ display: "flex", gap: 12 }}>
                {(["https", "http"] as const).map((s) => (
                  <label key={s}>
                    <input
                      type="radio"
                      name={`scheme-${gwKey}`}
                      checked={ep.scheme === s}
                      onChange={() => editPart({ scheme: s })}
                    />{" "}
                    {s}
                  </label>
                ))}
              </span>
            </div>
            {field(
              t("settings.host"),
              <input
                type="text"
                aria-label={t("settings.host")}
                value={ep.host}
                onChange={(e) => editPart({ host: e.target.value.trim() })}
              />,
            )}
            {field(
              t("settings.port"),
              <input
                type="text"
                inputMode="numeric"
                aria-label={t("settings.port")}
                placeholder={t("settings.portPlaceholder", {
                  port: ep.scheme === "https" ? 443 : 80,
                })}
                value={ep.port}
                onChange={(e) => editPart({ port: e.target.value.replace(/\D/g, "") })}
              />,
            )}
            {field(
              t("settings.path"),
              <input
                type="text"
                aria-label={t("settings.path")}
                value={ep.path}
                onChange={(e) => {
                  // 末尾の / は打っている途中で消さない（保存するときに除く）
                  const v = e.target.value.trim();
                  editPart({ path: v && !v.startsWith("/") ? `/${v}` : v });
                }}
              />,
            )}
          </div>
          {field(
            t("settings.token"),
            <input
              type="password"
              aria-label={t("settings.token")}
              placeholder={t("settings.tokenPlaceholder")}
              value={token}
              onChange={(e) => {
                setFailed(false);
                setToken(e.target.value);
              }}
            />,
          )}
          {warning && <p className="warn s">{t("settings.plainHttp")}</p>}
          {error && (
            <p className="error s" role="alert">
              {error}
            </p>
          )}

          <h3 className="s muted">{t("settings.state")}</h3>
          <table className="kv" style={{ width: "100%" }}>
            <tbody>
              <tr>
                <td className="muted">{t("settings.gatewayId")}</td>
                <td className="mono">{d.gateway_id}</td>
              </tr>
              {d.remote ? (
                <>
                  <tr>
                    <td className="muted">{t("settings.distribution")}</td>
                    <td className={d.remote.enabled ? "ok" : "warn"}>
                      {d.remote.enabled
                        ? t("settings.enabled")
                        : t("settings.disabled", { message: d.remote.disabled_message ?? "" })}
                    </td>
                  </tr>
                  <tr>
                    <td className="muted">{t("settings.revision")}</td>
                    <td>
                      {d.remote.revision === null
                        ? t("settings.revisionLocal", { local: d.local_revision })
                        : t("settings.revisionValue", {
                            local: d.local_revision,
                            remote: d.remote.revision,
                          })}
                    </td>
                  </tr>
                  <tr>
                    <td className="muted">{t("settings.gateway")}</td>
                    <td>
                      {t("settings.gatewayValue", {
                        version: d.remote.gateway_version,
                        api: d.remote.api_version,
                        min: d.remote.min_client_version,
                      })}
                    </td>
                  </tr>
                </>
              ) : (
                <tr>
                  <td colSpan={2} className="warn">
                    {reason(t, d.remote_error ?? "")}
                  </td>
                </tr>
              )}
            </tbody>
          </table>
        </div>
      )}
      {!d && !loadError && <p className="muted">{t("settings.loading")}</p>}
    </Modal>
  );
}
