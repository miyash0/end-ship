import type { ChangeOp, ChangeResponse } from "@end-ship/api-types";
import { useTranslation } from "@end-ship/i18n";
import { Icon, Toggle } from "@end-ship/ui";
import { useEffect, useState } from "react";
import { api } from "./api";
import { errorText } from "./util";

/** 変更の確認（プレビュー → 反映） */
export function Preview(props: {
  id: string;
  ops: ChangeOp[];
  onDone: () => void;
  onCancel: () => void;
}) {
  const { t } = useTranslation("server");
  const [r, setR] = useState<ChangeResponse | null>(null);
  const [publish, setPublish] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const { id, ops } = props;
  useEffect(() => {
    api
      .change(id, { ops, dry_run: true, publish: true })
      .then(setR)
      .catch((e) => setError(errorText(e)));
  }, [id, ops]);
  const apply = async () => {
    setBusy(true);
    setError(null);
    try {
      await api.change(id, { ops, dry_run: false, publish });
      props.onDone();
    } catch (e) {
      setError(errorText(e));
      setBusy(false);
    }
  };
  const p = r?.preview;
  const empty =
    p &&
    !p.added.length &&
    !p.updated.length &&
    !p.removed.length &&
    !p.modified.length &&
    !p.target_changed;
  const serverWrites = p ? p.added.filter((a) => a.server).length + p.updated.length : 0;
  return (
    <>
      <h1 style={{ marginTop: 16 }}>{t("preview.title")}</h1>
      {p && <p className="s muted">{t("preview.range", { from: p.from_revision })}</p>}
      {error && <p className="error">{t("common.error", { message: error })}</p>}
      {!p && !error && <p className="muted">{t("common.loading")}</p>}
      {p && (
        <ul className="list" style={{ marginTop: 28, maxWidth: 620 }}>
          {p.target_changed && <li className="warn">{t("preview.targetChanged")}</li>}
          {p.added.map((a) => (
            <li key={a.item_id} title={t("preview.added")}>
              <Icon name="plus" /> {a.title} <span className="muted mono">{a.version}</span>
              {a.reason === "dependency" && (
                <span className="s muted"> · {t("preview.dependency")}</span>
              )}
              {!a.server && <span className="s muted"> · {t("preview.clientOnly")}</span>}
            </li>
          ))}
          {p.updated.map((u) => (
            <li key={u.item_id} title={t("preview.updated")}>
              <Icon name="up" /> {u.title}{" "}
              <span className="muted mono">
                {u.from} → {u.to}
              </span>
            </li>
          ))}
          {p.modified.map((m) => (
            <li key={m.item_id} title={t("preview.modified")}>
              <Icon name="edit" /> {m.title}{" "}
              <span className="s muted">· {t(`mods.${m.requirement}`)}</span>
            </li>
          ))}
          {p.removed.map((x) => (
            <li key={x.item_id} title={t("preview.removed")}>
              <Icon name="minus" /> {x.title} <span className="muted mono">{x.version}</span>
            </li>
          ))}
        </ul>
      )}
      {empty && <p className="muted">{t("preview.noChanges")}</p>}
      {p && !empty && (
        <>
          <p className="s muted" style={{ marginTop: 28 }}>
            {t("preview.serverNote", { count: serverWrites })}
          </p>
          <div style={{ marginTop: 20, display: "grid", gap: 4, maxWidth: 620 }}>
            <span className="toggle-row">
              <Toggle label={t("preview.publishNow")} checked={publish} onChange={setPublish} />
              <span>{t("preview.publishNow")}</span>
            </span>
            <span className="s muted">{t("preview.publishHint")}</span>
          </div>
        </>
      )}
      <div style={{ marginTop: 32, display: "flex", gap: 8 }}>
        {p && !empty && (
          <button type="button" className="primary" disabled={busy} onClick={apply}>
            {t("preview.apply")}
          </button>
        )}
        <button type="button" onClick={props.onCancel}>
          {t("preview.cancel")}
        </button>
      </div>
    </>
  );
}
