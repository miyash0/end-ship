import type { GatewaySummary } from "@end-ship/api-types";
import { useTranslation } from "@end-ship/i18n";
import { Icon, Modal, Toggle } from "@end-ship/ui";
import { useState } from "react";
import { api } from "./api";
import { errorText, targetText } from "./util";

export function SettingsTab(props: {
  summary: GatewaySummary;
  onChanged: () => void;
  onDeleted: () => void;
}) {
  const { t } = useTranslation("server");
  const s = props.summary;
  const [message, setMessage] = useState(s.disabled_message ?? "");
  const [deleting, setDeleting] = useState(false);
  const [typed, setTyped] = useState("");
  const [purge, setPurge] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const run = async (f: () => Promise<unknown>, after = props.onChanged) => {
    setError(null);
    try {
      await f();
      after();
    } catch (e) {
      setError(errorText(e));
    }
  };
  return (
    <div className="fields">
      {error && <p className="error">{error}</p>}
      <div className="field">
        <span className="lab">{t("settings.enabled")}</span>
        <span>
          <Toggle
            label={t("settings.enabled")}
            checked={s.enabled}
            onChange={(on) =>
              run(() => api.update(s.gateway_id, { enabled: on, disabled_message: message }))
            }
          />
          <br />
          <span className="s muted">{t("settings.enabledHint")}</span>
        </span>
      </div>
      <div className="field">
        <span className="lab">{t("settings.message")}</span>
        <span>
          <input
            type="text"
            aria-label={t("settings.message")}
            placeholder={t("settings.messagePlaceholder")}
            value={message}
            onChange={(e) => setMessage(e.target.value)}
            onBlur={() => run(() => api.update(s.gateway_id, { disabled_message: message }))}
            style={{ width: "100%", maxWidth: 420 }}
          />
        </span>
      </div>
      <div className="field">
        <span className="lab">{t("settings.dir")}</span>
        <span>
          <code>{s.dir}</code>
        </span>
      </div>
      <div className="field">
        <span className="lab">{t("settings.version")}</span>
        <span>{targetText(s.target)}</span>
      </div>
      <div className="field">
        <span className="lab">{t("settings.deleteTitle")}</span>
        <span>
          <button type="button" className="danger" onClick={() => setDeleting(true)}>
            <Icon name="trash" />
            {t("settings.delete")}
          </button>
          <br />
          <span className="s muted">{t("settings.deleteHint")}</span>
        </span>
      </div>
      {deleting && (
        <Modal
          title={t("settings.deleteTitle")}
          onClose={() => setDeleting(false)}
          closeLabel={t("common.close")}
          lead={t("settings.deleteLead", { id: s.gateway_id })}
          actions={
            <button
              type="button"
              className="danger"
              disabled={typed !== s.gateway_id}
              onClick={() => run(() => api.remove(s.gateway_id, purge), props.onDeleted)}
            >
              {t("settings.deleteSubmit")}
            </button>
          }
        >
          <div className="form">
            <input
              type="text"
              aria-label={t("servers.gatewayId")}
              value={typed}
              onChange={(e) => setTyped(e.target.value)}
            />
            <span className="toggle-row">
              <Toggle label={t("settings.purge")} checked={purge} onChange={setPurge} />
              <span>{t("settings.purge")}</span>
            </span>
          </div>
        </Modal>
      )}
    </div>
  );
}
