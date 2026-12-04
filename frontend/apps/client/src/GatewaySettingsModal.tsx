import { useTranslation } from "@end-ship/i18n";
import { Button, ConfirmModal, Modal, Seg } from "@end-ship/ui";
import { Icon } from "@end-ship/ui";
import { useEffect, useState } from "react";
import {
  type GatewayDetails,
  type JvmArgsView,
  api,
  connectionError,
  displayName,
  errorMessage,
} from "./api";
import { type Endpoint, formatEndpoint, parseEndpoint } from "./endpoint";

const blank: Endpoint = { scheme: "https", host: "", port: "", path: "" };

/** Gateway に関する情報と設定 */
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
  const [jvm, setJvm] = useState<JvmArgsView | null>(null);
  const [jvmText, setJvmText] = useState("");
  const [jvmBusy, setJvmBusy] = useState(false);
  const [jvmError, setJvmError] = useState<string | null>(null);

  const showJvm = (v: JvmArgsView) => {
    setJvm(v);
    setJvmText(v.effective);
  };
  useEffect(() => {
    api
      .jvmArgs(gwKey)
      .then((v) => {
        setJvm(v);
        setJvmText(v.effective);
      })
      .catch((e) => setJvmError(errorMessage(t, e)));
  }, [gwKey, t]);
  const saveJvm = (value: string | null) => {
    setJvmBusy(true);
    setJvmError(null);
    api
      .setJvmArgs(gwKey, value)
      .then(showJvm)
      .catch((e) => setJvmError(errorMessage(t, e)))
      .finally(() => setJvmBusy(false));
  };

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
        setError(connectionError(t, e));
        setFailed(verify);
      })
      .finally(() => setBusy(false));
  };
  const remove = () => {
    setBusy(true);
    api
      .remove(gwKey)
      .then(onClose)
      .catch((e) => setError(connectionError(t, e)))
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
      <Button variant="primary" autoFocus onClick={onClose}>
        {t("common.close")}
      </Button>
    );
  } else {
    actions = (
      <>
        <Button disabled={!d} onClick={() => setRemoving(true)}>
          {t("settings.remove")}
        </Button>
        {failed && (
          <Button disabled={busy || badUrl} onClick={() => save(false)}>
            {t("settings.saveAnyway")}
          </Button>
        )}
        <Button variant="primary" disabled={!d || badUrl} busy={busy} onClick={() => save(true)}>
          {t("settings.save")}
        </Button>
      </>
    );
  }

  return (
    <>
      <Modal title={title} onClose={onClose} closeLabel={t("common.close")} wide actions={actions}>
        {loadError && (
          <p className="error" role="alert">
            {loadError}
          </p>
        )}
        {d && (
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
              <div
                style={{ display: "grid", gridTemplateColumns: "9em 1fr", alignItems: "center" }}
              >
                <span className="muted s">{t("settings.scheme")}</span>
                <Seg
                  name={`scheme-${gwKey}`}
                  label={t("settings.scheme")}
                  value={ep.scheme}
                  onChange={(v) => editPart({ scheme: v })}
                  options={[
                    { value: "https", label: "https" },
                    { value: "http", label: "http" },
                  ]}
                />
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

            <h3 className="s muted">{t("settings.jvm")}</h3>
            <div style={{ display: "grid", gap: 4 }}>
              <textarea
                rows={3}
                className="mono s"
                aria-label={t("settings.jvm")}
                disabled={!jvm}
                value={jvmText}
                onChange={(e) => setJvmText(e.target.value)}
              />
              {jvm && jvm.override_value === null && (
                <span className="muted s">{t("settings.jvmRecommended")}</span>
              )}
              {jvm?.diff.some((x) => x.kind !== "same") && <JvmDiff diff={jvm.diff} />}
              {jvmError && (
                <p className="error s" role="alert">
                  {jvmError}
                </p>
              )}
              <div style={{ display: "flex", gap: 8 }}>
                <Button
                  busy={jvmBusy}
                  disabled={!jvm || jvmText.trim() === jvm.effective}
                  onClick={() => saveJvm(jvmText)}
                >
                  {t("settings.jvmSave")}
                </Button>
                {jvm && jvm.override_value !== null && (
                  <Button disabled={jvmBusy} onClick={() => saveJvm(null)}>
                    {t("settings.jvmReset")}
                  </Button>
                )}
              </div>
            </div>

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
                      {connectionError(t, d.remote_error ?? "")}
                    </td>
                  </tr>
                )}
              </tbody>
            </table>
          </div>
        )}
        {!d && !loadError && <p className="muted">{t("settings.loading")}</p>}
      </Modal>
      {removing && d && (
        <ConfirmModal
          title={t("settings.removeTitle", { name: displayName(d) })}
          body={t("settings.removeConfirm")}
          cancelLabel={t("settings.removeNo")}
          confirmLabel={t("settings.removeYes")}
          closeLabel={t("common.close")}
          busy={busy}
          onCancel={() => setRemoving(false)}
          onConfirm={remove}
        />
      )}
    </>
  );
}

/** 推奨と今の値の、トークンごとの差分。色だけに頼らず、アイコンと語でも示す */
export function JvmDiff({ diff }: { diff: { kind: string; token: string }[] }) {
  const { t } = useTranslation("client");
  const join = (kind: string) =>
    diff
      .filter((x) => x.kind === kind)
      .map((x) => x.token)
      .join(" ");
  const added = join("added");
  const removed = join("removed");
  return (
    <div className="diff">
      {removed && (
        <span className="ln del">
          <Icon name="minus" /> {t("settings.jvmRemoved", { tokens: removed })}
        </span>
      )}
      {added && (
        <span className="ln add">
          <Icon name="plus" /> {t("settings.jvmAdded", { tokens: added })}
        </span>
      )}
    </div>
  );
}
