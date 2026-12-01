import { useTranslation } from "@end-ship/i18n";
import { Icon, IconButton } from "@end-ship/ui";
import type { Dialog } from "./App";
import { type GatewayRow, type ProgressEvent, type Status, countText, targetText } from "./api";

function StateCell({
  row,
  s,
  p,
  onOpen,
}: { row: GatewayRow; s?: Status; p?: ProgressEvent; onOpen: (d: Dialog) => void }) {
  const { t } = useTranslation("client");
  if (p) {
    const phase =
      { download: "downloading", assemble: "assembling", prism: "prism", launching: "launching" }[
        p.phase
      ] ?? "downloading";
    return (
      <td>
        {t(`status.${phase}`)}
        {p.total > 0 && <progress value={p.done} max={p.total} />}
      </td>
    );
  }
  if (!s) return <td className="faint">{t("status.checking")}</td>;
  switch (s.kind) {
    case "ready":
      return <td className="ok">{t("status.ready")}</td>;
    case "never_synced":
      return <td className="muted">{t("status.never_synced")}</td>;
    case "changes":
      return (
        <td>
          <button
            type="button"
            className="link warn"
            onClick={() => onOpen({ kind: "changes", key: row.key })}
          >
            {t("status.changes", { count: s.count })}
          </button>
        </td>
      );
    case "disabled": {
      const text = t("status.disabled", { message: s.message ?? "" });
      return (
        <td className="muted msg" title={text}>
          {text}
        </td>
      );
    }
    case "too_old":
      return <td className="danger">{t("status.too_old", { min: s.message ?? "" })}</td>;
    case "unauthorized":
      return <td className="danger">{t("status.unauthorized")}</td>;
    default:
      return (
        <td className="warn" title={s.message ?? undefined}>
          {t("status.unreachable")}
        </td>
      );
  }
}

export function GatewayTable(props: {
  rows: GatewayRow[];
  status: Record<string, Status>;
  progress: Record<string, ProgressEvent>;
  onOpen: (d: Dialog) => void;
  onFolder: (key: string) => void;
}) {
  const { t } = useTranslation("client");
  return (
    <div style={{ overflowX: "auto" }}>
      <table className="gws">
        <thead>
          <tr>
            <th>{t("gateways.name")}</th>
            <th>{t("gateways.version")}</th>
            <th>{t("gateways.address")}</th>
            <th>{t("gateways.state")}</th>
            <th>{t("gateways.required")}</th>
            <th>{t("gateways.optional")}</th>
            <th>{t("gateways.user")}</th>
            <th />
          </tr>
        </thead>
        <tbody>
          {props.rows.map((r) => {
            const s = props.status[r.key];
            const p = props.progress[r.key];
            const blocked =
              Boolean(p) ||
              (s !== undefined && ["disabled", "unauthorized", "too_old"].includes(s.kind));
            return (
              <tr key={r.key}>
                {r.custom_name ? (
                  <td className="name">
                    <div>{r.custom_name}</div>
                    <div className="s faint">{r.server_name}</div>
                  </td>
                ) : (
                  <td className="name">{r.server_name}</td>
                )}
                <td className="muted">{targetText(r.target)}</td>
                <td className="muted mono">{r.base_url}</td>
                <StateCell row={r} s={s} p={p} onOpen={props.onOpen} />
                {(
                  [
                    [
                      "required",
                      countText(r.counts.required),
                      s?.required_stale || r.counts.required_stale,
                      "staleRequired",
                    ],
                    [
                      "optional",
                      countText(r.counts.optional),
                      // 予約は手元だけでわかるので、状態の確認を待たずに出す
                      s?.optional_stale || r.counts.optional_stale,
                      "staleOptional",
                    ],
                    ["user", `${r.counts.user_enabled} / ${r.counts.user_total}`, false, ""],
                  ] as const
                ).map(([tab, text, stale, why]) => (
                  <td key={tab}>
                    <button
                      type="button"
                      className="link"
                      disabled={Boolean(p)}
                      title={stale ? t(`gateways.${why}`) : undefined}
                      onClick={() => props.onOpen({ kind: "mods", key: r.key, tab })}
                    >
                      {stale ? `${text}*` : text}
                    </button>
                  </td>
                ))}
                <td className="act">
                  <IconButton
                    icon="settings"
                    label={t("gateways.settings")}
                    disabled={Boolean(p)}
                    onClick={() => props.onOpen({ kind: "settings", key: r.key })}
                  />
                  <IconButton
                    icon="info"
                    label={t("gateways.server")}
                    onClick={() => props.onOpen({ kind: "server", key: r.key })}
                  />
                  <IconButton
                    icon="folder"
                    label={t("gateways.openFolder")}
                    onClick={() => props.onFolder(r.key)}
                  />
                  {!p && (
                    <button
                      type="button"
                      className="primary play"
                      title={t("gateways.play")}
                      aria-label={t("gateways.play")}
                      disabled={blocked}
                      onClick={() => props.onOpen({ kind: "launch", key: r.key })}
                    >
                      <Icon name="play" />
                    </button>
                  )}
                </td>
              </tr>
            );
          })}
        </tbody>
      </table>
    </div>
  );
}
