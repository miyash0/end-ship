import type { ChangeOp, Item } from "@end-ship/api-types";
import { useTranslation } from "@end-ship/i18n";
import { Icon, IconButton, Toggle } from "@end-ship/ui";
import { useState } from "react";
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

export function ModsTab({
  items,
  onChange,
}: { items: Item[]; onChange: (ops: ChangeOp[]) => void }) {
  const { t } = useTranslation("server");
  const [project, setProject] = useState("");
  const [optional, setOptional] = useState(false);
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
  const explicit = items.filter((i) => i.reason === "explicit");
  const deps = items.filter((i) => i.reason === "dependency");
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
        <span className="toggle-row s muted">
          <Toggle label={t("mods.optionalAdd")} checked={optional} onChange={setOptional} />
          {t("mods.optionalAdd")}
        </span>
      </div>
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
