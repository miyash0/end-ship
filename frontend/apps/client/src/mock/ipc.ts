import { emit } from "@tauri-apps/api/event";
import { mockIPC } from "@tauri-apps/api/mocks";
import type {
  ChangeEntry,
  Conflict,
  Edit,
  GatewayDetails,
  GatewayRow,
  Inspector,
  LocaleState,
  ModView,
  OptionalItem,
  Plan,
  Status,
} from "../api";

function diffTokens(from: string, to: string): Edit[] {
  const a = from.split(/\s+/).filter(Boolean);
  const b = to.split(/\s+/).filter(Boolean);
  return [
    ...a.filter((x) => !b.includes(x)).map((token) => ({ kind: "removed" as const, token })),
    ...b.map((token) => ({
      kind: a.includes(token) ? ("same" as const) : ("added" as const),
      token,
    })),
  ];
}

/** ブラウザで開いた開発用の画面に、Tauri のコマンドの代わりに架空のデータを返す */
export function installMockIPC() {
  const rows = new Map<string, GatewayRow>(
    [
      row("survival", "Survival", { required: [24, 15, 9], optional: [3, 6, 2] }),
      row("creative", "Creative", { required: [12, 10, 2], optional: [0, 2, 0] }),
      row("event", "Event Server", { required: [8, 8, 0], optional: null }),
      row("fresh", "New World", null),
      row("locked", "Locked Server", { required: [8, 8, 0], optional: null }),
      row("old", "Old Gateway", { required: [8, 8, 0], optional: null }),
      row("offline", "Offline Server", { required: [8, 8, 0], optional: null }),
    ].map((r) => [r.key, r]),
  );
  const statuses: Record<string, Status> = {
    survival: { kind: "ready", count: 0, message: null },
    creative: { kind: "changes", count: 3, message: null, required_stale: true },
    event: { kind: "disabled", count: 0, message: "メンテナンス中です" },
    fresh: { kind: "never_synced", count: 0, message: null },
    locked: { kind: "unauthorized", count: 0, message: null },
    old: { kind: "too_old", count: 0, message: "0.3.0" },
    offline: { kind: "unreachable", count: 0, message: "接続がタイムアウトしました" },
  };
  let locale: LocaleState = { setting: "auto", system: "ja" };
  const optional = new Map<string, boolean>(optionalItems.map((o) => [o.item_id, o.enabled]));

  const jvmRecommended = "-Xms2G -Xmx4G -XX:+UseG1GC";
  const jvmOverride = new Map<string, string | null>();
  const jvmView = (key: string) => {
    const o = jvmOverride.get(key) ?? null;
    const effective = o ?? jvmRecommended;
    return {
      recommended: jvmRecommended,
      override_value: o,
      effective,
      diff: diffTokens(jvmRecommended, effective),
    };
  };

  const get = (args: Record<string, unknown> | undefined) => {
    const r = rows.get(String(args?.key));
    if (!r) throw new Error(`unknown gateway ${String(args?.key)}`);
    return r;
  };

  const handlers: Record<string, (args?: Record<string, unknown>) => unknown> = {
    list_gateways: () => [...rows.values()],
    get_locale: () => locale,
    set_locale: (a) => {
      locale = { ...locale, setting: a?.setting as LocaleState["setting"] };
      return locale;
    },
    update_available: () => ({ version: "9.9.9", url: "https://example.com/releases" }),
    gateway_status: (a) => statuses[get(a).key],
    add_gateway: (a) => {
      const key = `added-${rows.size}`;
      rows.set(key, { ...row(key, String(a?.name ?? "Added"), null), base_url: String(a?.url) });
      statuses[key] = { kind: "never_synced", count: 0, message: null };
      return { key, plain_http: false, token_fallback: false };
    },
    remove_gateway: (a) => {
      rows.delete(get(a).key);
    },
    gateway_details: (a) => details(get(a)),
    get_jvm_args: (a) => jvmView(get(a).key),
    set_jvm_args: (a) => {
      jvmOverride.set(get(a).key, (a?.value as string | null) ?? null);
      return jvmView(get(a).key);
    },
    update_gateway: (a) => {
      const r = get(a);
      rows.set(r.key, { ...r, base_url: String(a?.url), custom_name: (a?.name as string) || null });
      return { plain_http: String(a?.url).startsWith("http://") };
    },
    change_list: () => changes,
    optional_items: () =>
      optionalItems.map((o) => ({ ...o, enabled: optional.get(o.item_id) ?? o.enabled })),
    set_optional: (a) => {
      optional.set(String(a?.itemId), Boolean(a?.enabled));
    },
    prepare_launch: () => plan,
    sync_gateway: async (a) => {
      const key = get(a).key;
      const total = 84_000_000;
      const files = 12;
      for (let f = 0; f < files; f++) {
        for (const part of [0.3, 0.7, 1]) {
          const done = Math.round(((f + part) / files) * total);
          await emit("sync-progress", {
            key,
            phase: "download",
            done,
            total,
            file: `mod-${f}.jar`,
            files_done: f,
            files_total: files,
          });
          await sleep(120);
        }
      }
      await emit("sync-progress", {
        key,
        phase: "assemble",
        done: 0,
        total: 0,
        file: null,
        files_done: 0,
        files_total: 0,
      });
      await sleep(600);
      statuses[key] = { kind: "ready", count: 0, message: null };
      return { conflicts: false, jvm_args_change: null, jvm_args_overridden: false };
    },
    launch: async (a) => {
      const key = get(a).key;
      await emit("sync-progress", {
        key,
        phase: "launching",
        done: 0,
        total: 0,
        file: null,
        files_done: 0,
        files_total: 0,
      });
      await sleep(1500);
    },
    discard_plan: () => undefined,
    conflicts: () => conflicts,
    resolve_conflict: () => undefined,
    mod_inspector: (a) => inspector(get(a)),
    set_optional_state: () => "now",
    set_user_mod_disabled: () => undefined,
    add_user_mod: (a) => String(a?.path).split("/").pop(),
    remove_user_mod: () => undefined,
    force_user_mod: () => undefined,
    open_folder: () => undefined,
  };

  mockIPC(
    (cmd, args) => {
      const h = handlers[cmd];
      if (!h) throw new Error(`mockIPC: unhandled command ${cmd}`);
      return h(args as Record<string, unknown> | undefined);
    },
    { shouldMockEvents: true },
  );
}

const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));

const target = { mc_version: "1.21.1", loader: "fabric", loader_version: "0.16.14" };

type Triple = [local: number, explicit: number, deps: number];
function row(
  key: string,
  name: string,
  counts: { required: Triple; optional: Triple | null } | null,
): GatewayRow {
  const c = (t: Triple | null | undefined) =>
    t ? { local: t[0], explicit: t[1], deps: t[2] } : null;
  return {
    key,
    gateway_id: `gw-${key}`,
    custom_name: null,
    server_name: name,
    base_url: `https://gateway.example.com/${key}`,
    target,
    local_revision: counts ? 4 : 0,
    counts: {
      required: c(counts?.required),
      optional: c(counts?.optional),
      user_enabled: counts ? 2 : 0,
      user_total: counts ? 3 : 0,
      required_stale: false,
      optional_stale: false,
    },
  };
}

function details(r: GatewayRow): GatewayDetails {
  return {
    gateway_id: r.gateway_id,
    base_url: r.base_url,
    custom_name: r.custom_name,
    server_name: r.server_name,
    target: r.target,
    server_address: "wss://mc.example.com/",
    live: true,
    local_revision: r.local_revision,
    remote: {
      enabled: r.key !== "event",
      disabled_message: r.key === "event" ? "メンテナンス中です" : null,
      revision: 5,
      gateway_version: "0.1.2",
      api_version: 1,
      min_client_version: "0.1.0",
    },
    remote_error: null,
  };
}

const changes: ChangeEntry[] = [
  { kind: "added", title: "Create", from: null, to: "0.5.1" },
  { kind: "updated", title: "Sodium", from: "0.5.8", to: "0.6.0" },
  { kind: "removed", title: "OptiFabric", from: "1.14.3", to: null },
];

const optionalItems: OptionalItem[] = [
  {
    item_id: "jei",
    title: "Just Enough Items",
    tags: ["UI"],
    comment: null,
    enabled: true,
    extra: 0,
    new: false,
  },
  {
    item_id: "xaero",
    title: "Xaero's Minimap",
    tags: ["UI", "Map"],
    comment: "サーバでも使える",
    enabled: false,
    extra: 1,
    new: true,
  },
  {
    item_id: "shaders",
    title: "Iris Shaders",
    tags: ["Graphics"],
    comment: null,
    enabled: true,
    extra: 1,
    new: false,
  },
];

const plan: Plan = {
  download_count: 12,
  download_bytes: 84_000_000,
  delete_count: 2,
  total_bytes: 512_000_000,
  free_bytes: 120_000_000_000,
  first_launch: false,
  new_optional: 0,
  files_changed: false,
};

const conflicts: Conflict[] = [
  {
    item_id: "options",
    path: "config/sodium-options.json",
    binary: false,
    hunks: [
      { line: 3, mine: ['  "quality": "fast",'], theirs: ['  "quality": "fancy",'], by: "both" },
    ],
    mine_size: 412,
    theirs_size: 414,
  },
];

function mod(
  id: string,
  title: string,
  state: ModView["state"],
  extra: Partial<ModView> = {},
): ModView {
  return {
    id,
    title,
    version: "1.0.0",
    mod_id: id,
    dependency: false,
    state,
    tags: [],
    comment: null,
    extra: 0,
    new: false,
    depends_on: [],
    used_by: [],
    ...extra,
  };
}

function inspector(r: GatewayRow): Inspector {
  return {
    live: true,
    counts: r.counts,
    kept_bytes: 3_400_000,
    required: [
      mod(
        "fabric-api",
        "Fabric API",
        { state: "present" },
        { dependency: true, used_by: ["sodium"] },
      ),
      mod("sodium", "Sodium", { state: "present" }, { depends_on: ["fabric-api"] }),
      mod("create", "Create", { state: "pending" }),
    ],
    optional: [
      mod("jei", "Just Enough Items", { state: "on" }, { tags: ["UI"] }),
      mod("xaero", "Xaero's Minimap", { state: "off" }, { tags: ["UI", "Map"] }),
      mod("iris", "Iris Shaders", { state: "kept_because_used", detail: ["Sodium"] }),
    ],
    user: [
      mod("zoomify.jar", "Zoomify", { state: "enabled" }),
      mod("old.jar", "Old Mod", { state: "auto_disabled", detail: "Minecraft 1.20.1 用" }),
      mod("debug.jar", "Debug Tools", { state: "user_disabled" }),
    ],
  };
}
