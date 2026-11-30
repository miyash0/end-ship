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
  return e instanceof Error ? e.message : String(e);
}
