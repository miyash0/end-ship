import type { ChangeOp, GatewayDetail } from "@end-ship/api-types";
import { useTranslation } from "@end-ship/i18n";
import { Icon } from "@end-ship/ui";
import { useCallback, useEffect, useState } from "react";
import { ConnectTab } from "./ConnectTab";
import { FilesTab } from "./FilesTab";
import { ModsTab } from "./ModsTab";
import { Preview } from "./Preview";
import { SettingsTab } from "./SettingsTab";
import { Untracked } from "./Untracked";
import { api } from "./api";
import { errorText, loaderName } from "./util";

type Tab = "mods" | "files" | "connect" | "settings";

export function ServerDetail({ id, onBack }: { id: string; onBack: () => void }) {
  const { t } = useTranslation("server");
  const [d, setD] = useState<GatewayDetail | null>(null);
  const [tab, setTab] = useState<Tab>("mods");
  const [ops, setOps] = useState<ChangeOp[] | null>(null);
  const [untracked, setUntracked] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const load = useCallback(() => {
    api
      .detail(id)
      .then(setD)
      .catch((e) => setError(errorText(e)));
  }, [id]);
  useEffect(() => {
    load();
  }, [load]);
  const act = async (f: () => Promise<unknown>) => {
    setError(null);
    try {
      await f();
      load();
    } catch (e) {
      setError(errorText(e));
    }
  };
  const back = (
    <button
      type="button"
      className="link back"
      onClick={() => {
        if (ops) setOps(null);
        else if (untracked) setUntracked(false);
        else onBack();
      }}
    >
      <Icon name="back" />
      {ops || untracked ? d?.summary.display_name : t("detail.back")}
    </button>
  );
  if (!d)
    return (
      <>
        {back}
        {error ? <p className="error">{error}</p> : <p className="muted">{t("common.loading")}</p>}
      </>
    );
  const s = d.summary;
  if (ops) {
    return (
      <>
        {back}
        <Preview
          id={id}
          ops={ops}
          onDone={() => {
            setOps(null);
            setUntracked(false);
            load();
          }}
          onCancel={() => setOps(null)}
        />
      </>
    );
  }
  if (untracked) {
    return (
      <>
        {back}
        <Untracked id={id} onImport={setOps} onCancel={() => setUntracked(false)} />
      </>
    );
  }
  const tabs: Tab[] = ["mods", "files", "connect", "settings"];
  return (
    <>
      {back}
      <h1 style={{ marginTop: 16 }}>{s.display_name}</h1>
      <p className="s muted">
        <code>{s.gateway_id}</code> ·{" "}
        {t("detail.summary", {
          mc: s.target.mc_version,
          loader: loaderName(s.target.loader),
          lv: s.target.loader_version,
          rev: s.published_revision,
        })}
      </p>
      {error && <p className="error">{t("common.error", { message: error })}</p>}
      {s.written_revision != null && (
        <div className="notice">
          <span>
            <span className="warn">{t("detail.pending", { rev: s.written_revision })}</span>{" "}
            <span className="muted">{t("detail.pendingHint")}</span>
          </span>
          <span className="notice-actions">
            <button type="button" onClick={() => act(() => api.discard(id))}>
              {t("detail.discard")}
            </button>
            <button type="button" className="primary" onClick={() => act(() => api.publish(id))}>
              {t("detail.publish")}
            </button>
          </span>
        </div>
      )}
      <nav className="tabs" aria-label="tabs">
        {tabs.map((k) => (
          <a
            key={k}
            href={`#${k}`}
            aria-current={tab === k ? "page" : undefined}
            onClick={(e) => {
              e.preventDefault();
              setTab(k);
            }}
          >
            {t(`detail.tabs.${k}`)}
          </a>
        ))}
      </nav>
      {tab === "mods" && (
        <ModsTab id={id} items={d.items} onChange={setOps} onUntracked={() => setUntracked(true)} />
      )}
      {tab === "files" && <FilesTab items={d.items} onChange={setOps} />}
      {tab === "connect" && <ConnectTab summary={s} onChanged={load} />}
      {tab === "settings" && <SettingsTab summary={s} onChanged={load} onDeleted={onBack} />}
    </>
  );
}
