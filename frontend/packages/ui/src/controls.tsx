import {
  type ChangeEvent,
  type ReactNode,
  useCallback,
  useEffect,
  useId,
  useRef,
  useState,
} from "react";
import { Icon, type IconName } from "./Icon";
import { Tooltip } from "./Tooltip";
import { useDelayedFlag } from "./motion";

/** アイコンだけのボタン。独自のツールチップと aria-label を必ず付ける */
export function IconButton(props: {
  icon: IconName;
  label: string;
  onClick?: () => void;
  danger?: boolean;
  /** 次の 1 手（塗りにする） */
  primary?: boolean;
  disabled?: boolean;
  /** 押せない理由。ツールチップに出す */
  reason?: string;
  align?: "center" | "end";
  busy?: boolean;
}) {
  const showSpinner = useDelayedFlag(props.busy === true);
  const button = (
    <button
      type="button"
      className={props.primary ? "icon primary" : props.danger ? "icon danger" : "icon"}
      aria-label={props.label}
      aria-busy={props.busy || undefined}
      aria-disabled={props.busy || undefined}
      onClick={props.busy ? undefined : props.onClick}
      disabled={props.disabled}
    >
      <span className="swap" data-on={showSpinner ? "b" : "a"}>
        <span className="swap-a">
          <Icon name={props.icon} />
        </span>
        <span className="swap-b">
          <span className="spinner" />
        </span>
      </span>
    </button>
  );
  return (
    <Tooltip
      label={props.disabled && props.reason ? props.reason : props.label}
      align={props.align}
    >
      {button}
    </Tooltip>
  );
}

/**
 * ボタン。primary は次の 1 手（塗り）、danger は確認のモーダルの戻せない操作。
 * busy の間は押せなくし、400ms を過ぎたらスピナーに替える（幅は変えない）
 */
export function Button(props: {
  children: ReactNode;
  onClick?: () => void;
  variant?: "default" | "primary" | "danger";
  busy?: boolean;
  disabled?: boolean;
  /** 押せない理由。ツールチップに出す */
  reason?: string;
  type?: "button" | "submit";
  autoFocus?: boolean;
}) {
  const showSpinner = useDelayedFlag(props.busy === true);
  const cls =
    props.variant === "primary" ? "primary" : props.variant === "danger" ? "btn-danger" : undefined;
  const button = (
    <button
      type={props.type ?? "button"}
      className={cls}
      aria-busy={props.busy || undefined}
      aria-disabled={props.busy || undefined}
      disabled={props.disabled}
      onClick={props.busy ? undefined : props.onClick}
      data-autofocus={props.autoFocus ? "" : undefined}
    >
      <span className="swap" data-on={showSpinner ? "b" : "a"}>
        <span className="swap-a">{props.children}</span>
        <span className="swap-b">
          <span className="spinner" />
        </span>
      </span>
    </button>
  );
  return props.reason ? (
    <Tooltip label={props.reason} describe active={props.disabled}>
      {button}
    </Tooltip>
  ) : (
    button
  );
}

const FOCUSABLE =
  'a[href], button:not([disabled]), input:not([disabled]):not([type="hidden"]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])';

/** 開いているモーダルの重なり。Esc は一番上だけが受ける */
const stack: symbol[] = [];

const LEAVE_MS = 100;

/**
 * モーダル。画面の上寄りに置き、見出しの位置を動かさない。
 * 開くと最初の入力欄（なければ最初の操作）にフォーカスを置き、中に閉じ込める。
 * Esc と閉じるボタンで閉じ（出の動き 100ms のあとに onClose を呼ぶ）、閉じたら開いたボタンにフォーカスを戻す
 */
export function Modal(props: {
  title: string;
  onClose: () => void;
  closeLabel: string;
  children: ReactNode;
  lead?: ReactNode;
  actions?: ReactNode;
  wide?: boolean;
  /** 表を載せるときの広い幅 */
  xl?: boolean;
  /** 見出しの左に置く操作（戻るなど） */
  before?: ReactNode;
}) {
  const id = useId();
  const ref = useRef<HTMLDialogElement>(null);
  const { onClose } = props;
  const closeRef = useRef(onClose);
  closeRef.current = onClose;
  const [leaving, setLeaving] = useState(false);
  const leaveTimer = useRef<ReturnType<typeof setTimeout>>(undefined);
  const requestClose = useCallback(() => {
    if (leaveTimer.current !== undefined) return;
    setLeaving(true);
    leaveTimer.current = setTimeout(() => closeRef.current(), LEAVE_MS);
  }, []);
  const requestCloseRef = useRef(requestClose);
  requestCloseRef.current = requestClose;
  useEffect(() => () => clearTimeout(leaveTimer.current), []);

  useEffect(() => {
    const dialog = ref.current;
    const opener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    const me = Symbol("modal");
    stack.push(me);
    const first =
      dialog?.querySelector<HTMLElement>(
        '[data-autofocus], .dbody input:not([type="hidden"]):not([disabled]), .dbody select, .dbody textarea',
      ) ??
      dialog?.querySelector<HTMLElement>(
        ".actions button:not([disabled]), .dbody button:not([disabled])",
      ) ??
      dialog;
    first?.focus();

    const onKey = (e: KeyboardEvent) => {
      if (stack[stack.length - 1] !== me) return;
      if (e.key === "Escape") {
        requestCloseRef.current();
        return;
      }
      if (e.key !== "Tab" || !dialog) return;
      const items = [...dialog.querySelectorAll<HTMLElement>(FOCUSABLE)].filter(
        (el) => !el.closest("[hidden]"),
      );
      if (items.length === 0) {
        e.preventDefault();
        dialog.focus();
        return;
      }
      const head = items[0];
      const tail = items[items.length - 1];
      const active = document.activeElement;
      if (e.shiftKey && (active === head || active === dialog)) {
        e.preventDefault();
        tail?.focus();
      } else if (!e.shiftKey && active === tail) {
        e.preventDefault();
        head?.focus();
      } else if (!dialog.contains(active)) {
        e.preventDefault();
        head?.focus();
      }
    };
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("keydown", onKey);
      const at = stack.indexOf(me);
      if (at >= 0) stack.splice(at, 1);
      if (opener?.isConnected) opener.focus();
    };
  }, []);

  return (
    <div className="scrim" data-leaving={leaving ? "" : undefined}>
      <dialog
        open
        className={props.xl ? "dialog xl" : props.wide ? "dialog wide" : "dialog"}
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
          <IconButton icon="x" label={props.closeLabel} onClick={requestClose} align="end" />
        </div>
        <div className="dbody">
          {props.lead && <p className="lead">{props.lead}</p>}
          {props.children}
          {props.actions && <div className="actions">{props.actions}</div>}
        </div>
      </dialog>
    </div>
  );
}

/** モーダルの中の段階。進むときは右から、戻るときは左から入る */
export function Step(props: { id: string; back?: boolean; children: ReactNode }) {
  return (
    <StepBody key={props.id} back={props.back}>
      {props.children}
    </StepBody>
  );
}

/** 段階が替わって押したものが消えたら、新しい段階の最初の操作にフォーカスを移す */
function StepBody(props: { back?: boolean; children: ReactNode }) {
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const el = ref.current;
    const dialog = el?.closest("dialog");
    if (!el || !dialog || dialog.contains(document.activeElement)) return;
    el.querySelector<HTMLElement>(
      '[data-autofocus], input:not([type="hidden"]):not([disabled]), select, textarea, button:not([disabled])',
    )?.focus();
  }, []);
  return (
    <div ref={ref} className={props.back ? "step back" : "step"}>
      {props.children}
    </div>
  );
}

export function Toggle(props: {
  checked: boolean;
  onChange: (checked: boolean) => void;
  label: string;
  disabled?: boolean;
  /** 横に出す文。押すと切り替わる */
  text?: string;
}) {
  const attrs = {
    type: "checkbox",
    role: "switch",
    className: "toggle",
    "aria-label": props.label,
    "aria-checked": props.checked,
    checked: props.checked,
    disabled: props.disabled,
    onChange: (e: ChangeEvent<HTMLInputElement>) => props.onChange(e.currentTarget.checked),
  } as const;
  return props.text ? (
    <label className="toggle-row">
      <input {...attrs} />
      {props.text}
    </label>
  ) : (
    <input {...attrs} />
  );
}

/** 2〜3 個の値から 1 つを選ぶ、つながったボタン */
export function Seg<T extends string>(props: {
  name: string;
  value: T;
  options: { value: T; label: string }[];
  onChange: (value: T) => void;
  label?: string;
}) {
  return (
    <fieldset className="seg" aria-label={props.label}>
      {props.options.map((o) => (
        <label key={o.value}>
          <input
            type="radio"
            name={props.name}
            checked={props.value === o.value}
            onChange={() => props.onChange(o.value)}
          />
          <span>{o.label}</span>
        </label>
      ))}
    </fieldset>
  );
}
