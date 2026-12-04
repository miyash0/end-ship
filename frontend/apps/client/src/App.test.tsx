import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { App } from "./App";

const calls: { cmd: string; args?: Record<string, unknown> }[] = [];
let handlers: Record<string, (args?: Record<string, unknown>) => unknown> = {};

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(async (cmd: string, args?: Record<string, unknown>) => {
    calls.push({ cmd, args });
    const h = handlers[cmd];
    if (!h) throw new Error(`unexpected ${cmd}`);
    return h(args);
  }),
}));
const progressListeners: ((e: { payload: unknown }) => void)[] = [];
vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn(async (_: string, cb: (e: { payload: unknown }) => void) => {
    progressListeners.push(cb);
    return () => {};
  }),
}));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn(async () => null) }));

const target = { mc_version: "1.21.1", loader: "fabric", loader_version: "0.16.5" };
const row = (key: string, name: string) => ({
  key,
  gateway_id: key,
  custom_name: null as string | null,
  server_name: name,
  base_url: "https://gw.example.com/endship",
  target,
  local_revision: 3,
  counts: {
    required: { local: 20, explicit: 12, deps: 8 } as Record<string, number> | null,
    optional: { local: 3, explicit: 5, deps: 2 } as Record<string, number> | null,
    user_enabled: 2,
    user_total: 3,
    required_stale: false,
    optional_stale: false,
  },
});
const view = (id: string, title: string, state: Record<string, unknown>, extra = {}) => ({
  id,
  title,
  version: "1.0",
  mod_id: title.toLowerCase(),
  dependency: false,
  state,
  tags: [],
  comment: null,
  extra: 0,
  new: false,
  depends_on: [] as string[],
  used_by: [] as string[],
  ...extra,
});
const inspector = () => ({
  live: true,
  counts: row("survival", "x").counts,
  kept_bytes: 0,
  required: [view("modrinth:A", "Sodium", { state: "present" })],
  optional: [
    view("modrinth:X", "Xaero's Minimap", { state: "on" }, { depends_on: ["Fabric API"] }),
    view("modrinth:J", "JourneyMap", { state: "off" }),
  ],
  user: [view("mine.jar", "mine.jar", { state: "enabled" })],
});
const details = {
  gateway_id: "survival",
  base_url: "https://gw.example.com/endship",
  custom_name: null as string | null,
  server_name: "みんなのサバイバル",
  target,
  server_address: "mc.example.com:25565",
  live: true,
  local_revision: 3,
  remote: {
    enabled: true,
    disabled_message: null as string | null,
    revision: 4,
    gateway_version: "0.1.0",
    api_version: 1,
    min_client_version: "0.1.0",
  } as Record<string, unknown> | null,
  remote_error: null as string | null,
};
const jvmDiff = (to: string) =>
  to === "-Xmx4G -A"
    ? [
        { kind: "same", token: "-Xmx4G" },
        { kind: "same", token: "-A" },
      ]
    : [
        { kind: "removed", token: "-Xmx4G" },
        { kind: "added", token: to },
        { kind: "same", token: "-A" },
      ];
let jvmView = {
  recommended: "-Xmx4G -A",
  override_value: null as string | null,
  effective: "-Xmx4G -A",
  diff: jvmDiff("-Xmx4G -A"),
};
const plan = {
  download_count: 6,
  download_bytes: 18_400_000,
  delete_count: 1,
  total_bytes: 412_000_000,
  free_bytes: null,
  first_launch: false,
  new_optional: 0,
  files_changed: false,
};

function nth(name: string, i = 0): HTMLElement {
  const b = screen.getAllByRole("button", { name })[i];
  if (!b) throw new Error(`no ${name} button`);
  return b;
}
const play = (i = 0) => nth("起動", i);
const sync = (i = 0) => nth("同期", i);
const called = (cmd: string) => calls.filter((c) => c.cmd === cmd);

beforeEach(() => {
  calls.length = 0;
  jvmView = {
    recommended: "-Xmx4G -A",
    override_value: null,
    effective: "-Xmx4G -A",
    diff: jvmDiff("-Xmx4G -A"),
  };
  handlers = {
    update_available: () => null,
    get_locale: () => ({ setting: "auto", system: "ja" }),
    set_locale: (a) => ({ setting: a?.setting, system: "ja" }),
    list_gateways: () => [
      row("survival", "みんなのサバイバル"),
      row("creative", "建築クリエイティブ"),
    ],
    gateway_status: (a) =>
      a?.key === "creative"
        ? { kind: "disabled", count: 0, message: "MOD の入れ替え作業中です。日曜の夜に再開します" }
        : { kind: "changes", count: 6, message: null },
    optional_items: () => [
      {
        item_id: "modrinth:X",
        title: "Xaero's Minimap",
        tags: ["マップ"],
        comment: "ミニマップ",
        enabled: false,
        extra: 0,
        new: true,
      },
    ],
    set_optional: () => null,
    prepare_launch: () => plan,
    sync_gateway: () => ({
      conflicts: false,
      jvm_args_change: null,
      jvm_args_overridden: false,
    }),
    get_jvm_args: () => jvmView,
    set_jvm_args: (a) => {
      const v = a?.value as string | null;
      jvmView = {
        recommended: "-Xmx4G -A",
        override_value: v,
        effective: v ?? "-Xmx4G -A",
        diff: jvmDiff(v ?? "-Xmx4G -A"),
      };
      return jvmView;
    },
    launch: () => null,
    discard_plan: () => null,
    change_list: () => [{ kind: "updated", title: "Sodium", from: "0.5.11", to: "0.6.0" }],
    add_gateway: () => ({ key: "new", plain_http: false, token_fallback: false }),
    gateway_details: () => details,
    update_gateway: () => ({ plain_http: false }),
    remove_gateway: () => null,
    mod_inspector: () => inspector(),
    set_optional_state: () => "now",
    set_user_mod_disabled: () => null,
    remove_user_mod: () => null,
  };
});

async function ready() {
  render(<App />);
  await screen.findByText("みんなのサバイバル");
}

test("lists gateways with a status icon, not a text status", async () => {
  await ready();
  expect(await screen.findByRole("button", { name: "未反映の変更あり" })).toBeInTheDocument();
  expect(await screen.findByRole("button", { name: "配布の停止" })).toBeInTheDocument();
  expect(play(1)).toBeDisabled();
  expect(sync(1)).toBeDisabled();
});

test("a status note opens in a popover", async () => {
  await ready();
  const b = await screen.findByRole("button", { name: "未反映の変更あり" });
  expect(b).toHaveAttribute("aria-expanded", "false");
  fireEvent.click(b);
  expect(b).toHaveAttribute("aria-expanded", "true");
  expect(b).toHaveAccessibleDescription(/構成の変更 6 件/);
});

test("only the next step is filled, and it follows the status", async () => {
  handlers.gateway_status = (a) =>
    a?.key === "survival"
      ? { kind: "ready", count: 0, message: null }
      : { kind: "unauthorized", count: 0, message: null };
  await ready();
  await waitFor(() => expect(play(0)).toHaveClass("primary"));
  expect(sync(0)).not.toHaveClass("primary");
  expect(nth("接続の設定", 0)).not.toHaveClass("primary");
  await waitFor(() => expect(nth("接続の設定", 1)).toHaveClass("primary"));
  expect(play(1)).not.toHaveClass("primary");
});

test("a changed gateway fills the sync button", async () => {
  await ready();
  await waitFor(() => expect(sync(0)).toHaveClass("primary"));
  expect(play(0)).not.toHaveClass("primary");
});

test("play with nothing to apply launches the local setup at once", async () => {
  handlers.gateway_status = () => ({ kind: "ready", count: 0, message: null });
  await ready();
  await screen.findAllByRole("status");
  fireEvent.click(play(0));
  await waitFor(() => expect(called("launch").length).toBe(1));
  expect(called("launch")[0]?.args).toEqual({ key: "survival", sync: false });
  expect(called("prepare_launch").length).toBe(0);
  expect(screen.queryByRole("dialog")).toBeNull();
});

test("play waits for the status check, then asks when changes are pending", async () => {
  await ready();
  fireEvent.click(play(0));
  expect(await screen.findByRole("dialog", { name: "起動" })).toBeInTheDocument();
  expect(called("launch").length).toBe(0);
  expect(screen.getByRole("button", { name: "同期して起動" })).toHaveClass("primary");
  expect(screen.getByRole("button", { name: "このまま起動" })).not.toHaveClass("primary");
});

test("launch as is skips the sync", async () => {
  await ready();
  fireEvent.click(play(0));
  fireEvent.click(await screen.findByRole("button", { name: "このまま起動" }));
  await waitFor(() => expect(called("launch")[0]?.args).toEqual({ key: "survival", sync: false }));
  expect(called("sync_gateway").length).toBe(0);
});

test("sync and launch syncs first, then launches", async () => {
  await ready();
  fireEvent.click(play(0));
  fireEvent.click(await screen.findByRole("button", { name: "同期して起動" }));
  await waitFor(() => expect(called("launch").length).toBe(1));
  expect(called("sync_gateway").length).toBe(1);
  const order = calls.map((c) => c.cmd);
  expect(order.indexOf("sync_gateway")).toBeLessThan(order.indexOf("launch"));
});

test("sync with nothing to decide runs without a dialog", async () => {
  handlers.prepare_launch = () => ({ ...plan, download_count: 0, delete_count: 1 });
  await ready();
  fireEvent.click(sync(0));
  await waitFor(() => expect(called("sync_gateway").length).toBe(1));
  expect(screen.queryByRole("dialog")).toBeNull();
  expect(called("launch").length).toBe(0);
});

test("sync with downloads asks first, and shows what changes", async () => {
  await ready();
  fireEvent.click(sync(0));
  const d = await screen.findByRole("dialog", { name: "同期" });
  expect(await within(d).findByText("Sodium")).toBeInTheDocument();
  expect(within(d).getByText("0.5.11 → 0.6.0")).toBeInTheDocument();
  expect(within(d).getByText("6 個 · 17.5 MB")).toBeInTheDocument();
  expect(within(d).queryByRole("button", { name: "このまま起動" })).toBeNull();
  expect(called("sync_gateway").length).toBe(0);
  fireEvent.click(within(d).getByRole("button", { name: "同期" }));
  await waitFor(() => expect(called("sync_gateway").length).toBe(1));
  expect(called("launch").length).toBe(0);
});

test("new optional mods are chosen before the confirmation", async () => {
  handlers.prepare_launch = () => ({ ...plan, new_optional: 1 });
  await ready();
  fireEvent.click(sync(0));
  const d = await screen.findByRole("dialog", { name: "任意 MOD" });
  expect(within(d).getByText("新規")).toBeInTheDocument();
  fireEvent.click(within(d).getByRole("checkbox", { name: "使う: Xaero's Minimap" }));
  await waitFor(() =>
    expect(called("set_optional").some((c) => c.args?.enabled === true)).toBe(true),
  );
  fireEvent.click(within(d).getByRole("button", { name: "次へ" }));
  expect(await screen.findByRole("dialog", { name: "同期" })).toBeInTheDocument();
  expect(called("prepare_launch").length).toBe(2);
});

test("the first sync always asks", async () => {
  handlers.prepare_launch = () => ({ ...plan, download_count: 0, first_launch: true });
  handlers.optional_items = () => [];
  await ready();
  fireEvent.click(sync(0));
  const d = await screen.findByRole("dialog", { name: "同期" });
  expect(within(d).getByText(/Minecraft 本体と Java/)).toBeInTheDocument();
});

test("closing the confirmation discards the plan", async () => {
  await ready();
  fireEvent.click(sync(0));
  await screen.findByRole("dialog", { name: "同期" });
  fireEvent.click(screen.getByRole("button", { name: "閉じる" }));
  await waitFor(() => expect(called("discard_plan").length).toBe(1));
  expect(called("sync_gateway").length).toBe(0);
});

test("a running game is reported in a toast", async () => {
  handlers.prepare_launch = () => {
    throw "game_running";
  };
  await ready();
  fireEvent.click(sync(0));
  expect(await screen.findByRole("alert")).toHaveTextContent("ゲームが起動中です");
  expect(called("sync_gateway").length).toBe(0);
});

test("an unreachable gateway offers to launch as is when launching", async () => {
  handlers.prepare_launch = () => {
    throw "unreachable";
  };
  await ready();
  fireEvent.click(play(0));
  expect(await screen.findByText(/前回同期した状態で起動できます/)).toBeInTheDocument();
  fireEvent.click(screen.getByRole("button", { name: "このまま起動" }));
  await waitFor(() => expect(called("launch")[0]?.args?.sync).toBe(false));
});

test("an unreachable gateway is reported in a toast when syncing", async () => {
  handlers.prepare_launch = () => {
    throw "unreachable";
  };
  await ready();
  fireEvent.click(sync(0));
  expect(await screen.findByRole("alert")).toHaveTextContent("Gateway に接続できません");
});

test("an error toast follows the language", async () => {
  handlers.gateway_status = () => ({ kind: "ready", count: 0, message: null });
  handlers.launch = () => {
    throw "never_synced";
  };
  await ready();
  await screen.findAllByRole("status");
  fireEvent.click(play(0));
  expect(await screen.findByRole("alert")).toHaveTextContent("まだ一度も同期していない");
});

test("conflicting config files are chosen after the sync, then it launches", async () => {
  handlers.sync_gateway = () => ({ conflicts: true });
  handlers.conflicts = () => [
    {
      item_id: "custom:e1",
      path: "config/xaerominimap.txt",
      binary: false,
      mine_size: 10,
      theirs_size: 10,
      hunks: [
        { line: 12, mine: ["minimapSize:0"], theirs: ["minimapSize:2"], by: "gateway" },
        { line: 27, mine: ["zoomKey:c"], theirs: ["zoomKey:z"], by: "me" },
        { line: 40, mine: ["a:1"], theirs: ["a:2"], by: "both" },
      ],
    },
  ];
  handlers.resolve_conflict = () => null;
  await ready();
  fireEvent.click(play(0));
  fireEvent.click(await screen.findByRole("button", { name: "同期して起動" }));
  expect(
    await screen.findByRole("dialog", { name: "設定ファイルが更新されました" }),
  ).toBeInTheDocument();
  expect(called("launch").length).toBe(0);
  expect(screen.getAllByRole("radio", { name: "Gateway" })[0]).toBeChecked();
  expect(screen.getAllByRole("radio", { name: "自分" })[1]).toBeChecked();
  fireEvent.click(screen.getByRole("button", { name: "この内容で続ける" }));
  expect(called("resolve_conflict")[0]?.args?.resolution).toEqual({
    kind: "hunks",
    choices: ["theirs", "mine", "mine"],
  });
  await waitFor(() => expect(called("launch")[0]?.args).toEqual({ key: "survival", sync: false }));
});

test("a syncing row shows one progress line and blocks its buttons", async () => {
  handlers.sync_gateway = () => new Promise(() => {});
  await ready();
  fireEvent.click(sync(0));
  const dlg = await screen.findByRole("dialog", { name: "同期" });
  fireEvent.click(within(dlg).getByRole("button", { name: "同期" }));
  await waitFor(() => expect(called("sync_gateway").length).toBe(1));
  await act(async () => {
    for (const l of progressListeners)
      l({
        payload: {
          key: "survival",
          phase: "download",
          done: 4_000_000,
          total: 8_000_000,
          file: "a.jar",
          files_done: 1,
          files_total: 3,
        },
      });
  });
  const bar = await screen.findByRole("progressbar", { name: "ダウンロード" });
  expect(bar).toHaveAttribute("aria-valuenow", "50");
  expect(bar).toHaveAttribute("aria-valuetext", expect.stringContaining("1 / 3 件"));
  expect(nth("接続の設定", 0)).toBeDisabled();
  expect(nth("サーバの情報", 0)).not.toBeDisabled();
  expect(sync(0)).toBeDisabled();
  expect(play(0)).toBeDisabled();
});

test("adds a gateway with a connection code", async () => {
  await ready();
  fireEvent.click(nth("Gateway を追加", 0));
  fireEvent.change(screen.getByRole("textbox", { name: "接続コード" }), {
    target: { value: "endship://h/s?token=es_x&tls=1" },
  });
  fireEvent.click(screen.getByRole("button", { name: "追加" }));
  await waitFor(() =>
    expect(called("add_gateway")[0]?.args?.code).toBe("endship://h/s?token=es_x&tls=1"),
  );
});

test("an empty list shows a large plus", async () => {
  handlers.list_gateways = () => [];
  render(<App />);
  expect(await screen.findByText(/接続コードで Gateway を追加します/)).toBeInTheDocument();
  expect(screen.getAllByRole("button", { name: "Gateway を追加" }).length).toBe(2);
});

test("the top bar holds only the theme and the settings", async () => {
  await ready();
  expect(screen.queryByRole("combobox", { name: "言語" })).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: "設定" }));
  const d = await screen.findByRole("dialog", { name: "設定" });
  expect(within(d).getByRole("radio", { name: "自動（日本語）" })).toBeChecked();
  fireEvent.click(within(d).getByRole("radio", { name: "English" }));
  expect(await screen.findByRole("heading", { name: "Gateways" })).toBeInTheDocument();
  expect(called("set_locale")[0]?.args).toEqual({ setting: "en" });
  expect(document.documentElement.lang).toBe("en");
});

test("the motion setting is applied to the page", async () => {
  await ready();
  fireEvent.click(screen.getByRole("button", { name: "設定" }));
  const d = await screen.findByRole("dialog", { name: "設定" });
  fireEvent.click(within(d).getByRole("radio", { name: "オン" }));
  expect(document.documentElement.dataset.motion).toBe("reduce");
  fireEvent.click(within(d).getByRole("radio", { name: "自動" }));
  expect(document.documentElement.dataset.motion).toBeUndefined();
  localStorage.clear();
});

test("switches the color theme from the top right", async () => {
  await ready();
  const b = await screen.findByRole("button", { name: "カラーテーマ: 自動（システムの設定）" });
  fireEvent.click(b);
  expect(b).toHaveAccessibleName("カラーテーマ: ライト");
  expect(document.documentElement.dataset.theme).toBe("light");
  fireEvent.click(b);
  expect(document.documentElement.dataset.theme).toBe("dark");
  fireEvent.click(b);
  localStorage.clear();
});

test("shows the custom name, with the server name as a tooltip", async () => {
  handlers.list_gateways = () => [
    { ...row("survival", "みんなのサバイバル"), custom_name: "自分の名前" },
  ];
  render(<App />);
  expect(await screen.findByText("自分の名前")).toBeInTheDocument();
  expect(screen.getByText("Gateway が付けた名前: みんなのサバイバル")).toBeInTheDocument();
});

test("the list picks up a renamed server from the status check", async () => {
  handlers.gateway_status = (a) => ({
    kind: "ready",
    count: 0,
    message: null,
    server_name: a?.key === "survival" ? "新しい名前" : "建築クリエイティブ",
  });
  render(<App />);
  expect(await screen.findByText("新しい名前")).toBeInTheDocument();
  expect(screen.queryByText("みんなのサバイバル")).toBeNull();
});

test("the mod count is one number, with a mark for unapplied changes", async () => {
  handlers.gateway_status = (a) => ({
    kind: "ready",
    count: 0,
    message: null,
    server_name: a?.key === "survival" ? "みんなのサバイバル" : "建築クリエイティブ",
    required_stale: a?.key === "survival",
  });
  await ready();
  expect(screen.getByRole("columnheader", { name: "MOD" })).toBeInTheDocument();
  await waitFor(() =>
    expect(screen.getAllByRole("button", { name: "MOD を開く" })[0]).toHaveTextContent("25*"),
  );
  expect(screen.getAllByRole("button", { name: "MOD を開く" })[1]).toHaveTextContent(/^25$/);
});

test("never synced shows a dash", async () => {
  const r = row("survival", "みんなのサバイバル");
  handlers.list_gateways = () => [
    {
      ...r,
      counts: { ...r.counts, required: null, optional: null, user_enabled: 0, user_total: 0 },
    },
  ];
  handlers.gateway_status = () => ({ kind: "never_synced", count: 0, message: null });
  await ready();
  expect(screen.getByRole("button", { name: "MOD を開く" })).toHaveTextContent("—");
  await waitFor(() => expect(play(0)).toBeDisabled());
  expect(sync(0)).toHaveClass("primary");
});

async function openSettings(): Promise<HTMLElement> {
  await ready();
  fireEvent.click(nth("接続の設定", 0));
  return screen.findByRole("dialog", { name: /接続の設定/ });
}

test("edits the endpoint by URL or by parts", async () => {
  const d = await openSettings();
  const urlBox = within(d).getByRole("textbox", { name: "エンドポイント URL" });
  await waitFor(() => expect(urlBox).toHaveValue("https://gw.example.com/endship"));
  fireEvent.change(urlBox, { target: { value: "http://[::1]:8080/x" } });
  const host = within(d).getByRole("textbox", { name: "ホスト" });
  expect(host).toHaveValue("::1");
  expect(within(d).getByRole("radio", { name: "http" })).toBeChecked();
  fireEvent.change(within(d).getByRole("textbox", { name: "ポート" }), {
    target: { value: "9000" },
  });
  expect(urlBox).toHaveValue("http://[::1]:9000/x");
  fireEvent.change(urlBox, { target: { value: "nope" } });
  expect(within(d).getByText("エンドポイント URL を読み取れません")).toBeInTheDocument();
  expect(host).toHaveValue("::1");
});

test("saves after verification and offers to skip it on failure", async () => {
  let n = 0;
  handlers.update_gateway = () => {
    n++;
    if (n === 1) throw "unreachable";
    return { plain_http: false };
  };
  const d = await openSettings();
  await waitFor(() =>
    expect(within(d).getByRole("textbox", { name: "エンドポイント URL" })).toHaveValue(
      "https://gw.example.com/endship",
    ),
  );
  fireEvent.click(within(d).getByRole("button", { name: "接続を確認して保存" }));
  expect(await within(d).findByText(/この接続先に接続できません/)).toBeInTheDocument();
  fireEvent.click(within(d).getByRole("button", { name: "確認せずに保存" }));
  await waitFor(() => expect(n).toBe(2));
  expect(called("update_gateway").map((c) => c.args?.verify)).toEqual([true, false]);
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
});

test("settings shows the connection status", async () => {
  const saved = details.remote;
  details.remote = {
    ...(details.remote ?? {}),
    enabled: false,
    disabled_message: "作業中",
    revision: null,
  };
  try {
    const d = await openSettings();
    expect(await within(d).findByText("配布")).toBeInTheDocument();
    expect(within(d).getByText("無効: 作業中")).toBeInTheDocument();
    expect(within(d).getByText("survival")).toBeInTheDocument();
  } finally {
    details.remote = saved;
  }
});

test("settings says when the gateway cannot be reached", async () => {
  handlers.gateway_details = () => ({ ...details, remote: null, remote_error: "unauthorized" });
  const d = await openSettings();
  expect(await within(d).findByText(/token が無効/)).toBeInTheDocument();
});

test("removing a gateway asks in a confirmation dialog", async () => {
  const d = await openSettings();
  fireEvent.click(await within(d).findByRole("button", { name: "この Gateway を削除" }));
  const c = await screen.findByRole("dialog", { name: /を削除$/ });
  expect(within(c).getByRole("button", { name: "やめる" })).toHaveFocus();
  expect(called("remove_gateway").length).toBe(0);
  fireEvent.click(within(c).getByRole("button", { name: "削除" }));
  await waitFor(() => expect(called("remove_gateway")[0]?.args?.key).toBe("survival"));
});

test("parts that make an invalid URL cannot be saved", async () => {
  const d = await openSettings();
  await waitFor(() =>
    expect(within(d).getByRole("textbox", { name: "エンドポイント URL" })).toHaveValue(
      "https://gw.example.com/endship",
    ),
  );
  const save = within(d).getByRole("button", { name: "接続を確認して保存" });
  fireEvent.change(within(d).getByRole("textbox", { name: "ポート" }), {
    target: { value: "70000" },
  });
  expect(save).toBeDisabled();
  fireEvent.change(within(d).getByRole("textbox", { name: "ポート" }), { target: { value: "" } });
  expect(save).not.toBeDisabled();
});

test("server info shows the minecraft details and opens the folder", async () => {
  handlers.gateway_details = () => ({ ...details, live: false });
  handlers.open_folder = () => null;
  await ready();
  fireEvent.click(nth("サーバの情報", 0));
  const d = await screen.findByRole("dialog", { name: /サーバの情報/ });
  expect(await within(d).findByText("1.21.1")).toBeInTheDocument();
  expect(within(d).getByText("Fabric 0.16.5")).toBeInTheDocument();
  expect(within(d).getByText("mc.example.com:25565")).toBeInTheDocument();
  expect(within(d).getAllByText(/前回同期時/).length).toBeGreaterThan(0);
  fireEvent.click(within(d).getByRole("button", { name: "インスタンスのフォルダを開く" }));
  await waitFor(() =>
    expect(called("open_folder")[0]?.args).toEqual({ key: "survival", user: false }),
  );
});

async function openMods(): Promise<HTMLElement> {
  await ready();
  fireEvent.click(nth("MOD を開く", 0));
  return screen.findByRole("dialog", { name: /MOD ─/ });
}

test("the mod dialog is one list divided into sections", async () => {
  const d = await openMods();
  expect(within(d).queryByRole("tab")).toBeNull();
  await within(d).findByText("Sodium");
  const heads = [...d.querySelectorAll(".sect-title")].map((h) => h.textContent);
  expect(heads).toEqual(["任意", "ユーザ", "必須"]);
  expect(within(d).getByText("Xaero's Minimap")).toBeInTheDocument();
  expect(within(d).getByText("Sodium")).toBeInTheDocument();
  expect(within(d).getByText("mine.jar")).toBeInTheDocument();
});

test("disables an optional mod, with an undo in the toast", async () => {
  const d = await openMods();
  const xrow = (await within(d).findByText("Xaero's Minimap")).closest("tr") as HTMLElement;
  fireEvent.click(within(xrow).getByRole("button", { name: "無効化" }));
  await waitFor(() =>
    expect(called("set_optional_state")[0]?.args).toMatchObject({
      itemId: "modrinth:X",
      state: "kept",
    }),
  );
  fireEvent.click(await screen.findByRole("button", { name: "元に戻す" }));
  await waitFor(() => expect(called("set_optional_state")[1]?.args).toMatchObject({ state: "on" }));
});

test("install shows it is reserved", async () => {
  let reserved = false;
  handlers.set_optional_state = () => {
    reserved = true;
    return "reserved";
  };
  handlers.mod_inspector = () => {
    const v = inspector();
    if (reserved) v.optional[1] = view("modrinth:J", "JourneyMap", { state: "pending" });
    return v;
  };
  const d = await openMods();
  fireEvent.click(await within(d).findByRole("button", { name: "インストール" }));
  expect(await within(d).findByText("次の同期で入る")).toBeInTheDocument();
});

test("a new optional mod has a capsule", async () => {
  handlers.mod_inspector = () => {
    const v = inspector();
    v.optional[1] = view("modrinth:J", "JourneyMap", { state: "off" }, { new: true });
    return v;
  };
  const d = await openMods();
  expect(await within(d).findByText("新規")).toBeInTheDocument();
});

test("shows dependencies when a row is opened", async () => {
  const d = await openMods();
  fireEvent.click(await within(d).findByRole("button", { name: "Xaero's Minimap の詳細" }));
  expect(within(d).getByText(/依存先/)).toBeInTheDocument();
  expect(within(d).getByText(/Fabric API/)).toBeInTheDocument();
});

test("removing a user mod asks first; disabling it does not", async () => {
  const d = await openMods();
  const row = (await within(d).findByText("mine.jar")).closest("tr") as HTMLElement;
  fireEvent.click(within(row).getByRole("button", { name: "無効化" }));
  await waitFor(() =>
    expect(called("set_user_mod_disabled")[0]?.args).toMatchObject({
      file: "mine.jar",
      disabled: true,
    }),
  );
  fireEvent.click(within(row).getByRole("button", { name: "削除" }));
  const c = await screen.findByRole("dialog", { name: "mine.jar を削除" });
  expect(called("remove_user_mod").length).toBe(0);
  fireEvent.click(within(c).getByRole("button", { name: "削除" }));
  await waitFor(() => expect(called("remove_user_mod")[0]?.args?.file).toBe("mine.jar"));
});

test("game running is reported in the mod dialog", async () => {
  handlers.set_optional_state = () => {
    throw "game_running";
  };
  const d = await openMods();
  const xrow = (await within(d).findByText("Xaero's Minimap")).closest("tr") as HTMLElement;
  fireEvent.click(within(xrow).getByRole("button", { name: "無効化" }));
  expect(await within(d).findByText(/ゲームが起動中です/)).toBeInTheDocument();
});

test("dependency rows are folded until asked for", async () => {
  handlers.mod_inspector = () => {
    const v = inspector();
    v.optional.push(
      view(
        "modrinth:Y",
        "Fabric API",
        { state: "on" },
        { dependency: true, used_by: ["Xaero's Minimap"] },
      ),
    );
    return v;
  };
  const d = await openMods();
  await within(d).findByText("Xaero's Minimap");
  expect(within(d).queryByText("Fabric API")).toBeNull();
  const fold = within(d).getByRole("button", { name: "依存 1 個を表示" });
  expect(fold).toHaveTextContent(/^\+1$/);
  fireEvent.click(fold);
  expect(within(d).getByText("Fabric API")).toBeInTheDocument();
  expect(within(d).getByRole("button", { name: "依存を折りたたむ" })).toHaveTextContent(/^−1$/);
});

test("the Java arguments start from the recommendation without a reset button", async () => {
  const d = await openSettings();
  const box = (await within(d).findByRole("textbox", {
    name: "Java の引数",
  })) as HTMLTextAreaElement;
  await waitFor(() => expect(box.value).toBe("-Xmx4G -A"));
  expect(within(d).getByText("推奨")).toBeInTheDocument();
  expect(within(d).queryByRole("button", { name: "推奨に戻す" })).toBeNull();
  expect(within(d).getByRole("button", { name: "Java の引数を保存" })).toBeDisabled();
});

test("saving the Java arguments overrides them and shows the difference", async () => {
  const d = await openSettings();
  const box = await within(d).findByRole("textbox", { name: "Java の引数" });
  await waitFor(() => expect(box).toHaveValue("-Xmx4G -A"));
  fireEvent.change(box, { target: { value: "-Xmx6G -A" } });
  fireEvent.click(within(d).getByRole("button", { name: "Java の引数を保存" }));
  await waitFor(() =>
    expect(called("set_jvm_args")[0]?.args).toMatchObject({ key: "survival", value: "-Xmx6G -A" }),
  );
  expect(await within(d).findByText("追加: -Xmx6G -A")).toBeInTheDocument();
  expect(within(d).getByText("削除: -Xmx4G")).toBeInTheDocument();
  fireEvent.click(await within(d).findByRole("button", { name: "推奨に戻す" }));
  await waitFor(() => expect(called("set_jvm_args")[1]?.args).toMatchObject({ value: null }));
  await waitFor(() => expect(within(d).queryByRole("button", { name: "推奨に戻す" })).toBeNull());
});

test("an empty override is saved as an empty string", async () => {
  const d = await openSettings();
  const box = await within(d).findByRole("textbox", { name: "Java の引数" });
  await waitFor(() => expect(box).toHaveValue("-Xmx4G -A"));
  fireEvent.change(box, { target: { value: "" } });
  fireEvent.click(within(d).getByRole("button", { name: "Java の引数を保存" }));
  await waitFor(() => expect(called("set_jvm_args")[0]?.args).toMatchObject({ value: "" }));
});

test("a sync reports an updated recommendation, noting an override", async () => {
  handlers.sync_gateway = () => ({
    conflicts: false,
    jvm_args_change: {
      diff: [
        { kind: "removed", token: "-Xmx4G" },
        { kind: "added", token: "-Xmx6G" },
      ],
    },
    jvm_args_overridden: true,
  });
  handlers.prepare_launch = () => ({ ...plan, download_count: 0, delete_count: 1 });
  await ready();
  fireEvent.click(sync(0));
  expect(await screen.findByText(/Java の引数の推奨が更新されました/)).toBeInTheDocument();
  expect(screen.getByText(/-Xmx6G/)).toBeInTheDocument();
  expect(screen.getByText(/上書きしているため/)).toBeInTheDocument();
});
