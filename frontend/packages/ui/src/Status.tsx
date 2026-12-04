import { type ReactNode, useEffect, useId, useRef, useState } from "react";
import { Icon, type IconName } from "./Icon";
import { Tooltip } from "./Tooltip";

/** 状態の色。良い・注意・止まっている・進行中や情報・中立 */
export type StatusKind = "ok" | "warn" | "stop" | "info" | "idle";

/**
 * 状態のアイコン。色の面にアイコンを載せて表す。
 * note があるときは `*` の印を付け、ホバーかクリックでポップオーバーに補足を出す
 */
function useNote() {
  const id = useId();
  const [open, setOpen] = useState(false);
  const host = useRef<HTMLSpanElement>(null);
  useEffect(() => {
    if (!open) return;
    const onDown = (e: MouseEvent) => {
      if (!host.current?.contains(e.target as Node)) setOpen(false);
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") setOpen(false);
    };
    document.addEventListener("mousedown", onDown);
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("mousedown", onDown);
      document.removeEventListener("keydown", onKey);
    };
  }, [open]);
  return { id, open, setOpen, host };
}

export function StatusIcon(props: {
  kind: StatusKind;
  /** spinner は確認中などの待ち */
  icon: IconName | "spinner";
  /** 状態の名前。読み上げに出す */
  label: string;
  note?: ReactNode;
}) {
  const { id, open, setOpen, host } = useNote();

  const glyph =
    props.icon === "spinner" ? <span className="spinner" /> : <Icon name={props.icon} />;
  const face = (
    <>
      {glyph}
      {props.note && (
        <span className="mark" aria-hidden="true">
          *
        </span>
      )}
      <span className="sr">{props.label}</span>
    </>
  );
  if (!props.note) {
    return (
      <Tooltip label={props.label}>
        <output className={`status status-${props.kind}`}>{face}</output>
      </Tooltip>
    );
  }
  return (
    <span className="pop-host" ref={host} data-open={open ? "" : undefined}>
      <output>
        <button
          type="button"
          className={`status status-${props.kind} has-note`}
          aria-expanded={open}
          aria-describedby={id}
          onClick={() => setOpen((o) => !o)}
        >
          {face}
        </button>
      </output>
      <div className="popover" id={id} role="note">
        <strong>{props.label}</strong>
        <div>{props.note}</div>
      </div>
    </span>
  );
}

/**
 * カプセル: 短い語を無彩色の面に載せたもの。note があるときは `*` の印を付け、ホバーかクリックでポップオーバーに補足を出す
 */
export function Capsule(props: { label: string; note?: ReactNode }) {
  const { id, open, setOpen, host } = useNote();
  if (!props.note) return <span className="capsule">{props.label}</span>;
  return (
    <span className="pop-host" ref={host} data-open={open ? "" : undefined}>
      <button
        type="button"
        className="capsule has-note"
        aria-expanded={open}
        aria-describedby={id}
        onClick={() => setOpen((o) => !o)}
      >
        {props.label}
        <span aria-hidden="true">*</span>
      </button>
      <div className="popover" id={id} role="note">
        {props.note}
      </div>
    </span>
  );
}

/**
 * 処理の進み具合の 1 行。段階のアイコン、短いバー、割合の数 1 つ。
 * 件数・量・速度は valueText に入れる（ツールチップと読み上げに出る）。value が null なら量が分からない待ち
 */
export function ProgressLine(props: {
  icon: IconName;
  /** 段階の名前 */
  label: string;
  /** 0 から 100 */
  value: number | null;
  /** 件数・量・速度を含む説明 */
  valueText: string;
}) {
  const text = [props.label, props.valueText].filter(Boolean).join(" ");
  const v = props.value === null ? null : Math.min(100, Math.max(0, Math.round(props.value)));
  return (
    <Tooltip label={text}>
      <div
        className="pline"
        role="progressbar"
        tabIndex={0}
        aria-label={props.label}
        aria-valuemin={0}
        aria-valuemax={100}
        aria-valuenow={v ?? undefined}
        aria-valuetext={text}
      >
        <Icon name={props.icon} />
        <span className="pbar" data-indeterminate={v === null ? "" : undefined}>
          <span
            className="pfill"
            style={v === null ? undefined : { transform: `scaleX(${v / 100})` }}
          />
        </span>
        <span className="pnum">{v === null ? "" : `${v}%`}</span>
      </div>
    </Tooltip>
  );
}
