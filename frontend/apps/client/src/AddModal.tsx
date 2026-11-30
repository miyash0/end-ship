import { useTranslation } from "@end-ship/i18n";
import { Modal } from "@end-ship/ui";
import { useState } from "react";
import { api } from "./api";

export function AddModal({ onClose }: { onClose: () => void }) {
  const { t } = useTranslation("client");
  const [code, setCode] = useState("");
  const [manual, setManual] = useState({ url: "", id: "", token: "" });
  const [error, setError] = useState<string | null>(null);
  const [warning, setWarning] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const submit = async () => {
    setBusy(true);
    setError(null);
    try {
      const r = await api.add(code.trim() ? { code: code.trim() } : manual);
      if (r.plain_http) setWarning(t("add.plainHttp"));
      else onClose();
    } catch (e) {
      setError(String(e) === "already_added" ? t("add.alreadyAdded") : String(e));
    } finally {
      setBusy(false);
    }
  };
  return (
    <Modal
      title={t("add.title")}
      onClose={onClose}
      closeLabel={t("common.close")}
      lead={t("add.lead")}
      actions={
        warning ? (
          <button type="button" className="primary" onClick={onClose}>
            {t("common.close")}
          </button>
        ) : (
          <button type="button" className="primary" disabled={busy} onClick={submit}>
            {t("add.submit")}
          </button>
        )
      }
    >
      <input
        type="text"
        style={{ width: "100%" }}
        placeholder="endship://…"
        aria-label={t("add.code")}
        value={code}
        onChange={(e) => setCode(e.target.value)}
      />
      <details style={{ marginTop: 12 }}>
        <summary className="s accent" style={{ cursor: "pointer" }}>
          {t("add.manual")}
        </summary>
        <div style={{ marginTop: 12, display: "grid", gap: 8 }}>
          {(["url", "id", "token"] as const).map((k) => (
            <input
              key={k}
              type="text"
              aria-label={t(`add.${k}`)}
              placeholder={t(`add.${k}`)}
              value={manual[k]}
              onChange={(e) => setManual({ ...manual, [k]: e.target.value })}
            />
          ))}
        </div>
      </details>
      {warning && <p className="warn s">{warning}</p>}
      {error && <p className="error s">{error}</p>}
    </Modal>
  );
}
