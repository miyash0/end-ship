import { useTranslation } from "@end-ship/i18n";
import {
  IconButton,
  type IconName,
  ProgressLine,
  StatusIcon,
  type StatusKind,
  Tooltip,
} from "@end-ship/ui";
import type { Dialog } from "./App";
import { type GatewayRow, type ProgressEvent, type Status, bytes, displayName } from "./api";

type Face = { kind: StatusKind; icon: IconName | "spinner" };

const faces: Record<string, Face> = {
  ready: { kind: "ok", icon: "check" },
  changes: { kind: "warn", icon: "up" },
  never_synced: { kind: "idle", icon: "circle" },
  disabled: { kind: "stop", icon: "pause" },
  unauthorized: { kind: "stop", icon: "key" },
  too_old: { kind: "stop", icon: "down" },
  unreachable: { kind: "warn", icon: "unplug" },
};

type Next = "play" | "sync" | "settings" | null;
const nextOf: Record<string, Next> = {
  ready: "play",
  changes: "sync",
  never_synced: "sync",
  unauthorized: "settings",
  unreachable: "play",
};

function StateCell({
  row,
  s,
  p,
}: {
  row: GatewayRow;
  s?: Status;
  p?: ProgressEvent;
}) {
  const { t } = useTranslation("client");
  if (p) return <ProgressCell p={p} />;
  if (!s) return <StatusIcon kind="idle" icon="spinner" label={t("status.checking")} />;
  const face = faces[s.kind] ?? { kind: "warn", icon: "unplug" };
  const label = t(`status.${s.kind}`);
  let note: string | undefined;
  switch (s.kind) {
    case "changes":
      note = [
        t("status.note.changes", { count: s.count }),
        s.optional_stale || row.counts.optional_stale ? t("status.note.reserved") : null,
      ]
        .filter(Boolean)
        .join(" · ");
      break;
    case "disabled":
      note = s.message ?? undefined;
      break;
    case "unauthorized":
      note = t("status.note.unauthorized");
      break;
    case "too_old":
      note = t("status.note.too_old", { min: s.message ?? "" });
      break;
    case "unreachable":
      note = [s.message, t("status.note.unreachable")].filter(Boolean).join(" ");
      break;
  }
  return <StatusIcon kind={face.kind} icon={face.icon} label={label} note={note} />;
}

const phaseIcons: Record<string, IconName> = {
  download: "down",
  assemble: "package",
  prism: "down",
  launching: "play",
};

function ProgressCell({ p }: { p: ProgressEvent }) {
  const { t } = useTranslation("client");
  const phase = p.phase in phaseIcons ? p.phase : "download";
  const known = p.total > 0;
  const value =
    phase === "assemble" || phase === "launching" || !known ? null : (p.done / p.total) * 100;
  let text = "";
  if (known && phase === "download" && p.files_total > 0)
    text = t("progress.files", {
      done: p.files_done,
      total: p.files_total,
      size: bytes(p.done),
      totalSize: bytes(p.total),
    });
  else if (known && phase !== "assemble" && phase !== "launching")
    text = t("progress.bytes", { size: bytes(p.done), totalSize: bytes(p.total) });
  return (
    <ProgressLine
      icon={phaseIcons[phase] ?? "down"}
      label={t(`progress.${phase}`)}
      value={value}
      valueText={text}
    />
  );
}

/** 一覧の行の MOD の数: 必須・任意・ユーザの、使っている数の合計 */
function modCount(r: GatewayRow): string {
  const c = r.counts;
  if (!c.required && !c.optional && c.user_total === 0) return "—";
  return String((c.required?.local ?? 0) + (c.optional?.local ?? 0) + c.user_enabled);
}

export function GatewayTable(props: {
  rows: GatewayRow[];
  status: Record<string, Status>;
  progress: Record<string, ProgressEvent>;
  preparing: ReadonlySet<string>;
  flash: ReadonlySet<string>;
  onOpen: (d: Dialog) => void;
  onSync: (key: string) => void;
  onPlay: (key: string) => void;
}) {
  const { t } = useTranslation("client");
  return (
    <div style={{ overflowX: "auto" }}>
      <table className="gws">
        <thead>
          <tr>
            <th>{t("gateways.name")}</th>
            <th className="state">{t("gateways.state")}</th>
            <th className="num">{t("gateways.mods")}</th>
            <th className="act">
              <span className="sr">{t("gateways.actions")}</span>
            </th>
          </tr>
        </thead>
        <tbody>
          {props.rows.map((r) => {
            const s = props.status[r.key];
            const p = props.progress[r.key];
            const syncing = Boolean(p);
            const blocked =
              s !== undefined && ["disabled", "unauthorized", "too_old"].includes(s.kind);
            const next = s ? (nextOf[s.kind] ?? null) : null;
            const stale =
              s?.required_stale ||
              r.counts.required_stale ||
              s?.optional_stale ||
              r.counts.optional_stale;
            const busyReason = syncing ? t("gateways.busyReason") : undefined;
            const name = displayName(r);
            return (
              <tr key={r.key} className={props.flash.has(r.key) ? "notice-flash" : undefined}>
                <td className="name">
                  {r.custom_name ? (
                    <Tooltip label={t("gateways.serverName", { name: r.server_name })}>
                      <span>{name}</span>
                    </Tooltip>
                  ) : (
                    name
                  )}
                </td>
                <td className="state">
                  <StateCell row={r} s={s} p={p} />
                </td>
                <td className="num">
                  <Tooltip label={stale ? t("gateways.staleChanges") : t("gateways.openMods")}>
                    <button
                      type="button"
                      aria-label={t("gateways.openMods")}
                      disabled={syncing}
                      onClick={() => props.onOpen({ kind: "mods", key: r.key })}
                    >
                      {modCount(r)}
                      {stale ? "*" : ""}
                    </button>
                  </Tooltip>
                </td>
                <td className="act">
                  <IconButton
                    icon="settings"
                    label={t("gateways.settings")}
                    primary={next === "settings"}
                    disabled={syncing}
                    reason={busyReason}
                    onClick={() => props.onOpen({ kind: "gw-settings", key: r.key })}
                  />
                  <IconButton
                    icon="info"
                    label={t("gateways.server")}
                    onClick={() => props.onOpen({ kind: "server", key: r.key })}
                  />
                  <IconButton
                    icon="refresh"
                    label={t("gateways.sync")}
                    primary={next === "sync"}
                    disabled={syncing || blocked}
                    busy={props.preparing.has(r.key)}
                    reason={busyReason ?? t("gateways.blockedReason")}
                    onClick={() => props.onSync(r.key)}
                  />
                  <IconButton
                    icon="play"
                    label={t("gateways.play")}
                    primary={next === "play"}
                    disabled={syncing || blocked || s?.kind === "never_synced"}
                    reason={
                      busyReason ??
                      (s?.kind === "never_synced"
                        ? t("gateways.neverSyncedReason")
                        : t("gateways.blockedReason"))
                    }
                    onClick={() => props.onPlay(r.key)}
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
