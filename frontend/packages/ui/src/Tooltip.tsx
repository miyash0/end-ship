import { type ReactElement, type ReactNode, cloneElement, isValidElement, useId } from "react";

/**
 * ホバーとキーボードのフォーカスで出る説明。押せない理由や、アイコンだけのボタンの名前に使う。
 * describe を指定すると、子に aria-describedby を付けて読み上げにも出す（アイコンだけのボタンは aria-label があるので不要）
 */
export function Tooltip(props: {
  label: ReactNode;
  children: ReactNode;
  /** 子を含む行の右端に置くときは end（はみ出しを防ぐ） */
  align?: "center" | "end";
  describe?: boolean;
}) {
  const id = useId();
  const child =
    props.describe && isValidElement(props.children)
      ? cloneElement(props.children as ReactElement<{ "aria-describedby"?: string }>, {
          "aria-describedby": id,
        })
      : props.children;
  return (
    <span className="tip-host" data-align={props.align ?? "center"}>
      {child}
      <span
        className="tip"
        id={id}
        role={props.describe ? "tooltip" : undefined}
        aria-hidden={props.describe ? undefined : true}
      >
        {props.label}
      </span>
    </span>
  );
}
