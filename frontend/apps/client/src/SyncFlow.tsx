import { useTranslation } from "@end-ship/i18n";
import { Button, Capsule, Icon, IconButton, Modal, Step } from "@end-ship/ui";
import { useCallback, useEffect, useRef, useState } from "react";
import {
  type ChangeEntry,
  type OptionalItem,
  type Plan,
  api,
  bytes,
  errorMessage,
  needsConfirmation,
  parseError,
} from "./api";

type Phase =
  | { kind: "loading" }
  | { kind: "optional"; items: OptionalItem[] }
  | { kind: "confirm"; plan: Plan; changes: ChangeEntry[]; viaOptional: boolean }
  | { kind: "offline" };

const changeIcons = { added: "plus", updated: "up", removed: "minus" } as const;

/**
 * 同期と起動の確認。⟳（mode = sync）と、未反映の変更があるときの ▶（mode = launch）から開く。
 * 判断が要るときだけ、任意 MOD の選択と確認を同じモーダルの中で順に出す
 */
export function SyncFlow(props: {
  gwKey: string;
  mode: "sync" | "launch";
  onClose: () => void;
  onPreparing: (on: boolean) => void;
  onSync: (thenLaunch: boolean) => void;
  onLaunch: () => void;
  onError: (error: unknown) => void;
}) {
  const { t } = useTranslation("client");
  const { gwKey, mode } = props;
  const [phase, setPhase] = useState<Phase>({ kind: "loading" });
  const [back, setBack] = useState(false);
  // 親が描画し直しても取り直さないよう、コールバックは ref で持つ
  const cb = useRef(props);
  cb.current = props;

  const fail = useCallback(
    (e: unknown) => {
      if (mode === "launch" && parseError(e).kind === "unreachable") {
        setPhase({ kind: "offline" });
        return;
      }
      cb.current.onError(e);
      cb.current.onClose();
    },
    [mode],
  );

  const confirm = useCallback(
    async (viaOptional: boolean) => {
      const plan = await api.prepare(gwKey);
      if (mode === "sync" && !viaOptional && !needsConfirmation(plan)) {
        cb.current.onSync(false);
        return;
      }
      const changes = await api.changes(gwKey).catch(() => [] as ChangeEntry[]);
      setBack(false);
      setPhase({ kind: "confirm", plan, changes, viaOptional });
    },
    [gwKey, mode],
  );

  useEffect(() => {
    let alive = true;
    cb.current.onPreparing(true);
    (async () => {
      try {
        const plan = await api.prepare(gwKey);
        if (!alive) return;
        const wantsOptional = plan.first_launch || plan.new_optional > 0;
        const items = wantsOptional ? await api.optional(gwKey) : [];
        if (!alive) return;
        if (items.length > 0) {
          setPhase({ kind: "optional", items });
          return;
        }
        if (mode === "sync" && !needsConfirmation(plan)) {
          cb.current.onSync(false);
          return;
        }
        const changes = await api.changes(gwKey).catch(() => [] as ChangeEntry[]);
        if (alive) setPhase({ kind: "confirm", plan, changes, viaOptional: false });
      } catch (e) {
        if (alive) fail(e);
      } finally {
        cb.current.onPreparing(false);
      }
    })();
    return () => {
      alive = false;
      cb.current.onPreparing(false);
    };
  }, [gwKey, mode, fail]);

  const close = () => {
    api.discardPlan(gwKey).catch(() => {});
    props.onClose();
  };

  const title = mode === "sync" ? t("sync.titleSync") : t("sync.titleLaunch");

  if (phase.kind === "loading") return null;

  if (phase.kind === "offline") {
    return (
      <Modal
        title={title}
        onClose={close}
        closeLabel={t("common.close")}
        actions={
          <Button variant="primary" autoFocus onClick={props.onLaunch}>
            {t("sync.launchAsIs")}
          </Button>
        }
      >
        <p>{t("sync.unreachable")}</p>
      </Modal>
    );
  }

  if (phase.kind === "optional") {
    return (
      <Modal
        title={t("sync.optionalTitle")}
        onClose={close}
        closeLabel={t("common.close")}
        lead={t("sync.optionalLead")}
        wide
        actions={
          <Button
            variant="primary"
            onClick={() =>
              confirm(true).catch((e) => {
                fail(e);
              })
            }
          >
            {t("sync.next")}
          </Button>
        }
      >
        <Step id="optional" back={back}>
          <OptionalList gwKey={gwKey} initial={phase.items} />
        </Step>
      </Modal>
    );
  }

  const { plan, changes } = phase;
  const notEnough = plan.free_bytes !== null && plan.free_bytes < plan.download_bytes;
  return (
    <Modal
      title={title}
      onClose={close}
      closeLabel={t("common.close")}
      before={
        phase.viaOptional || plan.first_launch || plan.new_optional > 0 ? (
          <IconButton
            icon="back"
            label={t("common.back")}
            onClick={() =>
              api
                .optional(gwKey)
                .then((items) => {
                  setBack(true);
                  setPhase({ kind: "optional", items });
                })
                .catch(fail)
            }
          />
        ) : undefined
      }
      actions={
        mode === "sync" ? (
          <Button variant="primary" autoFocus onClick={() => props.onSync(false)}>
            {t("sync.run")}
          </Button>
        ) : (
          <>
            <Button onClick={props.onLaunch}>{t("sync.launchAsIs")}</Button>
            <Button variant="primary" autoFocus onClick={() => props.onSync(true)}>
              {t("sync.runLaunch")}
            </Button>
          </>
        )
      }
    >
      <Step id="confirm" back={back}>
        <div className="stack">
          <h3 className="s muted">{t("sync.changes")}</h3>
          {changes.length === 0 ? (
            <p className="muted">{t("sync.noChanges")}</p>
          ) : (
            <ul className="list changes">
              {changes.map((c) => (
                <li key={`${c.kind}-${c.title}`}>
                  <Icon name={changeIcons[c.kind]} />
                  <span>
                    {c.title}{" "}
                    <span className="s muted">
                      {c.kind === "updated" && c.from ? `${c.from} → ${c.to ?? ""}` : (c.to ?? "")}
                    </span>
                  </span>
                </li>
              ))}
            </ul>
          )}
          <table className="kv">
            <tbody>
              <tr>
                <td>{t("sync.download")}</td>
                <td>
                  {t("sync.downloadValue", {
                    count: plan.download_count,
                    size: bytes(plan.download_bytes),
                  })}
                </td>
              </tr>
              {plan.delete_count > 0 && (
                <tr>
                  <td>{t("sync.delete")}</td>
                  <td>{t("sync.deleteValue", { count: plan.delete_count })}</td>
                </tr>
              )}
              <tr>
                <td>{t("sync.total")}</td>
                <td>
                  {bytes(plan.total_bytes)}{" "}
                  {plan.free_bytes !== null && (
                    <span className="s muted">
                      {t("sync.free", { size: bytes(plan.free_bytes) })}
                    </span>
                  )}
                </td>
              </tr>
            </tbody>
          </table>
          {notEnough && (
            <p className="warn s" role="alert">
              {t("sync.notEnoughSpace")}
            </p>
          )}
          {plan.first_launch && <p className="s muted">{t("sync.first")}</p>}
        </div>
      </Step>
    </Modal>
  );
}

/** 任意 MOD の選択。チェックするとすぐに保存する。新しく加わったものを上に置く */
function OptionalList({ gwKey, initial }: { gwKey: string; initial: OptionalItem[] }) {
  const { t } = useTranslation("client");
  const [items, setItems] = useState(initial);
  const [error, setError] = useState<string | null>(null);
  const toggle = async (i: OptionalItem, on: boolean) => {
    try {
      await api.setOptional(gwKey, i.item_id, on);
      setItems(await api.optional(gwKey));
    } catch (e) {
      setError(errorMessage(t, e));
    }
  };
  const sorted = [...items].sort((a, b) => Number(b.new) - Number(a.new));
  return (
    <>
      {error && (
        <p className="error" role="alert">
          {error}
        </p>
      )}
      <table className="rows">
        <thead>
          <tr>
            <th />
            <th>{t("optional.mod")}</th>
            <th>{t("optional.tag")}</th>
            <th>{t("optional.description")}</th>
          </tr>
        </thead>
        <tbody>
          {sorted.map((i) => (
            <tr key={i.item_id}>
              <td>
                <input
                  type="checkbox"
                  aria-label={`${t("optional.use")}: ${i.title}`}
                  checked={i.enabled}
                  onChange={(e) => toggle(i, e.currentTarget.checked)}
                />
              </td>
              <td>
                {i.title} {i.new && <Capsule label={t("optional.new")} />}
              </td>
              <td className="muted">{i.tags.join(", ")}</td>
              <td className="muted">
                {[i.comment, i.extra > 0 ? t("optional.extra", { count: i.extra }) : null]
                  .filter(Boolean)
                  .join(" · ")}
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </>
  );
}
