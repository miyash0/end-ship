import { type ReactNode, useEffect, useId, useRef } from "react";
import { Icon, type IconName } from "./Icon";

/** アイコンだけのボタン。title と aria-label を必ず付ける */
export function IconButton(props: {
  icon: IconName;
  label: string;
  onClick?: () => void;
  danger?: boolean;
  disabled?: boolean;
}) {
  return (
    <button
      type="button"
      className={props.danger ? "icon danger" : "icon"}
      title={props.label}
      aria-label={props.label}
      onClick={props.onClick}
      disabled={props.disabled}
    >
      <Icon name={props.icon} />
    </button>
  );
}

/** モーダル。Esc か閉じるボタンで閉じる */
export function Modal(props: {
  title: string;
  onClose: () => void;
  closeLabel: string;
  children: ReactNode;
  lead?: ReactNode;
  actions?: ReactNode;
  wide?: boolean;
  /** 見出しの左に置く操作（戻るなど） */
  before?: ReactNode;
}) {
  const id = useId();
  const ref = useRef<HTMLDialogElement>(null);
  const { onClose } = props;
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
    };
    document.addEventListener("keydown", onKey);
    ref.current?.focus();
    return () => document.removeEventListener("keydown", onKey);
  }, [onClose]);
  return (
    <div className="scrim">
      <dialog
        open
        className={props.wide ? "dialog wide" : "dialog"}
        aria-modal="true"
        aria-labelledby={id}
        tabIndex={-1}
        ref={ref}
      >
        <div className="dhead">
          <span className="dtitle">
            {props.before}
            <h2 id={id}>{props.title}</h2>
          </span>
          <IconButton icon="x" label={props.closeLabel} onClick={props.onClose} />
        </div>
        {props.lead && <p className="lead">{props.lead}</p>}
        {props.children}
        {props.actions && <div className="actions">{props.actions}</div>}
      </dialog>
    </div>
  );
}

/** 2 状態の切り替え */
export function Toggle(props: {
  checked: boolean;
  onChange: (checked: boolean) => void;
  label: string;
  disabled?: boolean;
}) {
  return (
    <input
      type="checkbox"
      role="switch"
      className="toggle"
      aria-label={props.label}
      aria-checked={props.checked}
      checked={props.checked}
      disabled={props.disabled}
      onChange={(e) => props.onChange(e.currentTarget.checked)}
    />
  );
}

/** 2 つの値から選ぶセグメント */
export function Seg<T extends string>(props: {
  name: string;
  value: T;
  options: { value: T; label: string }[];
  onChange: (value: T) => void;
}) {
  return (
    <span className="seg">
      {props.options.map((o) => (
        <label key={o.value}>
          <input
            type="radio"
            name={props.name}
            checked={props.value === o.value}
            onChange={() => props.onChange(o.value)}
          />
          {o.label}
        </label>
      ))}
    </span>
  );
}
