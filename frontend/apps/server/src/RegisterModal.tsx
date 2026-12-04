import type { Target } from "@end-ship/api-types";
import { useTranslation } from "@end-ship/i18n";
import { Button, Modal } from "@end-ship/ui";
import { useState } from "react";
import { api } from "./api";
import { errorText, isLocalUrl, loaderName } from "./util";

/** サーバの登録。公開 URL が届かないときは警告し、欄を出す */
export function RegisterModal(props: {
  publicUrl: string | null;
  onClose: () => void;
  onDone: (code: string, id: string) => void;
}) {
  const { t } = useTranslation("server");
  const [id, setId] = useState("");
  const [dir, setDir] = useState("");
  const [name, setName] = useState("");
  const [address, setAddress] = useState("");
  const [url, setUrl] = useState(props.publicUrl ?? "");
  const [target, setTarget] = useState<Target | null>(null);
  const [detected, setDetected] = useState<string | null>(null);
  const [detecting, setDetecting] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const needsUrl = isLocalUrl(props.publicUrl);

  const detect = async () => {
    setError(null);
    setDetecting(true);
    try {
      const d = await api.detect(dir.trim());
      setTarget(d.target);
      setDetected(
        d.target
          ? t("register.detected", {
              mc: d.target.mc_version,
              loader: loaderName(d.target.loader),
              lv: d.target.loader_version,
            })
          : t("register.notDetected"),
      );
    } catch (e) {
      setDetected(null);
      setError(errorText(t, e));
    } finally {
      setDetecting(false);
    }
  };
  const submit = async () => {
    setBusy(true);
    setError(null);
    try {
      if (needsUrl && url.trim() && url.trim() !== (props.publicUrl ?? ""))
        await api.setConfig("public_url", url.trim());
      const r = await api.register({
        gateway_id: id.trim(),
        dir: dir.trim(),
        display_name: name.trim() || id.trim(),
        target,
        server_address: address.trim() || null,
      });
      props.onDone(r.connection_code, r.gateway.gateway_id);
    } catch (e) {
      setError(errorText(t, e));
      setBusy(false);
    }
  };
  return (
    <Modal
      title={t("register.title")}
      onClose={props.onClose}
      closeLabel={t("common.close")}
      lead={t("register.lead")}
      actions={
        <Button
          variant="primary"
          busy={busy}
          disabled={!id.trim() || !dir.trim()}
          reason={t("register.needed")}
          onClick={submit}
        >
          {t("register.submit")}
        </Button>
      }
    >
      <form
        className="stack"
        onSubmit={(e) => {
          e.preventDefault();
          if (id.trim() && dir.trim() && !busy) void submit();
        }}
      >
        <label className="field">
          <span className="s muted">{t("register.id")}</span>
          <input type="text" value={id} onChange={(e) => setId(e.target.value)} />
          <span className="s muted">{t("register.idHint")}</span>
        </label>
        <div className="field">
          <label htmlFor="reg-dir" className="s muted">
            {t("register.dir")}
          </label>
          <span className="field-row">
            <input
              id="reg-dir"
              type="text"
              className="grow"
              value={dir}
              onChange={(e) => {
                setDir(e.target.value);
                setDetected(null);
              }}
            />
            <Button disabled={!dir.trim()} busy={detecting} onClick={detect}>
              {t("register.detect")}
            </Button>
          </span>
          <output className="s muted note-out">{detected ?? t("register.dirHint")}</output>
        </div>
        <label className="field">
          <span className="s muted">{t("register.name")}</span>
          <input
            type="text"
            placeholder={t("register.namePlaceholder")}
            value={name}
            onChange={(e) => setName(e.target.value)}
          />
        </label>
        <label className="field">
          <span className="s muted">
            {t("register.address")} ({t("register.optional")})
          </span>
          <input type="text" value={address} onChange={(e) => setAddress(e.target.value)} />
        </label>
        {needsUrl && (
          <div className="stack-sm">
            <p className="warn s" role="note">
              {t("register.urlWarning")}
            </p>
            <label className="field">
              <span className="s muted">{t("register.publicUrl")}</span>
              <input
                type="text"
                className="mono"
                placeholder="https://"
                value={url}
                onChange={(e) => setUrl(e.target.value)}
              />
              <span className="s muted">{t("register.publicUrlHint")}</span>
            </label>
          </div>
        )}
        {error && (
          <p className="error s" role="alert">
            {error}
          </p>
        )}
      </form>
    </Modal>
  );
}
