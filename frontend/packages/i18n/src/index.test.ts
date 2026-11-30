import { initI18n } from "./index";

test("translates product names", () => {
  const i18n = initI18n();
  expect(i18n.t("common:product.client")).toBe("End Ship");
  expect(i18n.t("common:product.server")).toBe("End Ship Gateway");
});
