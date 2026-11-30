import type { Item, Target } from "@end-ship/api-types";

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

export function errorText(e: unknown): string {
  // ログインしていない（gui の URL を使っていない）ときは、手順を案内する
  if (e instanceof Error && "status" in e && (e as { status: number }).status === 401) {
    return "ログインしていません。`end-ship-gateway gui` で表示される URL から開いてください。";
  }
  return e instanceof Error ? e.message : String(e);
}
