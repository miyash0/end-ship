import type { GatewaySummary } from "@end-ship/api-types";
import { useTranslation } from "@end-ship/i18n";
import { Button, IconButton, StatusIcon, Tooltip } from "@end-ship/ui";
import type { Dialog } from "./App";

/** 状態。配布の停止を先に出し、次に未公開の変更、どれでもなければ公開済み */
function StateCell({ s, untracked }: { s: GatewaySummary; untracked: number }) {
  const { t } = useTranslation("server");
  const lines: string[] = [];
  let kind: "ok" | "warn" | "stop" = "ok";
  let icon: "check" | "up" | "pause" = "check";
  let label = t("state.published");
  if (!s.enabled) {
    kind = "stop";
    icon = "pause";
    label = t("state.disabled");
    lines.push(s.disabled_message || t("state.stopped"));
  } else if (s.written_revision !== null) {
    kind = "warn";
    icon = "up";
    label = t("state.pending");
  }
  if (s.written_revision !== null)
    lines.push(
      t("state.pendingRevs", {
        published: s.published_revision ?? "—",
        written: s.written_revision,
      }),
    );
  else if (s.published_revision !== null)
    lines.push(t("state.publishedRev", { rev: s.published_revision }));
  else lines.push(t("state.noPublished"));
  if (untracked > 0) lines.push(t("state.unmanaged", { count: untracked }));
  return (
    <StatusIcon
      kind={kind}
      icon={icon}
      label={label}
      note={lines.map((l) => <div key={l}>{l}</div>)}
    />
  );
}

/** 次の 1 手: 公開 URL が未設定なら接続、書き込み済みのリビジョンがあれば公開 */
function nextOf(s: GatewaySummary, publicUrlSet: boolean): "connect" | "publish" | null {
  if (!publicUrlSet) return "connect";
  if (s.written_revision !== null) return "publish";
  return null;
}

export function ServerTable(props: {
  rows: GatewaySummary[];
  untracked: Record<string, number>;
  publicUrlSet: boolean;
  flash: ReadonlySet<string>;
  onOpen: (d: Dialog) => void;
}) {
  const { t } = useTranslation("server");
  return (
    <div className="tw">
      <table className="srv">
        <thead>
          <tr>
            <th>{t("servers.name")}</th>
            <th className="state">{t("servers.state")}</th>
            <th className="num">{t("servers.mods")}</th>
            <th className="num">{t("servers.files")}</th>
            <th>
              <span className="sr">{t("servers.connect")}</span>
            </th>
            <th>
              <span className="sr">{t("servers.publish")}</span>
            </th>
            <th className="act">
              <span className="sr">{t("servers.settings")}</span>
            </th>
          </tr>
        </thead>
        <tbody>
          {props.rows.map((s) => {
            const id = s.gateway_id;
            const untracked = props.untracked[id] ?? 0;
            const next = nextOf(s, props.publicUrlSet);
            return (
              <tr key={id} className={props.flash.has(id) ? "notice-flash" : undefined}>
                <td className="name">
                  <Tooltip label={t("servers.idTip", { id })}>
                    <span>{s.display_name}</span>
                  </Tooltip>
                </td>
                <td className="state">
                  <StateCell s={s} untracked={untracked} />
                </td>
                <td className="num">
                  <Tooltip
                    label={
                      untracked > 0
                        ? t("servers.unmanagedTip", { count: untracked })
                        : t("servers.openMods")
                    }
                  >
                    <button
                      type="button"
                      aria-label={t("servers.openMods")}
                      onClick={() => props.onOpen({ kind: "mods", id })}
                    >
                      {s.mod_count}
                      {untracked > 0 ? "*" : ""}
                    </button>
                  </Tooltip>
                </td>
                <td className="num">
                  <Tooltip label={t("servers.openFiles")}>
                    <button
                      type="button"
                      aria-label={t("servers.openFiles")}
                      onClick={() => props.onOpen({ kind: "files", id })}
                    >
                      {s.file_count}
                    </button>
                  </Tooltip>
                </td>
                <td>
                  <Button
                    variant={next === "connect" ? "primary" : "default"}
                    onClick={() => props.onOpen({ kind: "connect", id })}
                  >
                    {t("servers.connect")}
                  </Button>
                </td>
                <td>
                  <Button
                    variant={next === "publish" ? "primary" : "default"}
                    disabled={s.written_revision === null}
                    reason={t("servers.noPublish")}
                    onClick={() => props.onOpen({ kind: "publish", id })}
                  >
                    {t("servers.publish")}
                  </Button>
                </td>
                <td className="act">
                  <IconButton
                    icon="settings"
                    label={t("servers.settings")}
                    align="end"
                    onClick={() => props.onOpen({ kind: "settings", id })}
                  />
                </td>
              </tr>
            );
          })}
        </tbody>
      </table>
    </div>
  );
}
