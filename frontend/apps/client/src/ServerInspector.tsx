import { useTranslation } from "@end-ship/i18n";
import { IconButton, Modal } from "@end-ship/ui";
import { useEffect, useState } from "react";
import { type GatewayDetails, api, displayName, errorMessage, loaderText } from "./api";

/** Minecraft サーバ本体の情報（読み取り専用）。Gateway の情報はここに出さない */
export function ServerInspector({ gwKey, onClose }: { gwKey: string; onClose: () => void }) {
  const { t } = useTranslation("client");
  const [d, setD] = useState<GatewayDetails | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    api
      .details(gwKey)
      .then(setD)
      .catch((e) => setError(errorMessage(t, e)));
  }, [gwKey, t]);
  return (
    <Modal
      title={t("server.title", { name: d ? displayName(d) : "" })}
      onClose={onClose}
      closeLabel={t("common.close")}
      lead={d && !d.live ? t("server.stale") : undefined}
    >
      {error && <p className="error">{error}</p>}
      {d && (
        <table className="kv" style={{ width: "100%" }}>
          <tbody>
            <tr>
              <td className="muted">{t("server.minecraft")}</td>
              <td>{d.target.mc_version}</td>
            </tr>
            <tr>
              <td className="muted">{t("server.loader")}</td>
              <td>{loaderText(d.target)}</td>
            </tr>
            <tr>
              <td className="muted">{t("server.address")}</td>
              <td>
                <span className="mono">{d.server_address ?? "—"}</span>
                {d.server_address && (
                  <IconButton
                    icon="copy"
                    label={t("server.copy")}
                    onClick={() => {
                      navigator.clipboard?.writeText(d.server_address ?? "").catch(() => {});
                    }}
                  />
                )}
              </td>
            </tr>
          </tbody>
        </table>
      )}
    </Modal>
  );
}
