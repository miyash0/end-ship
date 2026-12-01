import "@testing-library/jest-dom/vitest";
import { initI18n, setLanguage } from "@end-ship/i18n";

// 日本語の環境として動かす（auto の言語もブラウザの言語に従うため）
Object.defineProperty(navigator, "language", { value: "ja-JP", configurable: true });
initI18n("ja");
// 言語を変えるテストのあとも日本語に戻す
afterEach(() => setLanguage("ja"));
