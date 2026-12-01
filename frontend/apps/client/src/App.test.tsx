import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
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
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(async () => () => {}) }));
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
const plan = {
  download_count: 6,
  download_bytes: 18_400_000,
  delete_count: 1,
  total_bytes: 412_000_000,
  free_bytes: null,
  first_launch: false,
};

function plays(): HTMLElement[] {
  return screen.getAllByRole("button", { name: "起動" });
}
function firstPlay(): HTMLElement {
  const b = plays()[0];
  if (!b) throw new Error("no play button");
  return b;
}
function lastPlay(): HTMLElement {
  const b = plays().at(-1);
  if (!b) throw new Error("no play button");
  return b;
}

beforeEach(() => {
  calls.length = 0;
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
      },
    ],
    set_optional: () => null,
    prepare_launch: () => plan,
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

test("lists gateways with their state", async () => {
  render(<App />);
  expect(await screen.findByText("みんなのサバイバル")).toBeInTheDocument();
  expect(await screen.findByRole("button", { name: "構成の変更 6 件" })).toBeInTheDocument();
  const disabled = await screen.findByText(/無効 · MOD の入れ替え作業中です/);
  expect(disabled).toHaveAttribute(
    "title",
    "無効 · MOD の入れ替え作業中です。日曜の夜に再開します",
  );
  expect(disabled).toHaveClass("msg");
  const plays = screen.getAllByRole("button", { name: "起動" });
  expect(plays[1]).toBeDisabled();
});

test("play goes through optional mods and the confirmation", async () => {
  render(<App />);
  await screen.findByText("みんなのサバイバル");
  fireEvent.click(firstPlay());
  const box = await screen.findByRole("checkbox", { name: "使う: Xaero's Minimap" });
  fireEvent.click(box);
  await waitFor(() =>
    expect(calls.some((c) => c.cmd === "set_optional" && c.args?.enabled === true)).toBe(true),
  );
  fireEvent.click(screen.getByRole("button", { name: "次へ" }));
  expect(await screen.findByRole("dialog", { name: "この内容で起動します" })).toBeInTheDocument();
  expect(screen.getByText("6 個 · 17.5 MB")).toBeInTheDocument();
  fireEvent.click(lastPlay());
  await waitFor(() =>
    expect(calls.some((c) => c.cmd === "launch" && c.args?.key === "survival")).toBe(true),
  );
});

test("a running game is reported instead of syncing", async () => {
  handlers.optional_items = () => [];
  handlers.prepare_launch = () => {
    throw "game_running";
  };
  render(<App />);
  await screen.findByText("みんなのサバイバル");
  fireEvent.click(firstPlay());
  expect(
    await screen.findByText("ゲームが起動中です。終了してから起動してください。"),
  ).toBeInTheDocument();
  expect(calls.some((c) => c.cmd === "launch")).toBe(false);
});

test("adds a gateway with a connection code", async () => {
  render(<App />);
  await screen.findByText("みんなのサバイバル");
  fireEvent.click(screen.getByRole("button", { name: "Gateway を追加" }));
  fireEvent.change(screen.getByRole("textbox", { name: "接続コード" }), {
    target: { value: "endship://h/s?token=es_x&tls=1" },
  });
  fireEvent.click(screen.getByRole("button", { name: "追加" }));
  await waitFor(() =>
    expect(
      calls.some(
        (c) => c.cmd === "add_gateway" && c.args?.code === "endship://h/s?token=es_x&tls=1",
      ),
    ).toBe(true),
  );
});

test("shows the list of changes", async () => {
  render(<App />);
  fireEvent.click(await screen.findByRole("button", { name: "構成の変更 6 件" }));
  expect(await screen.findByText("Sodium")).toBeInTheDocument();
  expect(screen.getByText("0.5.11 → 0.6.0")).toBeInTheDocument();
});

test("an unreachable gateway offers to start without syncing, and failures are shown", async () => {
  handlers.optional_items = () => [];
  handlers.prepare_launch = () => {
    throw "unreachable";
  };
  handlers.launch = () => {
    throw "never_synced";
  };
  render(<App />);
  await screen.findByText("みんなのサバイバル");
  fireEvent.click(firstPlay());
  fireEvent.click(await screen.findByRole("button", { name: "起動する" }));
  expect(await screen.findByRole("alert")).toHaveTextContent("まだ一度も同期していないため");
  expect(calls.find((c) => c.cmd === "launch")?.args?.sync).toBe(false);
  // 出ているエラーも、言語を変えると訳し直す
  fireEvent.change(screen.getByRole("combobox", { name: "言語" }), { target: { value: "en" } });
  expect(await screen.findByRole("alert")).toHaveTextContent("This Gateway has never been synced");
});

test("closing the confirmation discards the plan", async () => {
  handlers.optional_items = () => [];
  render(<App />);
  await screen.findByText("みんなのサバイバル");
  fireEvent.click(firstPlay());
  await screen.findByRole("dialog", { name: "この内容で起動します" });
  fireEvent.click(screen.getByRole("button", { name: "閉じる" }));
  await waitFor(() => expect(calls.some((c) => c.cmd === "discard_plan")).toBe(true));
  expect(calls.filter((c) => c.cmd === "prepare_launch").length).toBe(1);
});

test("conflicting config files are chosen hunk by hunk before starting", async () => {
  handlers.optional_items = () => [];
  let launches = 0;
  handlers.launch = () => {
    launches++;
    if (launches === 1) throw "conflicts";
    return null;
  };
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
  render(<App />);
  await screen.findByText("みんなのサバイバル");
  fireEvent.click(firstPlay());
  await screen.findByRole("dialog", { name: "この内容で起動します" });
  fireEvent.click(lastPlay());
  expect(
    await screen.findByRole("dialog", { name: "設定ファイルが更新されました" }),
  ).toBeInTheDocument();
  // 既定: Gateway が変えた箇所は Gateway の方、自分が変えた箇所は自分の方
  expect(screen.getAllByRole("radio", { name: "Gateway" })[0]).toBeChecked();
  expect(screen.getAllByRole("radio", { name: "自分" })[1]).toBeChecked();
  fireEvent.click(screen.getByRole("button", { name: "この内容で続ける" }));
  await waitFor(() => expect(calls.some((c) => c.cmd === "resolve_conflict")).toBe(true));
  expect(calls.find((c) => c.cmd === "resolve_conflict")?.args?.resolution).toEqual({
    kind: "hunks",
    choices: ["theirs", "mine", "mine"],
  });
  await waitFor(() =>
    expect(calls.filter((c) => c.cmd === "launch").map((c) => c.args?.sync)).toEqual([true, false]),
  );
});

async function openSettings(): Promise<HTMLElement> {
  render(<App />);
  await screen.findByText("みんなのサバイバル");
  const b = screen.getAllByRole("button", { name: "Gateway の設定" })[0];
  if (!b) throw new Error("no settings button");
  fireEvent.click(b);
  return screen.findByRole("dialog", { name: /Gateway の設定/ });
}

test("shows the custom name above the server name", async () => {
  handlers.list_gateways = () => [
    { ...row("survival", "みんなのサバイバル"), custom_name: "自分の名前" },
    row("creative", "建築クリエイティブ"),
  ];
  render(<App />);
  expect(await screen.findByText("自分の名前")).toBeInTheDocument();
  expect(screen.getByText("みんなのサバイバル")).toHaveClass("faint");
  expect(screen.getByText("建築クリエイティブ")).not.toHaveClass("faint");
});

test("shows the gateway address, not the server address", async () => {
  render(<App />);
  await screen.findByText("みんなのサバイバル");
  expect(screen.getByRole("columnheader", { name: "エンドポイント URL" })).toBeInTheDocument();
  expect(screen.getAllByText("https://gw.example.com/endship").length).toBe(2);
  expect(screen.queryByText(/mc\.example\.com/)).toBeNull();
});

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
  const saves = calls.filter((c) => c.cmd === "update_gateway");
  expect(saves.map((c) => c.args?.verify)).toEqual([true, false]);
  expect(saves[1]?.args).toMatchObject({
    key: "survival",
    url: "https://gw.example.com/endship",
    name: "",
    token: null,
  });
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
});

test("settings shows gateway status", async () => {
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
    expect(within(d).queryByText(/1\.21\.1/)).toBeNull();
    expect(within(d).queryByText(/mc\.example\.com/)).toBeNull();
  } finally {
    details.remote = {
      enabled: true,
      disabled_message: null,
      revision: 4,
      gateway_version: "0.1.0",
      api_version: 1,
      min_client_version: "0.1.0",
    };
  }
});

test("settings says when the gateway cannot be reached", async () => {
  handlers.gateway_details = () => ({ ...details, remote: null, remote_error: "unauthorized" });
  const d = await openSettings();
  expect(await within(d).findByText(/接続できません/)).toBeInTheDocument();
  expect(within(d).getByText(/token が無効/)).toBeInTheDocument();
});

test("removes after confirmation", async () => {
  const d = await openSettings();
  fireEvent.click(within(d).getByRole("button", { name: "この Gateway を削除" }));
  const before = calls.filter((c) => c.cmd === "list_gateways").length;
  fireEvent.click(await screen.findByRole("button", { name: "削除する" }));
  await waitFor(() =>
    expect(calls.some((c) => c.cmd === "remove_gateway" && c.args?.key === "survival")).toBe(true),
  );
  await waitFor(() =>
    expect(calls.filter((c) => c.cmd === "list_gateways").length).toBeGreaterThan(before),
  );
});

test("server inspector shows only minecraft details", async () => {
  handlers.gateway_details = () => ({ ...details, live: false });
  render(<App />);
  await screen.findByText("みんなのサバイバル");
  const b = screen.getAllByRole("button", { name: "サーバの情報" })[0];
  if (!b) throw new Error("no inspector button");
  fireEvent.click(b);
  const d = await screen.findByRole("dialog", { name: /サーバの情報/ });
  expect(await within(d).findByText("1.21.1")).toBeInTheDocument();
  expect(within(d).getByText("Fabric 0.16.5")).toBeInTheDocument();
  expect(within(d).getByText("mc.example.com:25565")).toBeInTheDocument();
  expect(within(d).getByText(/前回同期時/)).toBeInTheDocument();
  expect(within(d).queryByText("survival")).toBeNull();
  expect(within(d).queryByText("配布")).toBeNull();
});

test("settings cannot be opened while the gateway is syncing", async () => {
  handlers.optional_items = () => [];
  handlers.launch = () => new Promise(() => {});
  render(<App />);
  await screen.findByText("みんなのサバイバル");
  fireEvent.click(firstPlay());
  await screen.findByRole("dialog", { name: "この内容で起動します" });
  fireEvent.click(lastPlay());
  await waitFor(() =>
    expect(screen.getAllByRole("button", { name: "Gateway の設定" })[0]).toBeDisabled(),
  );
  expect(screen.getAllByRole("button", { name: "Gateway の設定" })[1]).not.toBeDisabled();
});

test("the path field takes several segments", async () => {
  const d = await openSettings();
  const urlBox = within(d).getByRole("textbox", { name: "エンドポイント URL" });
  await waitFor(() => expect(urlBox).toHaveValue("https://gw.example.com/endship"));
  const path = within(d).getByRole("textbox", { name: "パス" }) as HTMLInputElement;
  fireEvent.change(path, { target: { value: "" } });
  // 1 文字ずつ、そのときの欄の値に足して打つ
  for (const ch of "/mc/endship") {
    fireEvent.change(path, { target: { value: path.value + ch } });
  }
  expect(path).toHaveValue("/mc/endship");
  expect(urlBox).toHaveValue("https://gw.example.com/mc/endship");
});

test("parts that make an invalid URL are reported and cannot be saved", async () => {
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
  expect(within(d).getByText("エンドポイント URL を読み取れません")).toBeInTheDocument();
  expect(save).toBeDisabled();
  fireEvent.change(within(d).getByRole("textbox", { name: "ポート" }), {
    target: { value: "" },
  });
  expect(save).not.toBeDisabled();
  fireEvent.change(within(d).getByRole("textbox", { name: "ホスト" }), {
    target: { value: "host:8080" },
  });
  expect(save).toBeDisabled();
});

test("an unreachable gateway is described once in the status area", async () => {
  handlers.gateway_details = () => ({ ...details, remote: null, remote_error: "unreachable" });
  const d = await openSettings();
  expect(await within(d).findByText("この接続先に接続できません。")).toBeInTheDocument();
  expect(within(d).queryByText(/接続できません: /)).toBeNull();
});

test("save anyway disappears once the endpoint is edited again", async () => {
  handlers.update_gateway = () => {
    throw "unreachable";
  };
  const d = await openSettings();
  const urlBox = within(d).getByRole("textbox", { name: "エンドポイント URL" });
  await waitFor(() => expect(urlBox).toHaveValue("https://gw.example.com/endship"));
  fireEvent.click(within(d).getByRole("button", { name: "接続を確認して保存" }));
  expect(await within(d).findByRole("button", { name: "確認せずに保存" })).toBeInTheDocument();
  fireEvent.change(urlBox, { target: { value: "https://other.example.com" } });
  expect(within(d).queryByRole("button", { name: "確認せずに保存" })).toBeNull();
});

test("the list picks up a renamed server from the status check", async () => {
  handlers.gateway_status = (a) =>
    a?.key === "survival"
      ? { kind: "ready", count: 0, message: null, server_name: "新しい名前" }
      : { kind: "ready", count: 0, message: null, server_name: "建築クリエイティブ" };
  render(<App />);
  expect(await screen.findByText("新しい名前")).toBeInTheDocument();
  expect(screen.queryByText("みんなのサバイバル")).toBeNull();
});

test("the next conflicting file starts from its own defaults", async () => {
  handlers.optional_items = () => [];
  let launches = 0;
  handlers.launch = () => {
    launches++;
    if (launches === 1) throw "conflicts";
    return null;
  };
  const file = (id: string, by: string) => ({
    item_id: id,
    path: `config/${id}.txt`,
    binary: false,
    mine_size: 1,
    theirs_size: 1,
    hunks: [{ line: 1, mine: ["a"], theirs: ["b"], by }],
  });
  handlers.conflicts = () => [file("custom:a", "me"), file("custom:b", "gateway")];
  handlers.resolve_conflict = () => null;
  render(<App />);
  await screen.findByText("みんなのサバイバル");
  fireEvent.click(firstPlay());
  await screen.findByRole("dialog", { name: "この内容で起動します" });
  fireEvent.click(lastPlay());
  await screen.findByRole("dialog", { name: "設定ファイルが更新されました" });
  expect(screen.getByRole("radio", { name: "自分" })).toBeChecked();
  fireEvent.click(screen.getByRole("button", { name: "この内容で続ける" }));
  await waitFor(() => expect(screen.getByRole("radio", { name: "Gateway" })).toBeChecked());
  expect(calls.find((c) => c.cmd === "resolve_conflict")?.args?.resolution).toEqual({
    kind: "hunks",
    choices: ["mine"],
  });
});

async function openMods(button: string): Promise<HTMLElement> {
  render(<App />);
  await screen.findByText("みんなのサバイバル");
  const b = screen.getAllByRole("button", { name: button })[0];
  if (!b) throw new Error(`no ${button}`);
  fireEvent.click(b);
  return screen.findByRole("dialog", { name: /MOD ─/ });
}

test("shows three mod columns with stale marks", async () => {
  handlers.gateway_status = (a) => ({
    kind: "ready",
    count: 0,
    message: null,
    server_name: a?.key === "survival" ? "みんなのサバイバル" : "建築クリエイティブ",
    required_stale: a?.key === "survival",
    optional_stale: false,
  });
  render(<App />);
  await screen.findByText("みんなのサバイバル");
  expect(screen.getByRole("columnheader", { name: "必須" })).toBeInTheDocument();
  expect(screen.getByRole("columnheader", { name: "ユーザ" })).toBeInTheDocument();
  await waitFor(() =>
    expect(screen.getAllByRole("button", { name: "20 / 12 (+8)*" }).length).toBe(1),
  );
  expect(screen.getAllByRole("button", { name: "20 / 12 (+8)" }).length).toBe(1);
  expect(screen.getAllByRole("button", { name: "3 / 5 (+2)" }).length).toBe(2);
  expect(screen.getAllByRole("button", { name: "2 / 3" }).length).toBe(2);
});

test("never synced shows dashes", async () => {
  const r = row("survival", "みんなのサバイバル");
  handlers.list_gateways = () => [
    { ...r, counts: { ...r.counts, required: null, optional: null } },
  ];
  render(<App />);
  await screen.findByText("みんなのサバイバル");
  expect(screen.getAllByRole("button", { name: "—" }).length).toBe(2);
});

test("opens the inspector on the clicked tab", async () => {
  const d = await openMods("3 / 5 (+2)");
  expect(within(d).getByRole("tab", { selected: true })).toHaveTextContent("任意");
  expect(within(d).getByText("Xaero's Minimap")).toBeInTheDocument();
});

test("disables an optional mod in place", async () => {
  const d = await openMods("3 / 5 (+2)");
  const before = calls.filter((c) => c.cmd === "mod_inspector").length;
  fireEvent.click(within(d).getAllByRole("button", { name: "無効化" })[0] as HTMLElement);
  await waitFor(() =>
    expect(calls.find((c) => c.cmd === "set_optional_state")?.args).toMatchObject({
      key: "survival",
      itemId: "modrinth:X",
      state: "kept",
    }),
  );
  await waitFor(() =>
    expect(calls.filter((c) => c.cmd === "mod_inspector").length).toBeGreaterThan(before),
  );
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
  const d = await openMods("3 / 5 (+2)");
  fireEvent.click(within(d).getByRole("button", { name: "インストール" }));
  expect(await within(d).findByText("次の起動で入る")).toBeInTheDocument();
});

test("shows dependencies when a row is opened", async () => {
  const d = await openMods("3 / 5 (+2)");
  fireEvent.click(within(d).getByRole("button", { name: "Xaero's Minimap の詳細" }));
  expect(within(d).getByText(/依存先/)).toBeInTheDocument();
  expect(within(d).getByText(/Fabric API/)).toBeInTheDocument();
});

test("user mods can be disabled and removed", async () => {
  const d = await openMods("2 / 3");
  expect(within(d).getByRole("tab", { selected: true })).toHaveTextContent("ユーザ");
  fireEvent.click(within(d).getByRole("button", { name: "無効化" }));
  await waitFor(() =>
    expect(calls.find((c) => c.cmd === "set_user_mod_disabled")?.args).toMatchObject({
      file: "mine.jar",
      disabled: true,
    }),
  );
  fireEvent.click(within(d).getByRole("button", { name: "削除" }));
  fireEvent.click(await within(d).findByRole("button", { name: "削除する" }));
  await waitFor(() =>
    expect(calls.some((c) => c.cmd === "remove_user_mod" && c.args?.file === "mine.jar")).toBe(
      true,
    ),
  );
});

test("game running is reported in the inspector", async () => {
  handlers.set_optional_state = () => {
    throw "game_running";
  };
  const d = await openMods("3 / 5 (+2)");
  fireEvent.click(within(d).getAllByRole("button", { name: "無効化" })[0] as HTMLElement);
  expect(await within(d).findByText(/ゲームが起動中です/)).toBeInTheDocument();
});

test("a mod waiting for the next launch can still be disabled or removed", async () => {
  handlers.mod_inspector = () => {
    const v = inspector();
    v.optional[1] = view("modrinth:J", "JourneyMap", { state: "pending" });
    return v;
  };
  const d = await openMods("3 / 5 (+2)");
  const removes = within(d).getAllByRole("button", { name: "削除" });
  fireEvent.click(removes[removes.length - 1] as HTMLElement);
  await waitFor(() =>
    expect(calls.find((c) => c.cmd === "set_optional_state")?.args).toMatchObject({
      itemId: "modrinth:J",
      state: "off",
    }),
  );
  expect(within(d).getAllByRole("button", { name: "無効化" }).length).toBe(2);
});

test("a reservation mark shows even when the status check fails", async () => {
  const r = row("survival", "みんなのサバイバル");
  handlers.list_gateways = () => [{ ...r, counts: { ...r.counts, optional_stale: true } }];
  handlers.gateway_status = () => ({ kind: "unreachable", count: 0, message: "x" });
  render(<App />);
  await screen.findByText("みんなのサバイバル");
  expect(await screen.findByRole("button", { name: "3 / 5 (+2)*" })).toBeInTheDocument();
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
  const d = await openMods("3 / 5 (+2)");
  expect(within(d).queryByText("Fabric API")).toBeNull();
  const fold = within(d).getByRole("button", { name: "依存 1 個を表示" });
  expect(fold).toHaveTextContent(/^\+1$/);
  fireEvent.click(fold);
  expect(within(d).getByText("Fabric API")).toBeInTheDocument();
  expect(within(d).getByRole("button", { name: "依存を折りたたむ" })).toHaveTextContent(/^−1$/);
});

test("switches the language from the top right", async () => {
  render(<App />);
  const select = await screen.findByRole("combobox", { name: "言語" });
  expect(select).toHaveValue("auto");
  expect(screen.getByRole("option", { name: "自動（日本語）" })).toBeInTheDocument();
  fireEvent.change(select, { target: { value: "en" } });
  expect(await screen.findByRole("heading", { name: "Gateways" })).toBeInTheDocument();
  expect(calls.find((c) => c.cmd === "set_locale")?.args).toEqual({ setting: "en" });
  expect(screen.getByRole("combobox", { name: "Language" })).toHaveValue("en");
  expect(document.documentElement.lang).toBe("en");
});

test("switches the color theme from the top right", async () => {
  render(<App />);
  const b = await screen.findByRole("button", { name: "カラーテーマ: 自動（システムの設定）" });
  fireEvent.click(b);
  expect(b).toHaveAccessibleName("カラーテーマ: ライト");
  expect(document.documentElement.dataset.theme).toBe("light");
  fireEvent.click(b);
  expect(b).toHaveAccessibleName("カラーテーマ: ダーク");
  expect(document.documentElement.dataset.theme).toBe("dark");
  fireEvent.click(b);
  localStorage.clear();
});
