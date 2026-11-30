import type { ChangeOp, Item } from "@end-ship/api-types";
import { useTranslation } from "@end-ship/i18n";
import { Icon, IconButton, Toggle } from "@end-ship/ui";
import { useEffect, useRef, useState } from "react";
import { api } from "./api";
import { onClient, onServer } from "./util";

function Mark({ on }: { on: boolean }) {
  const { t } = useTranslation("server");
  return on ? (
    <td className="ok" title={t("mods.needed")}>
      <Icon name="check" />
    </td>
  ) : (
    <td className="faint" title={t("mods.notNeeded")}>
      —
    </td>
  );
}

export function ModsTab(props: {
  id: string;
  items: Item[];
  onChange: (ops: ChangeOp[]) => void;
  onUntracked: () => void;
}) {
  const { items, onChange } = props;
  const { t } = useTranslation("server");
  const [project, setProject] = useState("");
  const [optional, setOptional] = useState(false);
  const [note, setNote] = useState<string | null>(null);
  const [untracked, setUntracked] = useState(0);
  const fileInput = useRef<HTMLInputElement>(null);
  useEffect(() => {
    api
      .untracked(props.id)
      .then((r) => setUntracked(r.files.length))
      .catch(() => setUntracked(0));
  }, [props.id]);
  const upload = async (files: FileList | null) => {
    setNote(null);
    try {
      const ops: ChangeOp[] = [];
      for (const f of Array.from(files ?? [])) {
        const r = await api.upload(f);
        ops.push({
          op: "add_custom",
          sha512: r.sha512,
          requirement: optional ? "optional" : "required",
          tags: [],
          comment: null,
          env: null,
        });
      }
      if (ops.length > 0) onChange(ops);
    } catch (e) {
      setNote(e instanceof Error ? e.message : String(e));
    }
  };
  const checkUpdates = async () => {
    setNote(null);
    try {
      const o = await api.outdated(props.id);
      if (o.length === 0) setNote(t("mods.upToDate"));
      else onChange([{ op: "update", item_ids: null }]);
    } catch (e) {
      setNote(e instanceof Error ? e.message : String(e));
    }
  };
  const add = () => {
    if (!project.trim()) return;
    onChange([
      {
        op: "add_modrinth",
        project: project.trim(),
        requirement: optional ? "optional" : "required",
        tags: [],
        comment: null,
      },
    ]);
  };
  const explicit = items.filter((i) => i.reason === "explicit" && i.kind === "mod");
  const deps = items.filter((i) => i.reason === "dependency" && i.kind === "mod");
  const row = (i: Item, dep: boolean) => (
    <tr key={i.item_id} className={dep ? "dep" : undefined}>
      <td>
        {dep ? `↳ ${i.title}` : i.title}
        {i.tags.length > 0 && <span className="s faint"> {i.tags.join(", ")}</span>}
      </td>
      <td>
        {dep
          ? t("mods.dependency", { req: t(`mods.${i.requirement}`) })
          : t(`mods.${i.requirement}`)}
      </td>
      <Mark on={onServer(i)} />
      <Mark on={onClient(i)} />
      <td className="mono">{i.mod?.version.version_number ?? ""}</td>
      <td className="act">
        {!dep && (
          <>
            <Toggle
              label={t("mods.requiredToggle")}
              checked={i.requirement === "required"}
              onChange={(on) =>
                onChange([
                  {
                    op: "set",
                    item_id: i.item_id,
                    requirement: on ? "required" : "optional",
                    tags: null,
                    comment: null,
                  },
                ])
              }
            />
            <IconButton
              icon="trash"
              label={t("mods.remove")}
              onClick={() => onChange([{ op: "remove", item_id: i.item_id }])}
            />
          </>
        )}
      </td>
    </tr>
  );
  return (
    <div>
      <div className="toolbar">
        <input
          type="text"
          placeholder={t("mods.addPlaceholder")}
          aria-label={t("mods.addPlaceholder")}
          value={project}
          onChange={(e) => setProject(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter") add();
          }}
        />
        <IconButton icon="plus" label={t("mods.add")} onClick={add} />
        <IconButton
          icon="upload"
          label={t("mods.upload")}
          onClick={() => fileInput.current?.click()}
        />
        <input
          ref={fileInput}
          type="file"
          accept=".jar"
          multiple
          hidden
          aria-label={t("mods.upload")}
          onChange={(e) => upload(e.currentTarget.files)}
        />
        <IconButton icon="refresh" label={t("mods.checkUpdates")} onClick={checkUpdates} />
        <span className="toggle-row s muted">
          <Toggle label={t("mods.optionalAdd")} checked={optional} onChange={setOptional} />
          {t("mods.optionalAdd")}
        </span>
      </div>
      {untracked > 0 && (
        <p>
          <button type="button" className="link s warn" onClick={props.onUntracked}>
            {t("mods.untracked", { count: untracked })}
          </button>
        </p>
      )}
      {note && <p className="s muted">{note}</p>}
      {items.length === 0 ? (
        <p className="muted">{t("mods.empty")}</p>
      ) : (
        <div className="tw">
          <table>
            <thead>
              <tr>
                <th>{t("mods.mod")}</th>
                <th>{t("mods.kind")}</th>
                <th>{t("mods.server")}</th>
                <th>{t("mods.client")}</th>
                <th>{t("mods.version")}</th>
                <th />
              </tr>
            </thead>
            <tbody>
              {explicit.map((i) => [
                row(i, false),
                ...deps
                  .filter((d) => i.mod?.depends_on.includes(d.item_id))
                  .map((d) => row(d, true)),
              ])}
              {deps
                .filter((d) => !explicit.some((i) => i.mod?.depends_on.includes(d.item_id)))
                .map((d) => row(d, true))}
            </tbody>
          </table>
        </div>
      )}
    </div>
  );
}
