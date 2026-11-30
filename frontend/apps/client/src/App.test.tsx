import { fireEvent, render, screen, waitFor } from "@testing-library/react";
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
  display_name: name,
  target,
  server_address: "mc.example.com",
  local_revision: 3,
  optional_total: 1,
  optional_selected: 0,
  user_total: 0,
  user_enabled: 0,
});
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
