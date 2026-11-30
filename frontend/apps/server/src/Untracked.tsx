import type { ChangeOp, ImportAs, UntrackedFile } from "@end-ship/api-types";
import { useTranslation } from "@end-ship/i18n";
import { useEffect, useState } from "react";
import { api } from "./api";
import { errorText } from "./util";

type Choice = ImportAs | "skip" | "";

/** 管理外のファイル（server-mod-apply 3.3）。Modrinth で見つかったものは既定で取り込む */
export function Untracked(props: {
  id: string;
  onImport: (ops: ChangeOp[]) => void;
  onCancel: () => void;
}) {
  const { t } = useTranslation("server");
  const [files, setFiles] = useState<UntrackedFile[] | null>(null);
  const [choice, setChoice] = useState<Record<string, Choice>>({});
  const [error, setError] = useState<string | null>(null);
  const { id } = props;
  useEffect(() => {
    api
      .untracked(id)
      .then((r) => {
        setFiles(r.files);
        setChoice(Object.fromEntries(r.files.map((f) => [f.file, f.modrinth ? "modrinth" : ""])));
      })
      .catch((e) => setError(errorText(e)));
  }, [id]);
  // 手で変えられた Gateway のファイルは取り込まず、「戻す」だけを出す
  const importable = files?.filter((f) => f.reason === "unmanaged") ?? [];
  const restore = async (file: string) => {
    setError(null);
    try {
      await api.restore(id, file);
      const r = await api.untracked(id);
      setFiles(r.files);
    } catch (e) {
      setError(errorText(e));
    }
  };
  const undecided = importable.some((f) => !f.modrinth && !choice[f.file]);
  const submit = async () => {
    setError(null);
    try {
      for (const f of importable) if (choice[f.file] === "skip") await api.ignore(id, f.sha512);
      const ops: ChangeOp[] = importable
        .filter((f) => choice[f.file] && choice[f.file] !== "skip")
        .map((f) => ({ op: "import", file: f.file, as: choice[f.file] as ImportAs }));
      if (ops.length > 0) props.onImport(ops);
      else props.onCancel();
    } catch (e) {
      setError(errorText(e));
    }
  };
  return (
    <>
      <h1 style={{ marginTop: 16 }}>{t("untracked.title")}</h1>
      <p className="muted">{t("untracked.lead")}</p>
      {error && <p className="error">{error}</p>}
      {files && files.length === 0 && <p className="muted">{t("untracked.none")}</p>}
      {files && files.length > 0 && (
        <div className="tw">
          <table style={{ marginTop: 16, maxWidth: 860 }}>
            <thead>
              <tr>
                <th>{t("untracked.import")}</th>
                <th>{t("untracked.file")}</th>
                <th>{t("untracked.modrinth")}</th>
                <th>{t("untracked.version")}</th>
                <th>{t("untracked.how")}</th>
              </tr>
            </thead>
            <tbody>
              {files.map((f) => (
                <tr key={f.file}>
                  <td>
                    {f.modrinth && f.reason === "unmanaged" && (
                      <input
                        type="checkbox"
                        aria-label={`${t("untracked.import")}: ${f.file}`}
                        checked={choice[f.file] === "modrinth"}
                        onChange={(e) =>
                          setChoice({
                            ...choice,
                            [f.file]: e.currentTarget.checked ? "modrinth" : "",
                          })
                        }
                      />
                    )}
                  </td>
                  <td className="mono">
                    {f.file}
                    {f.reason !== "unmanaged" && (
                      <span className="s warn"> {t(`untracked.reason.${f.reason}`)}</span>
                    )}
                  </td>
                  <td className={f.modrinth ? undefined : "faint"}>
                    {f.modrinth?.title ?? t("untracked.notFound")}
                  </td>
                  <td className="mono">{f.modrinth?.version_number ?? f.meta?.version ?? "—"}</td>
                  <td>
                    {f.reason === "modified" && (
                      <button type="button" onClick={() => restore(f.file)}>
                        {t("untracked.restore")}
                      </button>
                    )}
                    {!f.modrinth && f.reason === "unmanaged" && (
                      <select
                        aria-label={`${t("untracked.how")}: ${f.file}`}
                        value={choice[f.file] ?? ""}
                        onChange={(e) =>
                          setChoice({ ...choice, [f.file]: e.currentTarget.value as Choice })
                        }
                      >
                        <option value="">{t("untracked.choose")}</option>
                        <option value="custom">{t("untracked.custom")}</option>
                        <option value="server_only">{t("untracked.serverOnly")}</option>
                        <option value="skip">{t("untracked.skip")}</option>
                      </select>
                    )}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
      {undecided && <p className="s warn">{t("untracked.needsChoice")}</p>}
      <div style={{ marginTop: 24, display: "flex", gap: 8 }}>
        {importable.length > 0 && (
          <button type="button" className="primary" disabled={undecided} onClick={submit}>
            {t("untracked.import")}
          </button>
        )}
        <button type="button" onClick={props.onCancel}>
          {t("untracked.later")}
        </button>
      </div>
    </>
  );
}
