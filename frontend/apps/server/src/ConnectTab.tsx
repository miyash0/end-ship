import type { GatewaySummary, TokenInfo } from "@end-ship/api-types";
import { useTranslation } from "@end-ship/i18n";
import { IconButton } from "@end-ship/ui";
import { useEffect, useState } from "react";
import { CodeModal } from "./CodeModal";
import { api } from "./api";
import { errorText } from "./util";

export function ConnectTab({
  summary,
  onChanged,
}: { summary: GatewaySummary; onChanged: () => void }) {
  const { t } = useTranslation("server");
  const id = summary.gateway_id;
  const [publicUrl, setPublicUrl] = useState("");
  const [address, setAddress] = useState(summary.server_address ?? "");
  const [token, setToken] = useState<TokenInfo | null>(null);
  const [code, setCode] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    api.config().then((c) => setPublicUrl(c.public_url ?? ""));
    api
      .tokenInfo(id)
      .then(setToken)
      .catch(() => setToken(null));
  }, [id]);
  const run = async (f: () => Promise<unknown>) => {
    setError(null);
    try {
      await f();
      onChanged();
    } catch (e) {
      setError(errorText(e));
    }
  };
  const rotate = () => {
    if (!window.confirm(t("connect.rotateConfirm"))) return;
    run(async () => {
      const r = await api.rotateToken(id);
      setCode(r.connection_code);
      setToken(await api.tokenInfo(id));
    });
  };
  return (
    <div className="fields">
      {error && <p className="error">{error}</p>}
      <div className="field">
        <span className="lab">{t("connect.publicUrl")}</span>
        <span>
          <span className="field-row">
            <input
              type="text"
              aria-label={t("connect.publicUrl")}
              value={publicUrl}
              onChange={(e) => setPublicUrl(e.target.value)}
              style={{ width: "100%", maxWidth: 420 }}
            />
            <button type="button" onClick={() => run(() => api.setConfig("public_url", publicUrl))}>
              {t("connect.save")}
            </button>
          </span>
          <span className="s muted">{t("connect.publicUrlHint")}</span>
        </span>
      </div>
      <div className="field">
        <span className="lab">{t("connect.code")}</span>
        <span className="field-row">
          <span>
            {t("connect.issued")}
            {token && (
              <>
                <br />
                <span className="s muted">
                  {token.created_at.slice(0, 10)} ·{" "}
                  {token.last_used_at
                    ? t("connect.lastUsed", {
                        at: token.last_used_at.replace("T", " ").slice(0, 16),
                      })
                    : t("connect.neverUsed")}
                </span>
              </>
            )}
          </span>
          <IconButton icon="refresh" label={t("connect.rotate")} onClick={rotate} />
        </span>
      </div>
      <div className="field">
        <span className="lab">{t("connect.address")}</span>
        <span>
          <span className="field-row">
            <input
              type="text"
              aria-label={t("connect.address")}
              value={address}
              onChange={(e) => setAddress(e.target.value)}
            />
            <button
              type="button"
              onClick={() => run(() => api.update(id, { server_address: address || null }))}
            >
              {t("connect.save")}
            </button>
          </span>
          <span className="s muted">{t("connect.optional")}</span>
        </span>
      </div>
      {code && <CodeModal code={code} onClose={() => setCode(null)} />}
    </div>
  );
}
