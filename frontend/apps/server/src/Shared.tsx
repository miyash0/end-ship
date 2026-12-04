import type { ChangeOp, ChangeResponse, Preview } from "@end-ship/api-types";
import { useTranslation } from "@end-ship/i18n";
import { Button, Icon, Toggle } from "@end-ship/ui";
import { useEffect, useState } from "react";
import { api } from "./api";
import { errorText } from "./util";

/** 変更の一覧。変更の種類をアイコンで表す */
export function ChangeList({ p }: { p: Preview }) {
  const { t } = useTranslation("server");
  return (
    <ul className="list changes">
      {p.target_changed && (
        <li>
          <Icon name="edit" />
          <span>{t("preview.targetChanged")}</span>
        </li>
      )}
      {p.added.map((a) => (
        <li key={`a:${a.item_id}`}>
          <span className="i ok" role="img" aria-label={t("preview.added")}>
            <Icon name="plus" />
          </span>
          <span>
            {a.title} <span className="muted mono">{a.version}</span>
            {a.reason === "dependency" && (
              <span className="s muted"> · {t("preview.dependency")}</span>
            )}
            {!a.server && <span className="s muted"> · {t("preview.clientOnly")}</span>}
          </span>
        </li>
      ))}
      {p.updated.map((u) => (
        <li key={`u:${u.item_id}`}>
          <span className="i" role="img" aria-label={t("preview.updated")}>
            <Icon name="up" />
          </span>
          <span>
            {u.title}{" "}
            <span className="muted mono">
              {u.from} → {u.to}
            </span>
          </span>
        </li>
      ))}
      {p.modified.map((m) => (
        <li key={`m:${m.item_id}`}>
          <span className="i" role="img" aria-label={t("preview.modified")}>
            <Icon name="edit" />
          </span>
          <span>
            {m.title} <span className="s muted">· {t(`mods.${m.requirement}`)}</span>
          </span>
        </li>
      ))}
      {p.removed.map((x) => (
        <li key={`r:${x.item_id}`}>
          <span className="i danger" role="img" aria-label={t("preview.removed")}>
            <Icon name="minus" />
          </span>
          <span>
            {x.title} <span className="muted mono">{x.version}</span>
          </span>
        </li>
      ))}
    </ul>
  );
}

/** 変更の確認（プレビュー → 反映）。「戻る」では何も変えない */
export function ChangePreview(props: {
  id: string;
  ops: ChangeOp[];
  onBack: () => void;
  onApplied: (r: ChangeResponse) => void;
}) {
  const { t } = useTranslation("server");
  const { id, ops } = props;
  const [r, setR] = useState<ChangeResponse | null>(null);
  const [publish, setPublish] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  useEffect(() => {
    api
      .change(id, { ops, dry_run: true, publish: true })
      .then(setR)
      .catch((e) => setError(errorText(t, e)));
  }, [id, ops, t]);
  const apply = async () => {
    setBusy(true);
    setError(null);
    try {
      props.onApplied(await api.change(id, { ops, dry_run: false, publish }));
    } catch (e) {
      setError(errorText(t, e));
      setBusy(false);
    }
  };
  const p = r?.preview;
  const empty = p ? isEmpty(p) : false;
  const serverWrites = p ? p.added.filter((a) => a.server).length + p.updated.length : 0;
  return (
    <div className="stack">
      {p && <p className="s muted">{t("preview.range", { from: p.from_revision ?? "—" })}</p>}
      {!p && !error && <p className="muted">{t("common.loading")}</p>}
      {p && !empty && <ChangeList p={p} />}
      {empty && <p className="muted">{t("preview.noChanges")}</p>}
      {p && !empty && (
        <>
          {serverWrites > 0 && (
            <p className="s muted">{t("preview.serverNote", { count: serverWrites })}</p>
          )}
          <div className="stack-sm">
            <Toggle
              label={t("preview.publishNow")}
              checked={publish}
              onChange={setPublish}
              text={t("preview.publishNow")}
            />
            <span className="s muted">{t("preview.publishHint")}</span>
          </div>
        </>
      )}
      {error && (
        <p className="error s" role="alert">
          {error}
        </p>
      )}
      <div className="actions">
        <Button onClick={props.onBack}>{t("preview.back")}</Button>
        {p && !empty && (
          <Button variant="primary" busy={busy} onClick={apply}>
            {t("preview.apply")}
          </Button>
        )}
      </div>
    </div>
  );
}

function isEmpty(p: Preview): boolean {
  return (
    !p.added.length &&
    !p.updated.length &&
    !p.removed.length &&
    !p.modified.length &&
    !p.target_changed
  );
}
