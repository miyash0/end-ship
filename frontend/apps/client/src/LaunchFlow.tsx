import { useTranslation } from "@end-ship/i18n";
import { Icon, IconButton, Modal } from "@end-ship/ui";
import { useCallback, useEffect, useRef, useState } from "react";
import { OptionalList } from "./OptionalModal";
import { type Plan, api, bytes, errorMessage, parseError } from "./api";

type Step =
  | { kind: "loading" }
  | { kind: "optional" }
  | { kind: "confirm"; plan: Plan }
  | { kind: "offline" };

/** 再生ボタン: 任意 MOD → 確認 → 同期と起動 */
export function LaunchFlow(props: {
  gwKey: string;
  onClose: () => void;
  onStarted: (key: string) => void;
  onFinished: (key: string) => void;
  onError: (message: string) => void;
  /** 同期は済んだが、設定ファイルの差分を選ぶ必要がある */
  onConflicts: (key: string) => void;
}) {
  const { t } = useTranslation("client");
  const [step, setStep] = useState<Step>({ kind: "loading" });
  const { gwKey } = props;
  // 親が描画し直しても取り直さないよう、コールバックは ref で持つ
  const cb = useRef(props);
  cb.current = props;
  const tr = useRef(t);
  tr.current = t;

  const fail = useCallback((e: unknown) => {
    if (parseError(e).kind === "unreachable") {
      setStep({ kind: "offline" });
      return;
    }
    cb.current.onError(errorMessage(tr.current, e));
    cb.current.onClose();
  }, []);

  const prepare = useCallback(() => {
    setStep({ kind: "loading" });
    api
      .prepare(gwKey)
      .then((plan) => setStep({ kind: "confirm", plan }))
      .catch(fail);
  }, [gwKey, fail]);

  useEffect(() => {
    let alive = true;
    api
      .optional(gwKey)
      .then((items) => {
        if (!alive) return;
        if (items.length === 0) prepare();
        else setStep({ kind: "optional" });
      })
      .catch((e) => alive && fail(e));
    return () => {
      alive = false;
    };
  }, [gwKey, prepare, fail]);

  const onClose = () => {
    api.discardPlan(gwKey).catch(() => {});
    props.onClose();
  };

  /** 閉じたあとも結果は App に知らせる（このコンポーネントは先に消える） */
  const start = (sync: boolean) => {
    cb.current.onStarted(gwKey);
    api
      .launch(gwKey, sync)
      .then(() => cb.current.onFinished(gwKey))
      .catch((e) => {
        cb.current.onFinished(gwKey);
        if (parseError(e).kind === "conflicts") cb.current.onConflicts(gwKey);
        else cb.current.onError(errorMessage(tr.current, e));
      });
  };

  if (step.kind === "loading") return null;
  if (step.kind === "optional") {
    return (
      <Modal
        title={t("optional.title")}
        onClose={onClose}
        closeLabel={t("common.close")}
        lead={t("optional.lead")}
        wide
        actions={
          <button type="button" className="primary" onClick={prepare}>
            {t("optional.next")}
          </button>
        }
      >
        <OptionalList gwKey={gwKey} />
      </Modal>
    );
  }
  if (step.kind === "offline") {
    return (
      <Modal
        title={t("confirm.title")}
        onClose={onClose}
        closeLabel={t("common.close")}
        lead={t("errors.unreachable")}
        actions={
          <button type="button" className="primary" onClick={() => start(false)}>
            {t("common.yes")}
          </button>
        }
      >
        {null}
      </Modal>
    );
  }
  const p = step.plan;
  return (
    <Modal
      title={t("confirm.title")}
      onClose={onClose}
      closeLabel={t("common.close")}
      before={
        <IconButton
          icon="back"
          label={t("common.back")}
          onClick={() => setStep({ kind: "optional" })}
        />
      }
      actions={
        <button
          type="button"
          className="primary play"
          title={t("gateways.play")}
          aria-label={t("gateways.play")}
          onClick={() => start(true)}
        >
          <Icon name="play" />
        </button>
      }
    >
      <table className="kv" style={{ marginTop: 20 }}>
        <tbody>
          <tr>
            <td>{t("confirm.download")}</td>
            <td>
              {t("confirm.downloadValue", {
                count: p.download_count,
                size: bytes(p.download_bytes),
              })}
            </td>
          </tr>
          {p.delete_count > 0 && (
            <tr>
              <td>{t("confirm.delete")}</td>
              <td>{t("confirm.deleteValue", { count: p.delete_count })}</td>
            </tr>
          )}
          <tr>
            <td>{t("confirm.space")}</td>
            <td>
              {bytes(p.total_bytes)}{" "}
              {p.free_bytes != null && (
                <span className="s faint">{t("confirm.free", { size: bytes(p.free_bytes) })}</span>
              )}
            </td>
          </tr>
        </tbody>
      </table>
      {p.first_launch && (
        <p className="s muted" style={{ marginTop: 20 }}>
          {t("confirm.first")}
        </p>
      )}
    </Modal>
  );
}
