import enClient from "../locales/en/client.json";
import enCommon from "../locales/en/common.json";
import enServer from "../locales/en/server.json";
import jaClient from "../locales/ja/client.json";
import jaCommon from "../locales/ja/common.json";
import jaServer from "../locales/ja/server.json";
import { initI18n, languageOf, resolveLanguage, setLanguage } from "./index";

test("translates product names", () => {
  const i18n = initI18n("ja");
  expect(i18n.t("common:product.client")).toBe("End Ship");
  expect(i18n.t("common:product.server")).toBe("End Gateway");
});

test("switches the language", async () => {
  const i18n = initI18n("ja");
  await setLanguage("en");
  expect(i18n.t("client:status.note.changes", { count: 1 })).toBe("1 setup change");
  expect(i18n.t("client:status.note.changes", { count: 6 })).toBe("6 setup changes");
  await setLanguage("ja");
  expect(i18n.t("client:status.note.changes", { count: 6 })).toBe("構成の変更 6 件");
});

test("auto follows the language tag", () => {
  expect(languageOf("ja-JP")).toBe("ja");
  expect(languageOf("ja")).toBe("ja");
  expect(languageOf("en-US")).toBe("en");
  expect(languageOf("de")).toBe("en");
  expect(languageOf("jav")).toBe("en");
  expect(languageOf(undefined)).toBe("en");
  expect(resolveLanguage("auto", "ja-JP")).toBe("ja");
  expect(resolveLanguage("en", "ja-JP")).toBe("en");
  expect(resolveLanguage("ja", "en-US")).toBe("ja");
});

type Tree = { [k: string]: string | Tree };

/** キー → 値。英語の複数形（_one / _other）は 1 つのキーにまとめる */
function flatten(t: Tree, prefix = "", out = new Map<string, string[]>()) {
  for (const [k, v] of Object.entries(t)) {
    if (typeof v === "string") {
      const key = prefix + k.replace(/_(one|other)$/, "");
      out.set(key, [...(out.get(key) ?? []), v]);
    } else {
      flatten(v, `${prefix}${k}.`, out);
    }
  }
  return out;
}

const placeholders = (s: string) => [...s.matchAll(/\{\{(\w+)\}\}/g)].map((m) => m[1]).sort();

test.each([
  ["common", jaCommon, enCommon],
  ["client", jaClient, enClient],
  ["server", jaServer, enServer],
])("%s has the same keys and placeholders in ja and en", (_, ja, en) => {
  const j = flatten(ja as Tree);
  const e = flatten(en as Tree);
  expect([...e.keys()].sort()).toEqual([...j.keys()].sort());
  for (const [key, values] of e) {
    for (const v of [...values, ...(j.get(key) ?? [])]) {
      expect(placeholders(v), key).toEqual(placeholders(values.at(-1) ?? ""));
    }
  }
});
