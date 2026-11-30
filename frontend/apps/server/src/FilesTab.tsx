import type { ChangeOp, Item, SyncPolicy } from "@end-ship/api-types";
import { useTranslation } from "@end-ship/i18n";
import { IconButton, Seg, Toggle } from "@end-ship/ui";
import { useRef, useState } from "react";
import { api } from "./api";
import { errorText } from "./util";

function size(n: number): string {
  return n < 1024
    ? `${n} B`
    : n < 1048576
      ? `${Math.round(n / 1024)} KB`
      : `${(n / 1048576).toFixed(1)} MB`;
}

/** 配布するファイル（file-sync 4.1） */
export function FilesTab({
  items,
  onChange,
}: { items: Item[]; onChange: (ops: ChangeOp[]) => void }) {
  const { t } = useTranslation("server");
  const files = items.filter((i) => i.kind === "file");
  const input = useRef<HTMLInputElement>(null);
  const [picked, setPicked] = useState<File | null>(null);
  const [target, setTarget] = useState("");
  const [policy, setPolicy] = useState<SyncPolicy>("once");
  const [optional, setOptional] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const submit = async () => {
    if (!picked) return;
    setError(null);
    try {
      const r = await api.uploadFile(picked);
      onChange([
        {
          op: "add_file",
          sha512: r.sha512,
          path: target,
          policy,
          requirement: optional ? "optional" : "required",
        },
      ]);
    } catch (e) {
      setError(errorText(e));
    }
  };
  return (
    <div>
      <div className="toolbar">
        <IconButton
          icon="file-plus"
          label={t("files.add")}
          onClick={() => input.current?.click()}
        />
        <input
          ref={input}
          type="file"
          hidden
          aria-label={t("files.add")}
          onChange={(e) => {
            const f = e.currentTarget.files?.[0] ?? null;
            setPicked(f);
            if (f) setTarget(`config/${f.name}`);
          }}
        />
        {picked && (
          <>
            <input
              type="text"
              aria-label={t("files.target")}
              placeholder={t("files.target")}
              value={target}
              onChange={(e) => setTarget(e.target.value)}
            />
            <Seg
              name="policy"
              value={policy}
              onChange={setPolicy}
              options={[
                { value: "once", label: t("files.once") },
                { value: "always", label: t("files.always") },
              ]}
            />
            <span className="toggle-row s muted">
              <Toggle label={t("files.optional")} checked={optional} onChange={setOptional} />
              {t("files.optional")}
            </span>
            <button type="button" className="primary" disabled={!target} onClick={submit}>
              {t("files.submit")}
            </button>
          </>
        )}
      </div>
      {error && <p className="error">{error}</p>}
      {files.length === 0 ? (
        <p className="muted">{t("files.empty")}</p>
      ) : (
        <div className="tw">
          <table>
            <thead>
              <tr>
                <th>{t("files.path")}</th>
                <th>{t("files.policy")}</th>
                <th>{t("files.kind")}</th>
                <th className="num">{t("files.size")}</th>
                <th />
              </tr>
            </thead>
            <tbody>
              {files.map((f) => (
                <tr key={f.item_id}>
                  <td>
                    <code>{f.path}</code>
                  </td>
                  <td>{t(`files.${f.file?.policy ?? "once"}`)}</td>
                  <td>{t(`mods.${f.requirement}`)}</td>
                  <td className="num">{size(f.size)}</td>
                  <td className="act">
                    <IconButton
                      icon="trash"
                      label={t("files.remove")}
                      onClick={() => onChange([{ op: "remove", item_id: f.item_id }])}
                    />
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </div>
  );
}
