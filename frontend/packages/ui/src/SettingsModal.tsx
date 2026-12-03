import { Modal, Seg } from "./controls";
import type { Motion } from "./motion";

type Option<T extends string> = { value: T; label: string };

/** 設定のモーダル。言語と視差効果を減らすを、選ぶとすぐに反映する */
export function SettingsModal<L extends string>(props: {
  title: string;
  closeLabel: string;
  onClose: () => void;
  language: { label: string; value: L; options: Option<L>[]; onChange: (v: L) => void };
  motion: {
    label: string;
    value: Motion;
    options: Option<Motion>[];
    onChange: (v: Motion) => void;
  };
}) {
  return (
    <Modal title={props.title} onClose={props.onClose} closeLabel={props.closeLabel}>
      <div className="stack">
        <div className="field">
          <span className="s muted">{props.language.label}</span>
          <Seg
            name="settings-language"
            label={props.language.label}
            value={props.language.value}
            options={props.language.options}
            onChange={props.language.onChange}
          />
        </div>
        <div className="field">
          <span className="s muted">{props.motion.label}</span>
          <Seg
            name="settings-motion"
            label={props.motion.label}
            value={props.motion.value}
            options={props.motion.options}
            onChange={props.motion.onChange}
          />
        </div>
      </div>
    </Modal>
  );
}
