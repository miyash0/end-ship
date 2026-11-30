import { useTranslation } from "@end-ship/i18n";
import { IconButton, Modal } from "@end-ship/ui";

/** 接続コードは 1 度しか表示できない */
export function CodeModal({ code, onClose }: { code: string; onClose: () => void }) {
  const { t } = useTranslation("server");
  return (
    <Modal
      title={t("code.title")}
      onClose={onClose}
      closeLabel={t("common.close")}
      lead={
        <>
          {t("code.lead")}
          <span className="warn">{t("code.once")}</span>
        </>
      }
    >
      <div style={{ display: "flex", gap: 8, alignItems: "flex-start" }}>
        <textarea
          readOnly
          rows={3}
          className="mono s"
          style={{ width: "100%" }}
          value={code}
          aria-label={t("code.title")}
        />
        <IconButton
          icon="copy"
          label={t("code.copy")}
          onClick={() => void navigator.clipboard?.writeText(code)}
        />
      </div>
    </Modal>
  );
}
