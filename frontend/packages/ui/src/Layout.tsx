import type { ReactNode } from "react";
import { Icon } from "./Icon";

/** 上の帯。左にロゴと製品名、右にテーマの切り替えと設定のボタンだけを置く */
export function TopBar(props: { logo?: ReactNode; title: string; children?: ReactNode }) {
  return (
    <header className="topbar">
      <span className="brand">
        {props.logo}
        <span className="brand-name">{props.title}</span>
      </span>
      <div className="topbar-end">{props.children}</div>
    </header>
  );
}

/** 一覧の見出しの行。右端に追加のボタン（＋）を置く */
export function ListHead(props: { title: string; children?: ReactNode }) {
  return (
    <div className="list-head">
      <h1>{props.title}</h1>
      <div className="list-head-end">{props.children}</div>
    </div>
  );
}

/** 一覧が空のとき、中央に大きな ＋ と何を追加するかの短い説明を出す */
export function EmptyState(props: { text: string; addLabel: string; onAdd: () => void }) {
  return (
    <div className="empty">
      <button type="button" className="empty-add" aria-label={props.addLabel} onClick={props.onAdd}>
        <Icon name="plus" />
      </button>
      <p className="muted">{props.text}</p>
    </div>
  );
}
