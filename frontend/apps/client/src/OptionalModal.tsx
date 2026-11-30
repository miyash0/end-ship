import { useTranslation } from "@end-ship/i18n";
import { Modal } from "@end-ship/ui";
import { type ReactNode, useEffect, useState } from "react";
import { type OptionalItem, api } from "./api";

/** 任意 MOD の選択。チェックするとすぐに保存する */
export function OptionalList({
  gwKey,
  onLoaded,
}: { gwKey: string; onLoaded?: (items: OptionalItem[]) => void }) {
  const { t } = useTranslation("client");
  const [items, setItems] = useState<OptionalItem[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    api
      .optional(gwKey)
      .then((l) => {
        setItems(l);
        onLoaded?.(l);
      })
      .catch((e) => setError(String(e)));
  }, [gwKey, onLoaded]);
  const toggle = async (i: OptionalItem, on: boolean) => {
    try {
      await api.setOptional(gwKey, i.item_id, on);
      setItems(await api.optional(gwKey));
    } catch (e) {
      setError(String(e));
    }
  };
  if (error) return <p className="error">{error}</p>;
  if (!items) return null;
  if (items.length === 0) return <p className="muted">{t("optional.empty")}</p>;
  return (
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
        {items.map((i) => (
          <tr key={i.item_id}>
            <td>
              <input
                type="checkbox"
                aria-label={`${t("optional.use")}: ${i.title}`}
                checked={i.enabled}
                onChange={(e) => toggle(i, e.currentTarget.checked)}
              />
            </td>
            <td>{i.title}</td>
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
  );
}

export function OptionalModal({
  gwKey,
  onClose,
  actions,
}: { gwKey: string; onClose: () => void; actions?: ReactNode }) {
  const { t } = useTranslation("client");
  return (
    <Modal
      title={t("optional.title")}
      onClose={onClose}
      closeLabel={t("common.close")}
      lead={t("optional.lead")}
      wide
      actions={actions}
    >
      <OptionalList gwKey={gwKey} />
    </Modal>
  );
}
