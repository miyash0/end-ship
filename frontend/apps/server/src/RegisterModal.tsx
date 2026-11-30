import type { Target } from "@end-ship/api-types";
import { useTranslation } from "@end-ship/i18n";
import { Modal } from "@end-ship/ui";
import { useState } from "react";
import { api } from "./api";
import { errorText, loaderName } from "./util";

export function RegisterModal({
  onClose,
  onDone,
}: { onClose: () => void; onDone: (code: string) => void }) {
  const { t } = useTranslation("server");
  const [id, setId] = useState("");
  const [dir, setDir] = useState("");
  const [name, setName] = useState("");
  const [address, setAddress] = useState("");
  const [target, setTarget] = useState<Target | null>(null);
  const [detected, setDetected] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const detect = async () => {
    setError(null);
    try {
      const d = await api.detect(dir);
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
      setError(errorText(e));
    }
  };
  const submit = async () => {
    setBusy(true);
    setError(null);
    try {
      const r = await api.register({
        gateway_id: id,
        dir,
        display_name: name || id,
        target,
        server_address: address || null,
      });
      onDone(r.connection_code);
    } catch (e) {
      setError(errorText(e));
    } finally {
      setBusy(false);
    }
  };
  return (
    <Modal
      title={t("register.title")}
      onClose={onClose}
      closeLabel={t("common.close")}
      lead={t("register.lead")}
      actions={
        <button type="button" className="primary" disabled={busy || !id || !dir} onClick={submit}>
          {t("register.submit")}
        </button>
      }
    >
      <div className="form">
        <input
          type="text"
          aria-label={t("register.id")}
          placeholder={t("register.id")}
          value={id}
          onChange={(e) => setId(e.target.value)}
        />
        <span className="field-row">
          <input
            type="text"
            aria-label={t("register.dir")}
            placeholder={t("register.dir")}
            value={dir}
            onChange={(e) => setDir(e.target.value)}
            style={{ flex: 1 }}
          />
          <button type="button" disabled={!dir} onClick={detect}>
            {t("register.detect")}
          </button>
        </span>
        {detected && <span className="s muted">{detected}</span>}
        <input
          type="text"
          aria-label={t("register.name")}
          placeholder={t("register.name")}
          value={name}
          onChange={(e) => setName(e.target.value)}
        />
        <input
          type="text"
          aria-label={t("register.address")}
          placeholder={t("register.address")}
          value={address}
          onChange={(e) => setAddress(e.target.value)}
        />
      </div>
      {error && <p className="error s">{error}</p>}
    </Modal>
  );
}
