import { useTranslation } from "@end-ship/i18n";
import { Capsule, ConfirmModal, IconButton, Modal, useToast } from "@end-ship/ui";
import { open } from "@tauri-apps/plugin-dialog";
import { Fragment, useCallback, useEffect, useState } from "react";
import {
  type Inspector,
  type ModState,
  type ModView,
  type OptionalState,
  api,
  bytes,
  countText,
  errorMessage,
} from "./api";

type Section = "optional" | "user" | "required";
const sections: Section[] = ["optional", "user", "required"];

/** MOD のモーダル。バージョン・依存関係・状態を確かめ、任意 MOD とユーザ MOD を操作する */
export function ModsModal(props: { gwKey: string; name: string; onClose: () => void }) {
  const { t } = useTranslation("client");
  const toast = useToast();
  const { gwKey } = props;
  const [v, setV] = useState<Inspector | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [opened, setOpened] = useState<string | null>(null);
  const [removing, setRemoving] = useState<ModView | null>(null);
  const [busy, setBusy] = useState(false);
  const [showDeps, setShowDeps] = useState<Record<string, boolean>>({});

  const load = useCallback(() => {
    api
      .inspector(gwKey)
      .then(setV)
      .catch((e) => setError(errorMessage(t, e)));
  }, [gwKey, t]);
  useEffect(() => {
    load();
  }, [load]);

  const run = (f: () => Promise<unknown>) => {
    setError(null);
    setBusy(true);
    return f()
      .then(load)
      .catch((e) => setError(errorMessage(t, e)))
      .finally(() => setBusy(false));
  };

  /** 任意 MOD の状態を変える。戻せる操作は、トーストで元に戻せる */
  const setOptional = (m: ModView, state: OptionalState, message?: string) => {
    const before: OptionalState = m.state.state === "kept" ? "kept" : "on";
    run(async () => {
      await api.setOptionalState(gwKey, m.id, state);
      if (message)
        toast.success(message, {
          label: t("mods.toast.undo"),
          onClick: () => {
            run(() => api.setOptionalState(gwKey, m.id, before));
          },
        });
    });
  };
  const disableUser = (m: ModView) =>
    run(async () => {
      await api.setUserModDisabled(gwKey, m.id, true);
      toast.success(t("mods.toast.userDisabled", { title: m.title }), {
        label: t("mods.toast.undo"),
        onClick: () => {
          run(() => api.setUserModDisabled(gwKey, m.id, false));
        },
      });
    });
  const addUser = () =>
    run(async () => {
      const picked = await open({
        multiple: true,
        filters: [{ name: "jar", extensions: ["jar"] }],
      });
      const paths = picked === null ? [] : Array.isArray(picked) ? picked : [picked];
      for (const p of paths) await api.addUserMod(gwKey, p);
    });

  const stateLabel = (s: ModState): string => t(`mods.states.${s.state}`);
  const stateNote = (s: ModState): string | undefined => {
    if (s.state === "kept_because_used") return t("mods.usedByNote", { by: s.detail.join(", ") });
    if (s.state === "auto_disabled") return t(`mods.reason.${s.detail}`);
    if (s.state === "forced") return t(`mods.reason.${s.detail}`);
    return undefined;
  };

  const word = (label: string, f: () => void) => (
    <button key={label} type="button" disabled={busy} onClick={f}>
      {label}
    </button>
  );
  const trash = (label: string, f: () => void) => (
    <IconButton key="trash" icon="trash" label={label} disabled={busy} onClick={f} />
  );

  const actions = (sec: Section, m: ModView) => {
    // 依存として入った MOD の状態は、使う側の MOD に従う
    if (m.dependency || sec === "required") return [];
    if (sec === "optional") {
      const del = trash(t("mods.remove"), () =>
        setOptional(m, "off", t("mods.toast.removed", { title: m.title })),
      );
      switch (m.state.state) {
        case "on":
        case "pending":
          return [
            word(t("mods.disable"), () =>
              setOptional(m, "kept", t("mods.toast.disabled", { title: m.title })),
            ),
            del,
          ];
        case "kept":
          return [word(t("mods.enable"), () => setOptional(m, "on")), del];
        case "off":
          return [word(t("mods.install"), () => setOptional(m, "on"))];
        case "kept_because_used":
          return [word(t("mods.enable"), () => setOptional(m, "on"))];
        default:
          return [];
      }
    }
    const s = m.state.state;
    const toggle =
      s === "user_disabled"
        ? word(t("mods.enable"), () => run(() => api.setUserModDisabled(gwKey, m.id, false)))
        : word(t("mods.disable"), () => disableUser(m));
    const force =
      s === "auto_disabled"
        ? [word(t("mods.force"), () => run(() => api.forceUserMod(gwKey, m.id, true)))]
        : s === "forced"
          ? [word(t("mods.unforce"), () => run(() => api.forceUserMod(gwKey, m.id, false)))]
          : [];
    return [toggle, ...force, trash(t("mods.remove"), () => setRemoving(m))];
  };

  const row = (sec: Section, m: ModView) => (
    <Fragment key={m.id}>
      <tr>
        <td className="chev">
          <IconButton
            icon={opened === m.id ? "chevron-down" : "chevron-right"}
            label={t("mods.details", { title: m.title })}
            onClick={() => setOpened(opened === m.id ? null : m.id)}
          />
        </td>
        <td>
          {m.title} {m.new && <Capsule label={t("mods.new")} />}
        </td>
        <td className="muted">{m.version ?? "—"}</td>
        <td>
          <Capsule label={stateLabel(m.state)} note={stateNote(m.state)} />
        </td>
        <td className="num">
          <span className="row-actions">{actions(sec, m)}</span>
        </td>
      </tr>
      {opened === m.id && (
        <tr className="reveal">
          <td />
          <td colSpan={4} className="s muted">
            <div>
              {t("mods.dependsOn", {
                list: m.depends_on.length ? m.depends_on.join(", ") : t("mods.none"),
              })}
            </div>
            <div>
              {t("mods.usedBy", {
                list: m.used_by.length ? m.used_by.join(", ") : t("mods.none"),
              })}
            </div>
            {m.extra > 0 && <div>{t("mods.extra", { count: m.extra })}</div>}
            {(m.tags.length > 0 || m.comment) && (
              <div>{[m.tags.join(", "), m.comment].filter(Boolean).join(" · ")}</div>
            )}
          </td>
        </tr>
      )}
    </Fragment>
  );

  const count = (sec: Section): string =>
    !v
      ? ""
      : sec === "user"
        ? `${v.counts.user_enabled} / ${v.counts.user_total}`
        : countText(v.counts[sec]);

  return (
    <>
      <Modal
        title={t("mods.title", { name: props.name })}
        onClose={props.onClose}
        closeLabel={t("common.close")}
        wide
        lead={v && !v.live ? t("mods.stale") : undefined}
      >
        {error && (
          <p className="error" role="alert">
            {error}
          </p>
        )}
        {v && (
          <table className="rows mods" style={{ width: "100%" }}>
            <thead>
              <tr>
                <th />
                <th>{t("mods.name")}</th>
                <th>{t("mods.version")}</th>
                <th>{t("mods.state")}</th>
                <th />
              </tr>
            </thead>
            {sections.map((sec) => {
              const list = v[sec];
              const main = list.filter((m) => !m.dependency);
              const deps = list.filter((m) => m.dependency);
              const shown = showDeps[sec] === true;
              return (
                <tbody key={sec}>
                  <tr className="sect">
                    <th colSpan={4}>
                      <span className="sect-title">{t(`mods.${sec}`)}</span>{" "}
                      <span className="muted">{count(sec)}</span>
                    </th>
                    <th className="num">
                      {sec === "user" && (
                        <span className="row-actions">
                          <IconButton
                            icon="file-plus"
                            label={t("mods.addUser")}
                            disabled={busy}
                            onClick={addUser}
                          />
                          <IconButton
                            icon="folder"
                            label={t("mods.openFolder")}
                            onClick={() => run(() => api.openFolder(gwKey, true))}
                          />
                        </span>
                      )}
                    </th>
                  </tr>
                  {list.length === 0 && (
                    <tr>
                      <td />
                      <td colSpan={4} className="muted">
                        {t("mods.empty")}
                      </td>
                    </tr>
                  )}
                  {main.map((m) => row(sec, m))}
                  {deps.length > 0 && (
                    <tr>
                      <td />
                      <td colSpan={4}>
                        <button
                          type="button"
                          aria-expanded={shown}
                          aria-label={
                            shown ? t("mods.hideDeps") : t("mods.showDeps", { count: deps.length })
                          }
                          onClick={() => setShowDeps({ ...showDeps, [sec]: !shown })}
                        >
                          {shown ? `−${deps.length}` : `+${deps.length}`}
                        </button>
                      </td>
                    </tr>
                  )}
                  {shown && deps.map((m) => row(sec, m))}
                </tbody>
              );
            })}
          </table>
        )}
        {v && v.kept_bytes > 0 && (
          <p className="s muted">{t("mods.keptBytes", { size: bytes(v.kept_bytes) })}</p>
        )}
      </Modal>
      {removing && (
        <ConfirmModal
          title={t("mods.removeTitle", { file: removing.title })}
          body={t("mods.removeConfirm")}
          cancelLabel={t("mods.removeNo")}
          confirmLabel={t("mods.removeYes")}
          closeLabel={t("common.close")}
          onCancel={() => setRemoving(null)}
          onConfirm={() => {
            const f = removing.id;
            setRemoving(null);
            run(() => api.removeUserMod(gwKey, f));
          }}
        />
      )}
    </>
  );
}
