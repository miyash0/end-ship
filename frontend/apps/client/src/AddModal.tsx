import { useTranslation } from "@end-ship/i18n";
import { Button, Modal } from "@end-ship/ui";
import { useState } from "react";
import { api, connectionError } from "./api";

export function AddModal({
  onClose,
  onAdded,
}: { onClose: () => void; onAdded: (key: string) => void }) {
  const { t } = useTranslation("client");
  const [code, setCode] = useState("");
  const [manual, setManual] = useState({ url: "", id: "", token: "" });
  const [open, setOpen] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [warning, setWarning] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const submit = async () => {
    setBusy(true);
    setError(null);
    try {
      const r = await api.add(code.trim() ? { code: code.trim() } : manual);
      onAdded(r.key);
      if (r.plain_http) setWarning(t("add.plainHttp"));
      else onClose();
    } catch (e) {
      setError(String(e) === "already_added" ? t("add.alreadyAdded") : connectionError(t, e));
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
          <Button variant="primary" autoFocus onClick={onClose}>
            {t("common.close")}
          </Button>
        ) : (
          <Button variant="primary" busy={busy} onClick={submit}>
            {t("add.submit")}
          </Button>
        )
      }
    >
      <div className="stack">
        <input
          type="text"
          style={{ width: "100%" }}
          placeholder="endship://…"
          aria-label={t("add.code")}
          value={code}
          onChange={(e) => setCode(e.target.value)}
        />
        <div>
          <button type="button" aria-expanded={open} onClick={() => setOpen(!open)}>
            {t("add.manual")}
          </button>
        </div>
        {open && (
          <div className="stack reveal">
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
        )}
        {warning && (
          <p className="warn s" role="alert">
            {warning}
          </p>
        )}
        {error && (
          <p className="error s" role="alert">
            {error}
          </p>
        )}
      </div>
    </Modal>
  );
}
