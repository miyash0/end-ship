import type { Item, Target } from "@end-ship/api-types";
import { ApiError } from "./api";

const loaderNames: Record<string, string> = {
  fabric: "Fabric",
  quilt: "Quilt",
  forge: "Forge",
  neoforge: "NeoForge",
};

export function targetText(t: Target): string {
  return `${t.mc_version} · ${loaderNames[t.loader] ?? t.loader} ${t.loader_version}`;
}

export function loaderName(l: string): string {
  return loaderNames[l] ?? l;
}

export function onServer(i: Item): boolean {
  return i.kind === "mod" && i.mod?.env.server !== "unsupported";
}

export function onClient(i: Item): boolean {
  return (i.mod?.env.client ?? "required") !== "unsupported";
}

export function size(n: number): string {
  return n < 1024
    ? `${n} B`
    : n < 1048576
      ? `${Math.round(n / 1024)} KB`
      : `${(n / 1048576).toFixed(1)} MB`;
}

/** 公開 URL が未設定か、このマシンの中だけのアドレスか */
export function isLocalUrl(url: string | null | undefined): boolean {
  if (!url?.trim()) return true;
  try {
    const host = new URL(url.includes("://") ? url : `https://${url}`).hostname;
    return (
      host === "localhost" ||
      host.endsWith(".localhost") ||
      host === "0.0.0.0" ||
      host === "[::]" ||
      host === "[::1]" ||
      /^127\./.test(host)
    );
  } catch {
    return false;
  }
}

/** エラーを、何が起きたかと直し方の文にする。コードは訳し、内部の英語の文は出さない */
type T = (k: string, o?: Record<string, unknown>) => string;

export function errorText(t: T, e: unknown): string {
  if (e instanceof ApiError) {
    if (e.status === 401) return t("common.loginExpired");
    const known = t(`errors.${e.code}`, { defaultValue: "" });
    return known || t("errors.unknown", { message: e.message });
  }
  if (e instanceof TypeError) return t("errors.network");
  return t("errors.unknown", { message: e instanceof Error ? e.message : String(e) });
}
