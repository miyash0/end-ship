import { useTranslation } from "@end-ship/i18n";

export function App() {
  const { t } = useTranslation();
  return <h1>{t("client:gateways.title")}</h1>;
}
