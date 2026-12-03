// @end-ship/ui のトークンと部品を実ブラウザで確かめる（docs/specs/ui.md の「色」「アクセシビリティ」）。
//   node scripts/ui-check.mjs
// 製品（purple・teal）× テーマ（ライト・ダーク）の 4 通りで、文字 4.5:1、部品の枠・状態のアイコン・フォーカスの輪 3:1 を確かめる。
// 視差効果を減らすと transform が止まることも確かめる。
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const { chromium } = createRequire(`${root}/frontend/package.json`)("@playwright/test");
const ui = resolve(root, "frontend/packages/ui/src");
const css = readFileSync(`${ui}/tokens.css`, "utf8") + readFileSync(`${ui}/components.css`, "utf8");

const page = (product, theme, motion) => `<!doctype html>
<html data-product="${product}" data-theme="${theme}"${motion ? ` data-motion="${motion}"` : ""}>
<head><meta charset="utf-8"><style>${css}</style></head>
<body>
<header class="topbar" id="bar"><span class="brand"><span class="brand-name" id="brand">End</span></span>
  <div class="topbar-end"><button class="icon" id="bar-icon" aria-label="設定">S</button></div></header>
<div class="list-head" id="head"><h1 id="head-title">一覧</h1></div>
<table><thead><tr><th id="th">名前</th></tr></thead><tbody><tr><td id="td">a</td></tr></tbody></table>
<div class="dialog" id="dialog" style="margin:16px"><div class="dhead" id="dhead"><h2 id="dtitle">見出し</h2></div>
  <div class="dbody" id="dbody"><p id="p1">本文</p><p class="muted" id="p2">補足</p>
  <input type="text" id="input" value="x"><button id="outline">MOD</button><button id="primary" class="primary">起動</button>
  <button id="danger" class="btn-danger">削除</button><button id="off" disabled>押せない</button>
  <input type="checkbox" id="check"><input type="checkbox" class="toggle" id="toggle"><input type="checkbox" class="toggle" id="toggle-on" checked>
  <fieldset class="seg" id="seg"><label><input type="radio" name="x" checked><span>自動</span></label><label><input type="radio" name="x"><span>ライト</span></label></fieldset>
  </div></div>
<span class="status status-ok" id="ok"><svg class="i" viewBox="0 0 24 24"><path d="M20 6 9 17l-5-5"/></svg></span>
<span class="status status-warn" id="warn"><svg class="i" viewBox="0 0 24 24"><path d="M20 6 9 17l-5-5"/></svg></span>
<span class="status status-stop" id="stop"><svg class="i" viewBox="0 0 24 24"><path d="M20 6 9 17l-5-5"/></svg></span>
<span class="status status-info" id="info"><svg class="i" viewBox="0 0 24 24"><path d="M20 6 9 17l-5-5"/></svg></span>
<span class="status status-idle" id="idle"><svg class="i" viewBox="0 0 24 24"><path d="M20 6 9 17l-5-5"/></svg></span>
<div class="tip-host"><button id="tipbtn">t</button><span class="tip" id="tip">説明</span></div>
<span class="spinner" id="spinner"></span>
</body></html>`;

const lum = ([r, g, b]) => {
  const f = (v) => {
    const c = v / 255;
    return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  };
  return 0.2126 * f(r) + 0.7152 * f(g) + 0.0722 * f(b);
};
const ratio = (a, b) => {
  const [x, y] = [lum(a), lum(b)].sort((p, q) => q - p);
  return (x + 0.05) / (y + 0.05);
};

/** [前景の要素, 前景の性質, 背景の要素, 最低の比, 説明] */
const pairs = [
  ["brand", "color", "bar", 4.5, "上の帯の文字"],
  ["bar-icon", "color", "bar", 4.5, "上の帯のアイコン"],
  ["head-title", "color", "head", 4.5, "見出しの行の文字"],
  ["th", "color", "th", 4.5, "表の見出し"],
  ["td", "color", "td", 4.5, "表の本文"],
  ["dtitle", "color", "dhead", 4.5, "モーダルの上部の文字"],
  ["p1", "color", "dbody", 4.5, "本文（主）"],
  ["p2", "color", "dbody", 4.5, "本文（補足）"],
  ["primary", "color", "primary", 4.5, "塗りのボタンの文字"],
  ["danger", "color", "danger", 4.5, "危険のボタンの文字"],
  ["tip", "color", "tip", 4.5, "ツールチップの文字"],
  ["input", "borderTopColor", "dbody", 3, "入力欄の枠"],
  ["outline", "borderTopColor", "dbody", 3, "枠のボタンの枠"],
  ["check", "borderTopColor", "dbody", 3, "チェックボックスの枠"],
  ["toggle", "borderTopColor", "dbody", 3, "トグルの枠"],
  ["toggle-on", "backgroundColor", "dbody", 3, "トグル（オン）"],
  ["seg", "borderTopColor", "dbody", 3, "区分の選択の枠"],
  ...["ok", "warn", "stop", "info", "idle"].map((k) => [k, "color", k, 3, `状態のアイコン（${k}）`]),
];

const browser = await chromium.launch(
  process.env.CHROME_PATH ? { executablePath: process.env.CHROME_PATH, args: ["--no-sandbox"] } : {},
);
let failed = 0;
const fail = (msg) => {
  failed += 1;
  console.error(`NG  ${msg}`);
};

for (const product of ["purple", "teal"]) {
  for (const theme of ["light", "dark"]) {
    const p = await browser.newPage();
    await p.setContent(page(product === "teal" ? "gateway" : "end-ship", theme));
    const got = await p.evaluate((pairs) => {
      const parse = (s) => {
        const m = s.match(/rgba?\(([^)]+)\)|color\(srgb ([^)]+)\)/);
        if (!m) return null;
        if (m[2]) return m[2].split(/[ /]+/).slice(0, 3).map((v) => Math.round(Number(v) * 255));
        return m[1].split(/[ ,/]+/).slice(0, 3).map(Number);
      };
      return pairs.map(([fg, prop, bg]) => {
        const f = parse(getComputedStyle(document.getElementById(fg))[prop]);
        let el = document.getElementById(bg);
        let b = null;
        for (; el && !b; el = el.parentElement) {
          const c = parse(getComputedStyle(el).backgroundColor);
          const a = getComputedStyle(el).backgroundColor.match(/,\s*0\)$/);
          if (c && !a && getComputedStyle(el).backgroundColor !== "rgba(0, 0, 0, 0)") b = c;
        }
        return [f, b ?? parse(getComputedStyle(document.body).backgroundColor)];
      });
    }, pairs);
    pairs.forEach(([, , , min, name], i) => {
      const [f, b] = got[i];
      const r = ratio(f, b);
      if (process.env.UI_CHECK_VERBOSE) console.log(`${product}/${theme} ${name}: ${r.toFixed(2)} (${f}) on (${b})`);
      if (!f || !b || r < min) fail(`${product}/${theme} ${name}: ${r.toFixed(2)} < ${min}`);
    });

    // フォーカスの輪: 2px、地との差 3:1
    await p.keyboard.press("Tab");
    const ring = await p.evaluate(() => {
      const el = document.activeElement;
      const s = getComputedStyle(el);
      return { width: s.outlineWidth, style: s.outlineStyle, color: s.outlineColor, bg: getComputedStyle(document.body).backgroundColor };
    });
    if (ring.width !== "2px" || ring.style !== "solid") fail(`${product}/${theme} focus ring is ${ring.width} ${ring.style}`);
    const nums = (s) => s.match(/[\d.]+/g).slice(0, 3).map(Number);
    const rr = ratio(nums(ring.color), nums(ring.bg));
    if (rr < 3) fail(`${product}/${theme} focus ring contrast ${rr.toFixed(2)} < 3`);
    await p.close();
  }
}

// 視差効果を減らす: 出入りの位置の移動が 0 になり、スピナーが止まる
for (const [attr, label] of [["reduce", "設定でオン"]]) {
  const p = await browser.newPage();
  await p.setContent(page("end-ship", "light", attr));
  const r = await p.evaluate(() => ({
    shift: getComputedStyle(document.documentElement).getPropertyValue("--shift").trim(),
    spinner: getComputedStyle(document.getElementById("spinner")).animationName,
  }));
  if (r.shift !== "0px") fail(`${label}: --shift is ${r.shift}`);
  if (r.spinner !== "none") fail(`${label}: spinner still animates (${r.spinner})`);
  await p.close();
}
{
  const ctx = await browser.newContext({ reducedMotion: "reduce" });
  const p = await ctx.newPage();
  await p.setContent(page("end-ship", "light", ""));
  const shift = await p.evaluate(() => getComputedStyle(document.documentElement).getPropertyValue("--shift").trim());
  if (shift !== "0px") fail(`OS の設定で減らす: --shift is ${shift}`);
  await ctx.close();
}
{
  const ctx = await browser.newContext({ reducedMotion: "reduce" });
  const p = await ctx.newPage();
  await p.setContent(page("end-ship", "light", "full"));
  const shift = await p.evaluate(() => getComputedStyle(document.documentElement).getPropertyValue("--shift").trim());
  if (shift !== "8px") fail(`設定でオフ（OS はオン）: --shift is ${shift}`);
  await ctx.close();
}

await browser.close();
if (failed > 0) {
  console.error(`${failed} 件の問題`);
  process.exit(1);
}
console.log("ui-check: OK");
