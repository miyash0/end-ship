import { useTranslation } from "@end-ship/i18n";
import { ConfirmModal, IconButton, Modal } from "@end-ship/ui";
import { useRef, useState } from "react";

/**
 * 接続コードは 1 度しか表示できない。コピーしないまま閉じようとすると、確認に切り替える
 */
export function CodeModal({ code, onClose }: { code: string; onClose: () => void }) {
  const { t } = useTranslation("server");
  const [copied, setCopied] = useState(false);
  const [everCopied, setEverCopied] = useState(false);
  const [copyError, setCopyError] = useState(false);
  const [leaving, setLeaving] = useState(false);
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);

  const copy = async () => {
    try {
      await navigator.clipboard.writeText(code);
      setCopyError(false);
      setCopied(true);
      setEverCopied(true);
      clearTimeout(timer.current);
      timer.current = setTimeout(() => setCopied(false), 2000);
    } catch {
      setCopyError(true);
    }
  };
  const tryClose = () => (everCopied ? onClose() : setLeaving(true));

  if (leaving)
    return (
      <ConfirmModal
        title={t("code.leaveTitle")}
        body={t("code.leaveBody")}
        cancelLabel={t("code.leaveBack")}
        confirmLabel={t("code.leaveClose")}
        closeLabel={t("common.close")}
        onCancel={() => setLeaving(false)}
        onConfirm={onClose}
      />
    );
  return (
    <Modal
      title={t("code.title")}
      onClose={tryClose}
      closeLabel={t("common.close")}
      lead={
        <>
          {t("code.lead")} <strong>{t("code.once")}</strong>
        </>
      }
    >
      <div className="code-row">
        <textarea
          readOnly
          rows={3}
          className="mono s"
          value={code}
          aria-label={t("code.title")}
          onFocus={(e) => e.currentTarget.select()}
        />
        <IconButton
          icon={copied ? "check" : "copy"}
          label={copied ? t("code.copied") : t("code.copy")}
          align="end"
          onClick={copy}
        />
      </div>
      {copyError && (
        <p className="error s" role="alert">
          {t("code.copyFailed")}
        </p>
      )}
      {copied && <output className="sr">{t("code.copied")}</output>}
    </Modal>
  );
}
