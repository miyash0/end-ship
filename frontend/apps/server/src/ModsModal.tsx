import type { ChangeOp, ImportAs, Item, OutdatedItem, UntrackedFile } from "@end-ship/api-types";
import { useTranslation } from "@end-ship/i18n";
import { Button, Icon, IconButton, Modal, Step, Toggle } from "@end-ship/ui";
import { useCallback, useEffect, useRef, useState } from "react";
import { ChangePreview } from "./Shared";
import { api } from "./api";
import { errorText, onClient, onServer } from "./util";

type Choice = ImportAs | "skip" | "";
type Stage = "list" | "untracked" | "outdated" | "preview";
const depth: Record<Stage, number> = { list: 0, untracked: 1, outdated: 1, preview: 2 };

function Mark({ on }: { on: boolean }) {
  const { t } = useTranslation("server");
  return on ? (
    <span className="ok">
      <Icon name="check" />
      <span className="sr">{t("mods.needed")}</span>
    </span>
  ) : (
    <span className="muted">
      —<span className="sr">{t("mods.notNeeded")}</span>
    </span>
  );
}

/** MOD の確認と変更。一覧 → 管理外のファイル / 更新の確認 → 変更の確認 を、同じモーダルの中で進む・戻る */
export function ModsModal(props: {
  id: string;
  name: string;
  onClose: () => void;
  onChanged: () => void;
}) {
  const { t } = useTranslation("server");
  const { id } = props;
  const [stage, setStage] = useState<Stage>("list");
  const [back, setBack] = useState(false);
  const [ops, setOps] = useState<ChangeOp[]>([]);
  const [returnTo, setReturnTo] = useState<Stage>("list");
  const [items, setItems] = useState<Item[] | null>(null);
  const [untracked, setUntracked] = useState<UntrackedFile[]>([]);
  const [outdated, setOutdated] = useState<OutdatedItem[]>([]);
  const [picked, setPicked] = useState<string[]>([]);
  const [choice, setChoice] = useState<Record<string, Choice>>({});
  const [project, setProject] = useState("");
  const [optional, setOptional] = useState(false);
  const [note, setNote] = useState<{ ok: boolean; text: string } | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  const fileInput = useRef<HTMLInputElement>(null);

  const loadItems = useCallback(() => {
    api
      .detail(id)
      .then((d) => setItems(d.items))
      .catch((e) => setError(errorText(t, e)));
    api
      .untracked(id)
      .then((r) => setUntracked(r.files))
      .catch(() => setUntracked([]));
  }, [id, t]);
  useEffect(() => {
    loadItems();
  }, [loadItems]);

  const go = (to: Stage) => {
    setBack(depth[to] < depth[stage]);
    setStage(to);
    setError(null);
  };
  const preview = (next: ChangeOp[]) => {
    setOps(next);
    setNote(null);
    setReturnTo(stage);
    go("preview");
  };
  const backFromPreview = () => go(returnTo);

  const importable = untracked.filter((f) => f.reason === "unmanaged");
  const restoreList = untracked.filter((f) => f.reason !== "unmanaged");
  const explicit = (items ?? []).filter((i) => i.reason === "explicit" && i.kind === "mod");
  const deps = (items ?? []).filter((i) => i.reason === "dependency" && i.kind === "mod");

  const startUntracked = () => {
    setChoice(Object.fromEntries(untracked.map((f) => [f.file, f.modrinth ? "modrinth" : ""])));
    go("untracked");
  };
  const undecided = importable.some((f) => !f.modrinth && !choice[f.file]);
  const submitImport = async () => {
    setBusy("import");
    setError(null);
    try {
      for (const f of importable) if (choice[f.file] === "skip") await api.ignore(id, f.sha512);
      const next: ChangeOp[] = importable
        .filter((f) => choice[f.file] && choice[f.file] !== "skip")
        .map((f) => ({ op: "import", file: f.file, as: choice[f.file] as ImportAs }));
      if (next.length > 0) preview(next);
      else {
        loadItems();
        go("list");
      }
    } catch (e) {
      setError(errorText(t, e));
    } finally {
      setBusy(null);
    }
  };
  const restore = async (file: string) => {
    setError(null);
    try {
      await api.restore(id, file);
      setUntracked((await api.untracked(id)).files);
    } catch (e) {
      setError(errorText(t, e));
    }
  };

  const add = () => {
    if (!project.trim()) return;
    preview([
      {
        op: "add_modrinth",
        project: project.trim(),
        requirement: optional ? "optional" : "required",
        tags: [],
        comment: null,
      },
    ]);
  };
  const upload = async (files: FileList | null) => {
    setError(null);
    setBusy("upload");
    try {
      const next: ChangeOp[] = [];
      for (const f of Array.from(files ?? [])) {
        const r = await api.upload(f);
        next.push({
          op: "add_custom",
          sha512: r.sha512,
          requirement: optional ? "optional" : "required",
          tags: [],
          comment: null,
          env: null,
        });
      }
      if (next.length > 0) preview(next);
    } catch (e) {
      setError(errorText(t, e));
    } finally {
      setBusy(null);
      if (fileInput.current) fileInput.current.value = "";
    }
  };
  const checkUpdates = async () => {
    setError(null);
    setNote(null);
    setBusy("outdated");
    try {
      const o = await api.outdated(id);
      if (o.length === 0) setNote({ ok: true, text: t("mods.upToDate") });
      else {
        setOutdated(o);
        setPicked(o.map((x) => x.item_id));
        go("outdated");
      }
    } catch (e) {
      setError(errorText(t, e));
    } finally {
      setBusy(null);
    }
  };

  const row = (i: Item, dep: boolean) => (
    <tr key={i.item_id} className={dep ? "dep" : undefined}>
      <td>
        {dep && <Icon name="chevron-right" />}
        {i.title}
        {i.tags.length > 0 && <span className="s muted"> {i.tags.join(", ")}</span>}
      </td>
      <td>{dep ? t("mods.dependency") : t(`mods.${i.requirement}`)}</td>
      <td className="mark">
        <Mark on={onServer(i)} />
      </td>
      <td className="mark">
        <Mark on={onClient(i)} />
      </td>
      <td className="mono">{i.mod?.version.version_number ?? ""}</td>
      <td className="num">
        {!dep && (
          <span className="row-actions">
            <Toggle
              label={t("mods.requiredToggle")}
              checked={i.requirement === "required"}
              onChange={(on) =>
                preview([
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
              align="end"
              onClick={() => preview([{ op: "remove", item_id: i.item_id }])}
            />
          </span>
        )}
      </td>
    </tr>
  );

  const titles: Record<Stage, string> = {
    list: t("mods.title", { name: props.name }),
    untracked: t("untracked.title"),
    outdated: t("outdated.title"),
    preview: t("preview.title"),
  };

  let body: React.ReactNode;
  if (stage === "list") {
    body = (
      <Step id="list" back={back}>
        <div className="stack">
          <div className="toolbar">
            <input
              type="text"
              className="grow"
              aria-label={t("mods.addPlaceholder")}
              placeholder={t("mods.addPlaceholder")}
              value={project}
              onChange={(e) => setProject(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Enter") add();
              }}
            />
            <IconButton
              icon="plus"
              label={t("mods.add")}
              disabled={!project.trim()}
              reason={t("mods.addPlaceholder")}
              onClick={add}
            />
            <IconButton
              icon="upload"
              label={t("mods.upload")}
              busy={busy === "upload"}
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
            <Toggle
              label={t("mods.optionalAdd")}
              checked={optional}
              onChange={setOptional}
              text={t("mods.optionalAdd")}
            />
            <span className="grow" />
            <Button busy={busy === "outdated"} onClick={checkUpdates}>
              {t("mods.checkUpdates")}
            </Button>
          </div>
          {importable.length + restoreList.length > 0 && (
            <p className="inline-row">
              <span>{t("mods.untracked", { count: importable.length + restoreList.length })}</span>
              <Button onClick={startUntracked}>{t("mods.import")}</Button>
            </p>
          )}
          {note && (
            <output className={note.ok ? "ok s note-out" : "muted s note-out"}>{note.text}</output>
          )}
          {items && items.filter((i) => i.kind === "mod").length === 0 && (
            <p className="muted">{t("mods.empty")}</p>
          )}
          {items?.some((i) => i.kind === "mod") && (
            <div className="tw">
              <table className="rows">
                <thead>
                  <tr>
                    <th>{t("mods.name")}</th>
                    <th>{t("mods.kind")}</th>
                    <th>{t("mods.server")}</th>
                    <th>{t("mods.client")}</th>
                    <th>{t("mods.version")}</th>
                    <th />
                  </tr>
                </thead>
                <tbody>
                  {explicit.flatMap((i) => [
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
      </Step>
    );
  } else if (stage === "untracked") {
    body = (
      <Step id="untracked" back={back}>
        <div className="stack">
          <p className="muted s">{t("untracked.lead")}</p>
          {untracked.length === 0 && <p className="muted">{t("untracked.none")}</p>}
          {untracked.length > 0 && (
            <div className="tw">
              <table className="rows">
                <thead>
                  <tr>
                    <th />
                    <th>{t("untracked.file")}</th>
                    <th>{t("untracked.modrinth")}</th>
                    <th>{t("untracked.version")}</th>
                    <th>{t("untracked.how")}</th>
                  </tr>
                </thead>
                <tbody>
                  {untracked.map((f) => (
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
                      <td className={f.modrinth ? undefined : "muted"}>
                        {f.modrinth?.title ?? t("untracked.notFound")}
                      </td>
                      <td className="mono">
                        {f.modrinth?.version_number ?? f.meta?.version ?? "—"}
                      </td>
                      <td>
                        {f.reason === "modified" && (
                          <Button onClick={() => restore(f.file)}>{t("untracked.restore")}</Button>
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
          {importable.length > 0 && (
            <div className="actions">
              <Button
                variant="primary"
                busy={busy === "import"}
                disabled={undecided}
                reason={t("untracked.needsChoice")}
                onClick={submitImport}
              >
                {t("untracked.import")}
              </Button>
            </div>
          )}
        </div>
      </Step>
    );
  } else if (stage === "outdated") {
    body = (
      <Step id="outdated" back={back}>
        <div className="stack">
          <p className="muted s">{t("outdated.lead")}</p>
          <table className="rows">
            <tbody>
              {outdated.map((o) => (
                <tr key={o.item_id}>
                  <td>
                    <input
                      type="checkbox"
                      aria-label={o.title}
                      checked={picked.includes(o.item_id)}
                      onChange={(e) =>
                        setPicked(
                          e.currentTarget.checked
                            ? [...picked, o.item_id]
                            : picked.filter((x) => x !== o.item_id),
                        )
                      }
                    />
                  </td>
                  <td>{o.title}</td>
                  <td className="mono muted">
                    {o.from} → {o.to}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
          <div className="actions">
            <Button
              variant="primary"
              disabled={picked.length === 0}
              onClick={() => preview([{ op: "update", item_ids: picked }])}
            >
              {t("outdated.update")}
            </Button>
          </div>
        </div>
      </Step>
    );
  } else {
    body = (
      <Step id="preview" back={back}>
        <ChangePreview
          id={id}
          ops={ops}
          onBack={backFromPreview}
          onApplied={() => {
            props.onChanged();
            setNote({ ok: true, text: t("mods.applied") });
            loadItems();
            go("list");
          }}
        />
      </Step>
    );
  }

  return (
    <Modal
      xl
      title={titles[stage]}
      onClose={props.onClose}
      closeLabel={t("common.close")}
      before={
        stage !== "list" ? (
          <IconButton
            icon="back"
            label={t("common.back")}
            onClick={() => (stage === "preview" ? backFromPreview() : go("list"))}
          />
        ) : undefined
      }
    >
      {error && (
        <p className="error s" role="alert">
          {error}
        </p>
      )}
      {body}
    </Modal>
  );
}
