import { useTranslation } from "@end-ship/i18n";
import { IconButton, Modal, useToast } from "@end-ship/ui";
import { useEffect, useState } from "react";
import { type GatewayDetails, api, displayName, errorMessage, loaderText } from "./api";

/** MC サーバの情報と、インスタンスのフォルダを開く操作 */
export function ServerInfoModal({ gwKey, onClose }: { gwKey: string; onClose: () => void }) {
  const { t } = useTranslation("client");
  const toast = useToast();
  const [d, setD] = useState<GatewayDetails | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    api
      .details(gwKey)
      .then(setD)
      .catch((e) => setError(errorMessage(t, e)));
  }, [gwKey, t]);
  const tag = d && !d.live ? <span className="s muted"> ({t("server.staleTag")})</span> : null;
  return (
    <Modal
      title={t("server.title", { name: d ? displayName(d) : "" })}
      onClose={onClose}
      closeLabel={t("common.close")}
      lead={d && !d.live ? t("server.stale") : undefined}
    >
      {error && (
        <p className="error" role="alert">
          {error}
        </p>
      )}
      {d && (
        <table className="kv" style={{ width: "100%" }}>
          <tbody>
            <tr>
              <td className="muted">{t("server.minecraft")}</td>
              <td>
                {d.target.mc_version}
                {tag}
              </td>
            </tr>
            <tr>
              <td className="muted">{t("server.loader")}</td>
              <td>
                {loaderText(d.target)}
                {tag}
              </td>
            </tr>
            <tr>
              <td className="muted">{t("server.address")}</td>
              <td>
                <span className="mono">{d.server_address ?? "—"}</span>
                {tag}
                {d.server_address && (
                  <IconButton
                    icon="copy"
                    label={t("server.copy")}
                    onClick={() => {
                      navigator.clipboard?.writeText(d.server_address ?? "").catch(() => {});
                      toast.success(t("server.copied"));
                    }}
                  />
                )}
              </td>
            </tr>
            <tr>
              <td className="muted">{t("server.instance")}</td>
              <td>
                <IconButton
                  icon="folder"
                  label={t("server.openFolder")}
                  onClick={() =>
                    api.openFolder(gwKey, false).catch((e) => toast.error(errorMessage(t, e)))
                  }
                />
              </td>
            </tr>
          </tbody>
        </table>
      )}
    </Modal>
  );
}
