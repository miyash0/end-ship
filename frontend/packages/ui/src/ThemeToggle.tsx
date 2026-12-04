import { Icon } from "./Icon";
import { Tooltip } from "./Tooltip";
import type { Theme } from "./theme";

/**
 * カラーテーマのボタン。押すたびに 自動 → ライト → ダーク と切り替える。
 * 自動は OS の設定に合わせて太陽か月を出し、右下に「A」を重ねる
 */
export function ThemeToggle(props: {
  theme: Theme;
  /** OS の設定がダークか（自動のときのアイコンに使う） */
  systemDark: boolean;
  /** 今のテーマを含む説明（ツールチップと aria-label） */
  label: string;
  onClick: () => void;
}) {
  const dark = props.theme === "dark" || (props.theme === "auto" && props.systemDark);
  return (
    <Tooltip label={props.label} align="end">
      <button
        type="button"
        className="icon theme-toggle"
        aria-label={props.label}
        data-icon={dark ? "moon" : "sun"}
        data-auto={props.theme === "auto" ? "" : undefined}
        onClick={props.onClick}
      >
        <span className="theme-sun">
          <Icon name="sun" />
        </span>
        <span className="theme-moon">
          <Icon name="moon" />
        </span>
        <span className="theme-auto" aria-hidden="true">
          A
        </span>
      </button>
    </Tooltip>
  );
}
