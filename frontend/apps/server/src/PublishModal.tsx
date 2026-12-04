import type { GatewaySummary, Preview } from "@end-ship/api-types";
import { useTranslation } from "@end-ship/i18n";
import { Button, ConfirmModal, Modal } from "@end-ship/ui";
import { useEffect, useState } from "react";
import { ChangeList } from "./Shared";
import { api } from "./api";
import { errorText } from "./util";

/** 書き込み済みのリビジョンを確かめ、公開するか破棄する */
export function PublishModal(props: {
  summary: GatewaySummary;
  onClose: () => void;
  onDone: () => void;
}) {
  const { t } = useTranslation("server");
  const s = props.summary;
  const [p, setP] = useState<Preview | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState<"publish" | "discard" | null>(null);
  const [discarding, setDiscarding] = useState(false);

  useEffect(() => {
    api
      .pending(s.gateway_id)
      .then(setP)
      .catch((e) => setError(errorText(t, e)));
  }, [s.gateway_id, t]);

  const run = async (kind: "publish" | "discard") => {
    setBusy(kind);
    setError(null);
    try {
      await (kind === "publish" ? api.publish(s.gateway_id) : api.discard(s.gateway_id));
      props.onDone();
    } catch (e) {
      setDiscarding(false);
      setError(errorText(t, e));
      setBusy(null);
    }
  };

  const name = s.display_name;
  const written = s.written_revision;
  if (discarding)
    return (
      <ConfirmModal
        title={t("publish.discardTitle", { name })}
        body={t("publish.discardBody", { written, published: s.published_revision ?? "—" })}
        cancelLabel={t("common:cancel")}
        confirmLabel={t("publish.discardYes")}
        closeLabel={t("common.close")}
        busy={busy === "discard"}
        onCancel={() => setDiscarding(false)}
        onConfirm={() => run("discard")}
      />
    );
  return (
    <Modal
      title={t("publish.title", { name })}
      onClose={props.onClose}
      closeLabel={t("common.close")}
      lead={written === null ? t("publish.noPending") : t("publish.lead", { written })}
      actions={
        <>
          <Button disabled={written === null || busy !== null} onClick={() => setDiscarding(true)}>
            {t("publish.discard")}
          </Button>
          <Button
            variant="primary"
            busy={busy === "publish"}
            disabled={written === null}
            onClick={() => run("publish")}
          >
            {t("publish.publish")}
          </Button>
        </>
      }
    >
      <div className="stack">
        {!p && !error && <p className="muted">{t("common.loading")}</p>}
        {p && <ChangeList p={p} />}
        {error && (
          <p className="error s" role="alert">
            {error}
          </p>
        )}
      </div>
    </Modal>
  );
}
