import type { ChangeOp, Item, SyncPolicy } from "@end-ship/api-types";
import { useTranslation } from "@end-ship/i18n";
import { Button, IconButton, Modal, Seg, Step, Toggle } from "@end-ship/ui";
import { useCallback, useEffect, useRef, useState } from "react";
import { ChangePreview } from "./Shared";
import { api } from "./api";
import { errorText, size } from "./util";

type Stage = "list" | "add" | "preview";
const depth: Record<Stage, number> = { list: 0, add: 1, preview: 2 };

/** 配布ファイルの確認と変更。一覧 → 追加 → 変更の確認 を、同じモーダルの中で進む・戻る */
export function FilesModal(props: {
  id: string;
  name: string;
  onClose: () => void;
  onChanged: () => void;
}) {
  const { t } = useTranslation("server");
  const { id } = props;
  const [stage, setStage] = useState<Stage>("list");
  const [back, setBack] = useState(false);
  const [returnTo, setReturnTo] = useState<Stage>("list");
  const [ops, setOps] = useState<ChangeOp[]>([]);
  const [items, setItems] = useState<Item[] | null>(null);
  const [picked, setPicked] = useState<File | null>(null);
  const [target, setTarget] = useState("");
  const [policy, setPolicy] = useState<SyncPolicy>("once");
  const [optional, setOptional] = useState(false);
  const [applied, setApplied] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const input = useRef<HTMLInputElement>(null);

  const load = useCallback(() => {
    api
      .detail(id)
      .then((d) => setItems(d.items))
      .catch((e) => setError(errorText(t, e)));
  }, [id, t]);
  useEffect(() => {
    load();
  }, [load]);

  const go = (to: Stage) => {
    setBack(depth[to] < depth[stage]);
    setStage(to);
    setError(null);
  };
  const files = (items ?? []).filter((i) => i.kind === "file");

  const submit = async () => {
    if (!picked) return;
    setBusy(true);
    setError(null);
    try {
      const r = await api.uploadFile(picked);
      setOps([
        {
          op: "add_file",
          sha512: r.sha512,
          path: target.trim(),
          policy,
          requirement: optional ? "optional" : "required",
        },
      ]);
      setReturnTo("add");
      setApplied(false);
      go("preview");
    } catch (e) {
      setError(errorText(t, e));
    } finally {
      setBusy(false);
    }
  };

  const titles: Record<Stage, string> = {
    list: t("files.title", { name: props.name }),
    add: t("files.addTitle"),
    preview: t("preview.title"),
  };

  let body: React.ReactNode;
  if (stage === "list") {
    body = (
      <Step id="list" back={back}>
        <div className="stack">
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
                e.currentTarget.value = "";
                if (!f) return;
                setPicked(f);
                setTarget(`config/${f.name}`);
                setPolicy("once");
                setOptional(false);
                go("add");
              }}
            />
          </div>
          {applied && <output className="ok s note-out">{t("mods.applied")}</output>}
          {items && files.length === 0 && <p className="muted">{t("files.empty")}</p>}
          {files.length > 0 && (
            <div className="tw">
              <table className="rows">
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
                      <td className="mono">{f.path}</td>
                      <td>{t(`files.${f.file?.policy ?? "once"}`)}</td>
                      <td>{t(`files.${f.requirement}`)}</td>
                      <td className="num">{size(f.size)}</td>
                      <td className="num">
                        <IconButton
                          icon="trash"
                          label={t("files.remove")}
                          align="end"
                          onClick={() => {
                            setOps([{ op: "remove", item_id: f.item_id }]);
                            setReturnTo("list");
                            setApplied(false);
                            go("preview");
                          }}
                        />
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
        </div>
      </Step>
    );
  } else if (stage === "add") {
    body = (
      <Step id="add" back={back}>
        <form
          className="stack"
          onSubmit={(e) => {
            e.preventDefault();
            if (target.trim() && !busy) void submit();
          }}
        >
          <p className="s muted">
            {t("files.source")}: <span className="mono">{picked?.name}</span>
          </p>
          <label className="field">
            <span className="s muted">{t("files.target")}</span>
            <input
              type="text"
              className="mono"
              value={target}
              onChange={(e) => setTarget(e.target.value)}
            />
          </label>
          <div className="field">
            <span className="s muted">{t("files.policy")}</span>
            <Seg
              name="policy"
              label={t("files.policy")}
              value={policy}
              onChange={setPolicy}
              options={[
                { value: "once", label: t("files.once") },
                { value: "always", label: t("files.always") },
              ]}
            />
          </div>
          <Toggle
            label={t("files.optionalToggle")}
            checked={optional}
            onChange={setOptional}
            text={t("files.optionalToggle")}
          />
          <div className="actions">
            <Button
              variant="primary"
              type="submit"
              busy={busy}
              disabled={!target.trim()}
              reason={t("files.target")}
            >
              {t("files.submit")}
            </Button>
          </div>
        </form>
      </Step>
    );
  } else {
    body = (
      <Step id="preview" back={back}>
        <ChangePreview
          id={id}
          ops={ops}
          onBack={() => go(returnTo)}
          onApplied={() => {
            props.onChanged();
            setApplied(true);
            load();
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
            onClick={() => go(stage === "preview" ? returnTo : "list")}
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
