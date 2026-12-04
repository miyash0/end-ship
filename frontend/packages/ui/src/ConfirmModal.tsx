import { type ReactNode, useState } from "react";
import { Button, Modal } from "./controls";

/**
 * 戻せない操作の確認。左に「やめる」、右に危険のボタン。最初のフォーカスは「やめる」。
 * requireText を渡すと、同じ文字を入力したときだけ危険のボタンを押せる（登録の削除は Gateway ID）
 */
export function ConfirmModal(props: {
  title: string;
  body: ReactNode;
  cancelLabel: string;
  confirmLabel: string;
  closeLabel: string;
  onCancel: () => void;
  onConfirm: () => void;
  busy?: boolean;
  requireText?: { label: string; value: string };
}) {
  const [typed, setTyped] = useState("");
  const locked = props.requireText !== undefined && typed !== props.requireText.value;
  return (
    <Modal
      title={props.title}
      onClose={props.onCancel}
      closeLabel={props.closeLabel}
      actions={
        <>
          <Button onClick={props.onCancel} autoFocus={!props.requireText}>
            {props.cancelLabel}
          </Button>
          <Button variant="danger" onClick={props.onConfirm} busy={props.busy} disabled={locked}>
            {props.confirmLabel}
          </Button>
        </>
      }
    >
      <div className="stack">
        {typeof props.body === "string" ? <p>{props.body}</p> : props.body}
        {props.requireText && (
          <label className="field">
            <span className="s muted">{props.requireText.label}</span>
            <input
              type="text"
              value={typed}
              autoComplete="off"
              onChange={(e) => setTyped(e.currentTarget.value)}
            />
          </label>
        )}
      </div>
    </Modal>
  );
}
