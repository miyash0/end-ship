import type { Language, Locale } from "@end-ship/i18n";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

export type LocaleState = { setting: Locale; system: Language };
export type Target = { mc_version: string; loader: string; loader_version: string };
export type GatewayRow = {
  key: string;
  gateway_id: string;
  /** 利用者が付けた名前（無ければ server_name を表示する） */
  custom_name: string | null;
  /** Gateway が付けた名前 */
  server_name: string;
  base_url: string;
  target: Target;
  local_revision: number;
  counts: ModCounts;
};
export type Count = { local: number; explicit: number; deps: number };
export type ModCounts = {
  /** null = 一度も同期していない */
  required: Count | null;
  optional: Count | null;
  user_enabled: number;
  user_total: number;
  required_stale: boolean;
  optional_stale: boolean;
};
export type ModState =
  | { state: "present" | "pending" | "on" | "kept" | "off" }
  | { state: "kept_because_used"; detail: string[] }
  | { state: "enabled" | "user_disabled" }
  | { state: "auto_disabled"; detail: string }
  | { state: "forced"; detail: string };
export type ModView = {
  /** item_id。ユーザ MOD はファイル名 */
  id: string;
  title: string;
  version: string | null;
  mod_id: string | null;
  dependency: boolean;
  state: ModState;
  tags: string[];
  comment: string | null;
  extra: number;
  /** 前回の同期のあとに Gateway の構成へ加わった任意 MOD */
  new: boolean;
  depends_on: string[];
  used_by: string[];
};
export type Inspector = {
  /** false なら前回同期時の構成 */
  live: boolean;
  counts: ModCounts;
  kept_bytes: number;
  required: ModView[];
  optional: ModView[];
  user: ModView[];
};
export type OptionalState = "on" | "kept" | "off";
export type RemoteDetails = {
  enabled: boolean;
  disabled_message: string | null;
  revision: number | null;
  gateway_version: string;
  api_version: number;
  min_client_version: string;
};
export type GatewayDetails = {
  gateway_id: string;
  base_url: string;
  custom_name: string | null;
  server_name: string;
  target: Target;
  server_address: string | null;
  /** target / server_address が Gateway から取れた値か（false なら前回同期時の値） */
  live: boolean;
  local_revision: number;
  remote: RemoteDetails | null;
  remote_error: string | null;
};
export type Status = {
  kind: string;
  count: number;
  message: string | null;
  /** 確認のときに Gateway から受け取り直した表示名 */
  server_name?: string;
  /** Gateway の最新の構成で必須 MOD が変わっている */
  required_stale?: boolean;
  /** 最新の構成で任意 MOD が変わっている、またはインストールの予約が残っている */
  optional_stale?: boolean;
};
export type ChangeEntry = {
  kind: "added" | "updated" | "removed";
  title: string;
  from: string | null;
  to: string | null;
};
export type OptionalItem = {
  item_id: string;
  title: string;
  tags: string[];
  comment: string | null;
  enabled: boolean;
  extra: number;
  /** 前回の同期のあとに加わった */
  new: boolean;
};
export type Plan = {
  download_count: number;
  download_bytes: number;
  delete_count: number;
  total_bytes: number;
  free_bytes: number | null;
  first_launch: boolean;
  /** 前回の同期のあとに加わった任意 MOD の数 */
  new_optional: number;
  /** 配布ファイルを置く・上書きする・差分が出るものがある */
  files_changed: boolean;
};
export type Side = "mine" | "theirs";
export type Hunk = {
  line: number;
  mine: string[];
  theirs: string[];
  by: "gateway" | "me" | "both";
};
export type Conflict = {
  item_id: string;
  path: string;
  binary: boolean;
  hunks: Hunk[];
  mine_size: number;
  theirs_size: number;
};
export type Resolution = { kind: "hunks"; choices: Side[] } | { kind: "all"; choices: Side };
export type ProgressEvent = {
  key: string;
  phase: string;
  done: number;
  total: number;
  file: string | null;
  /** 取り終えたファイルの数と、取るファイルの数 */
  files_done: number;
  files_total: number;
};
export type Edit = { kind: "same" | "removed" | "added"; token: string };
export type JvmArgsView = {
  recommended: string;
  /** null は上書きしていない。"" は引数を何も渡さない */
  override_value: string | null;
  effective: string;
  diff: Edit[];
};
export type SyncOut = {
  conflicts: boolean;
  /** Java の引数の推奨が前回の同期から変わった */
  jvm_args_change: { diff: Edit[] } | null;
  /** 上書きしているため、推奨の更新は反映していない */
  jvm_args_overridden: boolean;
};

export const api = {
  list: () => invoke<GatewayRow[]>("list_gateways"),
  /** 表示の言語の設定（CLI と共有する）と、auto のときに使う言語 */
  getLocale: () => invoke<LocaleState>("get_locale"),
  setLocale: (setting: Locale) => invoke<LocaleState>("set_locale", { setting }),
  updateAvailable: () => invoke<{ version: string; url: string } | null>("update_available"),
  status: (key: string) => invoke<Status>("gateway_status", { key }),
  add: (a: { code?: string; url?: string; id?: string; token?: string }) =>
    invoke<{ key: string; plain_http: boolean; token_fallback: boolean }>("add_gateway", a),
  remove: (key: string) => invoke<void>("remove_gateway", { key }),
  details: (key: string) => invoke<GatewayDetails>("gateway_details", { key }),
  update: (key: string, url: string, name: string, token: string | null, verify: boolean) =>
    invoke<{ plain_http: boolean }>("update_gateway", { key, url, name, token, verify }),
  changes: (key: string) => invoke<ChangeEntry[]>("change_list", { key }),
  optional: (key: string) => invoke<OptionalItem[]>("optional_items", { key }),
  setOptional: (key: string, itemId: string, enabled: boolean) =>
    invoke<void>("set_optional", { key, itemId, enabled }),
  prepare: (key: string) => invoke<Plan>("prepare_launch", { key }),
  /** 確認した計画で同期だけを行う（起動しない） */
  syncGateway: (key: string) => invoke<SyncOut>("sync_gateway", { key }),
  /** 手元の構成（sync = false）で起動する */
  launch: (key: string, sync: boolean) => invoke<void>("launch", { key, sync }),
  discardPlan: (key: string) => invoke<void>("discard_plan", { key }),
  conflicts: (key: string) => invoke<Conflict[]>("conflicts", { key }),
  resolve: (key: string, itemId: string, resolution: Resolution) =>
    invoke<void>("resolve_conflict", { key, itemId, resolution }),
  inspector: (key: string) => invoke<Inspector>("mod_inspector", { key }),
  setOptionalState: (key: string, itemId: string, state: OptionalState) =>
    invoke<"now" | "reserved" | "recorded">("set_optional_state", { key, itemId, state }),
  setUserModDisabled: (key: string, file: string, disabled: boolean) =>
    invoke<void>("set_user_mod_disabled", { key, file, disabled }),
  addUserMod: (key: string, path: string) => invoke<string>("add_user_mod", { key, path }),
  removeUserMod: (key: string, file: string) => invoke<void>("remove_user_mod", { key, file }),
  forceUserMod: (key: string, file: string, on: boolean) =>
    invoke<void>("force_user_mod", { key, file, on }),
  jvmArgs: (key: string) => invoke<JvmArgsView>("get_jvm_args", { key }),
  /** 上書きを保存する（null で外す） */
  setJvmArgs: (key: string, value: string | null) =>
    invoke<JvmArgsView>("set_jvm_args", { key, value }),
  openFolder: (key: string, user: boolean) => invoke<void>("open_folder", { key, user }),
  onProgress: (f: (e: ProgressEvent) => void) =>
    listen<ProgressEvent>("sync-progress", (e) => f(e.payload)),
};

export function bytes(n: number): string {
  const units = ["B", "KB", "MB", "GB"];
  let v = n;
  let u = 0;
  while (v >= 1024 && u < units.length - 1) {
    v /= 1024;
    u++;
  }
  return u === 0 ? `${n} B` : `${v.toFixed(1)} ${units[u]}`;
}

const loaders: Record<string, string> = {
  fabric: "Fabric",
  quilt: "Quilt",
  forge: "Forge",
  neoforge: "NeoForge",
};
export function loaderText(t: Target): string {
  return `${loaders[t.loader] ?? t.loader} ${t.loader_version}`;
}
export function targetText(t: Target): string {
  return `${t.mc_version} · ${loaderText(t)}`;
}

/** 一覧の数（null は一度も同期していない） */
export function countText(c: Count | null): string {
  return c ? `${c.local} / ${c.explicit} (+${c.deps})` : "—";
}

/** 表示する名前（利用者が付けた名前を優先する） */
export function displayName(r: { custom_name: string | null; server_name: string }): string {
  return r.custom_name ?? r.server_name;
}

/** Rust 側のエラー文字列（"disabled:<msg>" など）を種類とメッセージに分ける */
export function parseError(e: unknown): { kind: string; message: string } {
  const s = String(e);
  const i = s.indexOf(":");
  const known = ["disabled", "too_old"];
  if (i > 0 && known.includes(s.slice(0, i)))
    return { kind: s.slice(0, i), message: s.slice(i + 1) };
  return { kind: s, message: s };
}

/** 同期の確認を出すべきか（ui の「判断が要るとき」）。任意 MOD の選択が要るかは別に決める */
export function needsConfirmation(plan: Plan): boolean {
  return (
    plan.first_launch ||
    plan.new_optional > 0 ||
    plan.download_count > 0 ||
    plan.files_changed ||
    (plan.free_bytes !== null && plan.free_bytes < plan.download_bytes)
  );
}

const knownErrors = [
  "game_running",
  "never_synced",
  "unauthorized",
  "disabled",
  "too_old",
  "busy",
  "unreachable",
  "no_plan",
];

/** エラーを利用者向けの文にする（t は client の名前空間） */
export function errorMessage(
  t: (k: string, o?: Record<string, unknown>) => string,
  e: unknown,
): string {
  const { kind, message } = parseError(e);
  return knownErrors.includes(kind)
    ? t(`errors.${kind}`, { message, min: message })
    : t("errors.generic", { message });
}

/** Rust 側のエラー文字列（"too_old:0.2.0" など）を、接続先の確認結果の文にする */
export function connectionError(
  t: (k: string, o?: Record<string, unknown>) => string,
  e: unknown,
): string {
  const s = String(e);
  const i = s.indexOf(":");
  const kind = i > 0 ? s.slice(0, i) : s;
  const detail = i > 0 ? s.slice(i + 1) : s;
  const known = [
    "unreachable",
    "unauthorized",
    "too_old",
    "gateway_id_mismatch",
    "invalid_url",
    "disabled",
  ];
  return known.includes(kind)
    ? t(`settings.errors.${kind}`, { detail })
    : t("settings.errors.generic", { detail: s });
}
