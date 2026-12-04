import type { GatewaySummary } from "@end-ship/api-types";
import { useTranslation } from "@end-ship/i18n";
import { Button, ConfirmModal, Modal, Toggle, useToast } from "@end-ship/ui";
import { useState } from "react";
import { api } from "./api";
import { errorText, targetText } from "./util";

/** 登録の情報、配布の有効・無効、登録の削除 */
export function RegSettingsModal(props: {
  summary: GatewaySummary;
  onClose: () => void;
  onChanged: () => void;
  onDeleted: () => void;
}) {
  const { t } = useTranslation("server");
  const toast = useToast();
  const s = props.summary;
  const id = s.gateway_id;
  const [enabled, setEnabled] = useState(s.enabled);
  const [message, setMessage] = useState(s.disabled_message ?? "");
  const [savedMessage, setSavedMessage] = useState(s.disabled_message ?? "");
  const [error, setError] = useState<string | null>(null);
  const [deleting, setDeleting] = useState(false);
  const [purge, setPurge] = useState(false);
  const [busy, setBusy] = useState(false);

  const setDistribution = async (on: boolean) => {
    setError(null);
    try {
      await api.update(id, { enabled: on, disabled_message: message.trim() });
      setSavedMessage(message.trim());
      setEnabled(on);
      props.onChanged();
      if (!on)
        toast.success(t("regSettings.stopped", { name: s.display_name }), {
          label: t("common:undo"),
          onClick: () => {
            api
              .update(id, { enabled: true })
              .then(() => {
                setEnabled(true);
                props.onChanged();
              })
              .catch((e) => toast.error(errorText(t, e)));
          },
        });
    } catch (e) {
      setError(errorText(t, e));
    }
  };
  const saveMessage = async () => {
    if (message.trim() === savedMessage) return;
    setError(null);
    try {
      await api.update(id, { disabled_message: message.trim() });
      setSavedMessage(message.trim());
      props.onChanged();
    } catch (e) {
      setError(errorText(t, e));
    }
  };
  const remove = async () => {
    setBusy(true);
    try {
      await api.remove(id, purge);
      props.onDeleted();
    } catch (e) {
      setDeleting(false);
      setError(errorText(t, e));
      setBusy(false);
    }
  };

  if (deleting)
    return (
      <ConfirmModal
        title={t("regSettings.deleteTitle", { id })}
        body={
          <div className="stack">
            <p>{t("regSettings.deleteBody", { id })}</p>
            <Toggle
              label={t("regSettings.purge")}
              checked={purge}
              onChange={setPurge}
              text={t("regSettings.purge")}
            />
          </div>
        }
        requireText={{ label: t("regSettings.deleteType"), value: id }}
        cancelLabel={t("common:cancel")}
        confirmLabel={t("regSettings.deleteYes")}
        closeLabel={t("common.close")}
        busy={busy}
        onCancel={() => setDeleting(false)}
        onConfirm={remove}
      />
    );
  return (
    <Modal
      title={t("regSettings.title", { name: s.display_name })}
      onClose={props.onClose}
      closeLabel={t("common.close")}
    >
      <div className="stack-lg">
        <section className="stack-sm">
          <h3>{t("regSettings.info")}</h3>
          <dl className="kv">
            <dt className="muted">{t("regSettings.gatewayId")}</dt>
            <dd className="mono">{id}</dd>
            <dt className="muted">{t("regSettings.dir")}</dt>
            <dd className="mono">{s.dir}</dd>
            <dt className="muted">{t("regSettings.version")}</dt>
            <dd>{targetText(s.target)}</dd>
          </dl>
        </section>
        <section className="stack-sm">
          <h3>{t("regSettings.distribution")}</h3>
          <Toggle
            label={t("regSettings.enabled")}
            checked={enabled}
            onChange={setDistribution}
            text={t("regSettings.enabled")}
          />
          <span className="s muted">{t("regSettings.enabledHint")}</span>
          <label className="field">
            <span className="s muted">{t("regSettings.message")}</span>
            <input
              type="text"
              placeholder={t("regSettings.messagePlaceholder")}
              value={message}
              onChange={(e) => setMessage(e.target.value)}
              onBlur={saveMessage}
            />
          </label>
        </section>
        <section>
          <button type="button" className="danger" onClick={() => setDeleting(true)}>
            {t("regSettings.delete")}
          </button>
        </section>
        {error && (
          <p className="error s" role="alert">
            {error}
          </p>
        )}
      </div>
    </Modal>
  );
}
