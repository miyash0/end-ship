import { useTranslation } from "@end-ship/i18n";
import { Modal, Seg } from "@end-ship/ui";
import { useEffect, useState } from "react";
import { type Conflict, type Side, api, bytes, errorMessage } from "./api";

/** 設定ファイルの差分（file-sync 4.4）。変更箇所ごとに自分 / Gateway を選ぶ */
export function DiffModal(props: { gwKey: string; onLater: () => void; onDone: () => void }) {
  const { t } = useTranslation("client");
  const [list, setList] = useState<Conflict[] | null>(null);
  const [index, setIndex] = useState(0);
  // ファイル（item_id）ごとに、利用者が選び直した結果だけを持つ
  const [picked, setPicked] = useState<Record<string, Side[]>>({});
  const [error, setError] = useState<string | null>(null);
  const { gwKey } = props;
  useEffect(() => {
    api
      .conflicts(gwKey)
      .then(setList)
      .catch((e) => setError(errorMessage(t, e)));
  }, [gwKey, t]);
  const c = list?.[index];
  // 既定は描画の時点で決める（後から入れると、最初の描画で全部 Gateway の方が表示され、
  // その間に選んだものも失われる）。
  // Gateway だけが変えた箇所は Gateway の方、それ以外（自分・両方・バイナリ）は自分の方
  const choices: Side[] = c
    ? (picked[c.item_id] ??
      (c.binary ? ["mine"] : c.hunks.map((h) => (h.by === "gateway" ? "theirs" : "mine"))))
    : [];
  const setChoices = (v: Side[]) => {
    if (c) setPicked((m) => ({ ...m, [c.item_id]: v }));
  };
  if (!list && !error) return null;
  const next = async () => {
    if (!c) return;
    setError(null);
    try {
      await api.resolve(
        gwKey,
        c.item_id,
        c.binary ? { kind: "all", choices: choices[0] ?? "mine" } : { kind: "hunks", choices },
      );
      if (list && index + 1 < list.length) setIndex(index + 1);
      else props.onDone();
    } catch (e) {
      setError(errorMessage(t, e));
    }
  };
  const all = (side: Side) => setChoices(choices.map(() => side));
  return (
    <Modal
      title={t("diff.title")}
      onClose={props.onLater}
      closeLabel={t("diff.later")}
      wide
      lead={c ? t("diff.lead", { path: c.path }) : undefined}
      actions={
        <button type="button" className="primary" disabled={!c} onClick={next}>
          {t("diff.continue")}
        </button>
      }
    >
      {error && <p className="error">{error}</p>}
      {c && !c.binary && (
        <p className="s" style={{ display: "flex", gap: 20, marginBottom: 20 }}>
          <button type="button" className="link" onClick={() => all("mine")}>
            {t("diff.allMine")}
          </button>
          <button type="button" className="link" onClick={() => all("theirs")}>
            {t("diff.allTheirs")}
          </button>
        </p>
      )}
      {c?.binary && (
        <div className="hunk">
          <div className="head">
            <span>
              {t("diff.binary", { mine: bytes(c.mine_size), theirs: bytes(c.theirs_size) })}
            </span>
            <Seg
              name="whole"
              value={choices[0] ?? "mine"}
              onChange={(v) => setChoices([v])}
              options={[
                { value: "mine", label: t("diff.mine") },
                { value: "theirs", label: t("diff.theirs") },
              ]}
            />
          </div>
        </div>
      )}
      {c && !c.binary && (
        <div className="diff">
          {c.hunks.map((h, k) => (
            <div className="hunk" key={`${h.line}-${k}`}>
              <div className="head">
                <span>
                  {t("diff.line", { line: h.line })}{" "}
                  <span className={h.by === "me" ? "muted" : "accent"}>{t(`diff.by.${h.by}`)}</span>
                </span>
                <Seg
                  name={`h${k}`}
                  value={choices[k] ?? "theirs"}
                  onChange={(v) => setChoices(choices.map((x, i) => (i === k ? v : x)))}
                  options={[
                    { value: "mine", label: t("diff.mine") },
                    { value: "theirs", label: t("diff.theirs") },
                  ]}
                />
              </div>
              {h.mine.map((l, i) => (
                <span className="ln del" key={`m${i}-${l}`}>
                  - {l}
                </span>
              ))}
              {h.theirs.map((l, i) => (
                <span className="ln add" key={`t${i}-${l}`}>
                  + {l}
                </span>
              ))}
            </div>
          ))}
        </div>
      )}
    </Modal>
  );
}
