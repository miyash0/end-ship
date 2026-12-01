import { useTranslation } from "@end-ship/i18n";
import { IconButton, Modal } from "@end-ship/ui";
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

export type ModTab = "required" | "optional" | "user";

/** MOD インスペクタ（mod-counts-and-inspector 5.4）。依存関係とバージョンを確かめ、任意 MOD とユーザ MOD を切り替える */
export function ModInspector(props: {
  gwKey: string;
  name: string;
  tab: ModTab;
  onClose: () => void;
}) {
  const { t } = useTranslation("client");
  const { gwKey } = props;
  const [tab, setTab] = useState<ModTab>(props.tab);
  const [v, setV] = useState<Inspector | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [open_, setOpen] = useState<string | null>(null);
  const [removing, setRemoving] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [showDeps, setShowDeps] = useState(false);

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
    f()
      .then(load)
      .catch((e) => setError(errorMessage(t, e)))
      .finally(() => setBusy(false));
  };
  const setOptional = (id: string, state: OptionalState) =>
    run(() => api.setOptionalState(gwKey, id, state));
  const addUser = () =>
    run(async () => {
      const picked = await open({
        multiple: true,
        filters: [{ name: "jar", extensions: ["jar"] }],
      });
      const paths = picked === null ? [] : Array.isArray(picked) ? picked : [picked];
      for (const p of paths) await api.addUserMod(gwKey, p);
    });

  const stateText = (s: ModState): string => {
    if (s.state === "kept_because_used")
      return t("mods.states.kept_because_used", { by: s.detail.join(", ") });
    if (s.state === "auto_disabled") return t(`mods.reason.${s.detail}`);
    return t(`mods.states.${s.state}`);
  };
  const stateClass = (s: ModState): string =>
    ({
      present: "ok",
      on: "ok",
      enabled: "ok",
      pending: "accent",
      kept: "muted",
      off: "faint",
      user_disabled: "muted",
      auto_disabled: "warn",
      forced: "warn",
      kept_because_used: "muted",
    })[s.state] ?? "";

  const actions = (m: ModView) => {
    // 依存として入った MOD の状態は、使う側の MOD に従う
    if (m.dependency) return [];
    const btn = (label: string, f: () => void) => (
      <button key={label} type="button" className="link" disabled={busy} onClick={f}>
        {label}
      </button>
    );
    if (tab === "optional") {
      switch (m.state.state) {
        case "on":
          return [
            btn(t("mods.disable"), () => setOptional(m.id, "kept")),
            btn(t("mods.remove"), () => setOptional(m.id, "off")),
          ];
        case "kept":
          return [
            btn(t("mods.enable"), () => setOptional(m.id, "on")),
            btn(t("mods.remove"), () => setOptional(m.id, "off")),
          ];
        case "off":
          return [btn(t("mods.install"), () => setOptional(m.id, "on"))];
        case "kept_because_used":
          return [btn(t("mods.enable"), () => setOptional(m.id, "on"))];
        // 次の起動で入る（インストールの予約、または Gateway で更新された）: 予約を取り消せる。
        // ファイルが無ければ無効化も「入れていない」になる
        case "pending":
          return [
            btn(t("mods.disable"), () => setOptional(m.id, "kept")),
            btn(t("mods.remove"), () => setOptional(m.id, "off")),
          ];
        default:
          return [];
      }
    }
    if (tab === "user") {
      const toggle =
        m.state.state === "user_disabled"
          ? btn(t("mods.enable"), () => run(() => api.setUserModDisabled(gwKey, m.id, false)))
          : btn(t("mods.disable"), () => run(() => api.setUserModDisabled(gwKey, m.id, true)));
      const force =
        m.state.state === "auto_disabled"
          ? [btn(t("mods.force"), () => run(() => api.forceUserMod(gwKey, m.id, true)))]
          : m.state.state === "forced"
            ? [btn(t("mods.unforce"), () => run(() => api.forceUserMod(gwKey, m.id, false)))]
            : [];
      return [toggle, ...force, btn(t("mods.remove"), () => setRemoving(m.id))];
    }
    return [];
  };

  const list = v ? v[tab] : [];
  // 依存として入った MOD は、既定では畳んでおく
  const main = list.filter((m) => !m.dependency);
  const deps = list.filter((m) => m.dependency);
  const row = (m: ModView) => (
    <Fragment key={m.id}>
      <tr>
        <td>
          <button
            type="button"
            className="link"
            aria-label={t("mods.details", { title: m.title })}
            aria-expanded={open_ === m.id}
            onClick={() => setOpen(open_ === m.id ? null : m.id)}
          >
            {open_ === m.id ? "▾" : "▸"}
          </button>
        </td>
        <td>
          {m.title}
          {m.dependency && <span className="s faint"> {t("mods.dependency")}</span>}
        </td>
        <td className="muted">{m.version ?? "—"}</td>
        <td className={stateClass(m.state)}>{stateText(m.state)}</td>
        <td className="num" style={{ display: "flex", gap: 12, justifyContent: "flex-end" }}>
          {actions(m)}
        </td>
      </tr>
      {open_ === m.id && (
        <tr>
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
  const tabs: { id: ModTab; label: string }[] = v
    ? [
        { id: "required", label: `${t("mods.required")} ${countText(v.counts.required)}` },
        { id: "optional", label: `${t("mods.optional")} ${countText(v.counts.optional)}` },
        {
          id: "user",
          label: `${t("mods.user")} ${v.counts.user_enabled} / ${v.counts.user_total}`,
        },
      ]
    : [];

  return (
    <Modal
      title={t("mods.title", { name: props.name })}
      onClose={props.onClose}
      closeLabel={t("common.close")}
      wide
      lead={v && !v.live ? t("mods.stale") : undefined}
      actions={
        <span style={{ display: "flex", gap: 2 }}>
          <IconButton icon="file-plus" label={t("mods.addUser")} onClick={addUser} />
          <IconButton
            icon="folder"
            label={t("mods.openFolder")}
            onClick={() => run(() => api.openFolder(gwKey, true))}
          />
        </span>
      }
    >
      {error && (
        <p className="error" role="alert">
          {error}
        </p>
      )}
      {v && (
        <>
          <div role="tablist" style={{ display: "flex", gap: 16, marginBottom: 12 }}>
            {tabs.map((x) => (
              <button
                key={x.id}
                type="button"
                role="tab"
                aria-selected={tab === x.id}
                className={tab === x.id ? "link accent" : "link"}
                onClick={() => {
                  setTab(x.id);
                  setOpen(null);
                  setRemoving(null);
                  setShowDeps(false);
                }}
              >
                {x.label}
              </button>
            ))}
          </div>
          {removing && (
            <p className="warn">
              {t("mods.removeConfirm", { file: removing })}{" "}
              <button type="button" className="link" onClick={() => setRemoving(null)}>
                {t("mods.removeNo")}
              </button>{" "}
              <button
                type="button"
                className="link danger"
                disabled={busy}
                onClick={() => {
                  const f = removing;
                  setRemoving(null);
                  run(() => api.removeUserMod(gwKey, f));
                }}
              >
                {t("mods.removeYes")}
              </button>
            </p>
          )}
          {list.length === 0 ? (
            <p className="muted">{t("mods.empty")}</p>
          ) : (
            <table className="rows" style={{ width: "100%" }}>
              <thead>
                <tr>
                  <th />
                  <th>{t("mods.name")}</th>
                  <th>{t("mods.version")}</th>
                  <th>{t("mods.state")}</th>
                  <th />
                </tr>
              </thead>
              <tbody>
                {main.map(row)}
                {deps.length > 0 && (
                  <tr>
                    <td />
                    <td colSpan={4}>
                      <button
                        type="button"
                        className="link s"
                        aria-expanded={showDeps}
                        aria-label={
                          showDeps ? t("mods.hideDeps") : t("mods.showDeps", { count: deps.length })
                        }
                        title={
                          showDeps ? t("mods.hideDeps") : t("mods.showDeps", { count: deps.length })
                        }
                        onClick={() => setShowDeps(!showDeps)}
                      >
                        {showDeps ? `−${deps.length}` : `+${deps.length}`}
                      </button>
                    </td>
                  </tr>
                )}
                {showDeps && deps.map(row)}
              </tbody>
            </table>
          )}
          {v.kept_bytes > 0 && (
            <p className="s muted">{t("mods.keptBytes", { size: bytes(v.kept_bytes) })}</p>
          )}
        </>
      )}
    </Modal>
  );
}
