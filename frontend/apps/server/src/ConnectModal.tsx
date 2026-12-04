import type { GatewaySummary, TokenInfo } from "@end-ship/api-types";
import { useTranslation } from "@end-ship/i18n";
import { Button, ConfirmModal, Modal } from "@end-ship/ui";
import { useEffect, useState } from "react";
import { api } from "./api";
import { errorText } from "./util";

function when(iso: string): string {
  return iso.replace("T", " ").slice(0, 16);
}

/** プレイヤーが接続するための値。公開 URL、MC サーバのアドレス、接続コード */
export function ConnectModal(props: {
  summary: GatewaySummary;
  publicUrl: string | null;
  onClose: () => void;
  onSaved: () => void;
  onCode: (code: string) => void;
}) {
  const { t } = useTranslation("server");
  const id = props.summary.gateway_id;
  const [savedUrl, setSavedUrl] = useState(props.publicUrl ?? "");
  const [savedAddress, setSavedAddress] = useState(props.summary.server_address ?? "");
  const [url, setUrl] = useState(savedUrl);
  const [address, setAddress] = useState(savedAddress);
  const [token, setToken] = useState<TokenInfo | null | undefined>(undefined);
  const [error, setError] = useState<string | null>(null);
  const [saved, setSaved] = useState(false);
  const [busy, setBusy] = useState(false);
  const [rotating, setRotating] = useState(false);

  useEffect(() => {
    api
      .tokenInfo(id)
      .then(setToken)
      .catch(() => setToken(null));
  }, [id]);

  const changed = url.trim() !== savedUrl || address.trim() !== savedAddress;
  const save = async () => {
    setBusy(true);
    setError(null);
    setSaved(false);
    try {
      if (url.trim() !== savedUrl) {
        await api.setConfig("public_url", url.trim());
        setSavedUrl(url.trim());
      }
      if (address.trim() !== savedAddress) {
        await api.update(id, { server_address: address.trim() || null });
        setSavedAddress(address.trim());
      }
      setSaved(true);
      props.onSaved();
    } catch (e) {
      setError(errorText(t, e));
    } finally {
      setBusy(false);
    }
  };
  const rotate = async () => {
    setBusy(true);
    setError(null);
    try {
      const r = await api.rotateToken(id);
      props.onCode(r.connection_code);
    } catch (e) {
      setRotating(false);
      setError(errorText(t, e));
      setBusy(false);
    }
  };

  const name = props.summary.display_name;
  if (rotating)
    return (
      <ConfirmModal
        title={t("connect.rotateTitle")}
        body={t("connect.rotateBody")}
        cancelLabel={t("common:cancel")}
        confirmLabel={t("connect.rotateYes")}
        closeLabel={t("common.close")}
        busy={busy}
        onCancel={() => setRotating(false)}
        onConfirm={rotate}
      />
    );
  return (
    <Modal
      title={t("connect.title", { name })}
      onClose={props.onClose}
      closeLabel={t("common.close")}
      actions={
        <Button variant="primary" busy={busy} disabled={!changed} onClick={save}>
          {t("connect.save")}
        </Button>
      }
    >
      <div className="stack">
        <label className="field">
          <span className="s muted">{t("connect.publicUrl")}</span>
          <input
            type="text"
            className="mono"
            placeholder="https://"
            value={url}
            onChange={(e) => {
              setUrl(e.target.value);
              setSaved(false);
            }}
          />
          <span className="s muted">{t("connect.publicUrlHint")}</span>
        </label>
        <label className="field">
          <span className="s muted">{t("connect.address")}</span>
          <input
            type="text"
            value={address}
            onChange={(e) => {
              setAddress(e.target.value);
              setSaved(false);
            }}
          />
          <span className="s muted">{t("connect.addressHint")}</span>
        </label>
        <div className="field">
          <span className="s muted">{t("connect.code")}</span>
          <span className="field-row between">
            <span className="s">
              {token === undefined ? (
                t("common.loading")
              ) : token === null ? (
                "—"
              ) : (
                <>
                  {t("connect.issued", { at: when(token.created_at) })}
                  {" · "}
                  {token.last_used_at
                    ? t("connect.lastUsed", { at: when(token.last_used_at) })
                    : t("connect.neverUsed")}
                </>
              )}
            </span>
            <Button onClick={() => setRotating(true)}>{t("connect.rotate")}</Button>
          </span>
        </div>
        {saved && <output className="ok s note-out">{t("common.saved")}</output>}
        {error && (
          <p className="error s" role="alert">
            {error}
          </p>
        )}
      </div>
    </Modal>
  );
}
