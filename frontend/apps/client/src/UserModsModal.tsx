import { useTranslation } from "@end-ship/i18n";
import { IconButton, Modal } from "@end-ship/ui";
import { open } from "@tauri-apps/plugin-dialog";
import { useCallback, useEffect, useState } from "react";
import { type UserMod, api, errorMessage } from "./api";

export function UserModsModal({ gwKey, onClose }: { gwKey: string; onClose: () => void }) {
  const { t } = useTranslation("client");
  const [mods, setMods] = useState<UserMod[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const load = useCallback(() => {
    api
      .userMods(gwKey)
      .then(setMods)
      .catch((e) => setError(errorMessage(t, e)));
  }, [gwKey, t]);
  useEffect(() => {
    load();
  }, [load]);
  const run = (f: () => Promise<unknown>) => {
    setError(null);
    f()
      .then(load)
      .catch((e) => setError(errorMessage(t, e)));
  };
  const add = () =>
    run(async () => {
      const picked = await open({
        multiple: true,
        filters: [{ name: "jar", extensions: ["jar"] }],
      });
      const paths = picked === null ? [] : Array.isArray(picked) ? picked : [picked];
      for (const p of paths) await api.addUserMod(gwKey, p);
    });
  const head = (
    <span style={{ display: "flex", gap: 2 }}>
      <IconButton icon="file-plus" label={t("usermods.addFile")} onClick={add} />
      <IconButton
        icon="folder"
        label={t("usermods.openFolder")}
        onClick={() => run(() => api.openFolder(gwKey, true))}
      />
    </span>
  );
  return (
    <Modal
      title={t("usermods.title")}
      onClose={onClose}
      closeLabel={t("common.close")}
      lead={t("usermods.lead")}
      wide
      actions={head}
    >
      {error && <p className="error">{error}</p>}
      {mods && mods.length === 0 && <p className="muted">{t("usermods.empty")}</p>}
      {mods && mods.length > 0 && (
        <table className="rows">
          <thead>
            <tr>
              <th>{t("usermods.mod")}</th>
              <th>{t("usermods.file")}</th>
              <th>{t("usermods.state")}</th>
              <th />
            </tr>
          </thead>
          <tbody>
            {mods.map((m) => (
              <tr key={m.file_name}>
                <td>{m.mod_id ?? "—"}</td>
                <td className="muted mono">{m.file_name}</td>
                {m.state.state === "enabled" && <td className="ok">{t("usermods.enabled")}</td>}
                {m.state.state === "forced" && <td className="warn">{t("usermods.forced")}</td>}
                {m.state.state === "disabled" && (
                  <td className="warn">{t(`usermods.reason.${m.state.reason}`)}</td>
                )}
                <td className="num">
                  {m.state.state === "disabled" && (
                    <button
                      type="button"
                      className="link"
                      onClick={() => run(() => api.forceUserMod(gwKey, m.file_name, true))}
                    >
                      {t("usermods.force")}
                    </button>
                  )}
                  {m.state.state === "forced" && (
                    <button
                      type="button"
                      className="link"
                      onClick={() => run(() => api.forceUserMod(gwKey, m.file_name, false))}
                    >
                      {t("usermods.unforce")}
                    </button>
                  )}
                  <IconButton
                    icon="trash"
                    label={t("usermods.remove")}
                    onClick={() => run(() => api.removeUserMod(gwKey, m.file_name))}
                  />
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
    </Modal>
  );
}
