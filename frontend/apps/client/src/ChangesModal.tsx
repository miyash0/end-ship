import { useTranslation } from "@end-ship/i18n";
import { Icon, Modal } from "@end-ship/ui";
import { useEffect, useState } from "react";
import { type ChangeEntry, api } from "./api";

const icons = { added: "plus", updated: "up", removed: "minus" } as const;

export function ChangesModal({ gwKey, onClose }: { gwKey: string; onClose: () => void }) {
  const { t } = useTranslation("client");
  const [list, setList] = useState<ChangeEntry[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    api
      .changes(gwKey)
      .then(setList)
      .catch((e) => setError(String(e)));
  }, [gwKey]);
  return (
    <Modal
      title={t("changes.title")}
      onClose={onClose}
      closeLabel={t("common.close")}
      lead={t("changes.lead")}
    >
      {error && <p className="error">{error}</p>}
      {list && list.length === 0 && <p className="muted">{t("changes.none")}</p>}
      <ul className="list changes">
        {list?.map((c) => (
          <li key={`${c.kind}-${c.title}`} title={t(`changes.${c.kind}`)}>
            <Icon name={icons[c.kind]} />
            <span>
              {c.title}{" "}
              <span className="s muted">
                {c.kind === "updated" && c.from ? `${c.from} → ${c.to ?? ""}` : (c.to ?? "")}
              </span>
            </span>
          </li>
        ))}
      </ul>
    </Modal>
  );
}
