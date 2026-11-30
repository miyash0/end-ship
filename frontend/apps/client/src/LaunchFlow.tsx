import { useTranslation } from "@end-ship/i18n";
import { Icon, IconButton, Modal } from "@end-ship/ui";
import { useCallback, useEffect, useState } from "react";
import { OptionalList } from "./OptionalModal";
import { type OptionalItem, type Plan, api, bytes, parseError } from "./api";

type Step =
  | { kind: "loading" }
  | { kind: "optional" }
  | { kind: "confirm"; plan: Plan }
  | { kind: "offline" };

/** 再生ボタン: 任意 MOD → 確認 → 同期と起動 */
export function LaunchFlow(props: {
  gwKey: string;
  onClose: () => void;
  onStarted: () => void;
  onFinished: () => void;
  onError: (message: string) => void;
}) {
  const { t } = useTranslation("client");
  const [step, setStep] = useState<Step>({ kind: "loading" });
  const { gwKey, onClose, onError } = props;

  const fail = useCallback(
    (e: unknown) => {
      const { kind, message } = parseError(e);
      if (kind === "unreachable") {
        setStep({ kind: "offline" });
        return;
      }
      const known = ["game_running", "never_synced", "unauthorized", "disabled"];
      onError(
        known.includes(kind) ? t(`errors.${kind}`, { message }) : t("errors.generic", { message }),
      );
      onClose();
    },
    [onClose, onError, t],
  );

  const prepare = useCallback(() => {
    setStep({ kind: "loading" });
    api
      .prepare(gwKey)
      .then((plan) => setStep({ kind: "confirm", plan }))
      .catch(fail);
  }, [gwKey, fail]);

  const onLoaded = useCallback(
    (items: OptionalItem[]) => {
      if (items.length === 0) prepare();
      else setStep((s) => (s.kind === "loading" ? { kind: "optional" } : s));
    },
    [prepare],
  );

  useEffect(() => {
    api.optional(gwKey).then(onLoaded).catch(fail);
  }, [gwKey, onLoaded, fail]);

  const start = () => {
    props.onStarted();
    api
      .launch(gwKey)
      .then(props.onFinished)
      .catch((e) => {
        props.onFinished();
        fail(e);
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
          <button type="button" className="primary" onClick={start}>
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
          onClick={start}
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
