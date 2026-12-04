import type { GatewaySummary, Target } from "@end-ship/api-types";
import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { App } from "./App";

const target: Target = { mc_version: "1.21.1", loader: "fabric", loader_version: "0.16.5" };
const summary: GatewaySummary = {
  gateway_id: "survival",
  display_name: "みんなのサバイバル",
  dir: "/srv/mc",
  target,
  server_address: "mc.example.com",
  enabled: true,
  disabled_message: null,
  published_revision: 7,
  written_revision: null,
  mod_count: 1,
  file_count: 2,
};
const item = {
  item_id: "modrinth:AAAA",
  kind: "mod",
  path: "mods/sodium.jar",
  download: { url: "https://cdn/x.jar" },
  hashes: { sha1: "a", sha512: "b" },
  size: 1,
  requirement: "required",
  reason: "explicit",
  title: "Sodium",
  tags: ["描画"],
  comment: null,
  mod: {
    mod_id: "sodium",
    version: { version_number: "0.6.0" },
    env: { client: "required", server: "unsupported" },
    depends_on: [],
    incompatible_with: [],
  },
};

class Failure {
  constructor(
    public status: number,
    public code: string,
  ) {}
}

type Call = { method: string; path: string; body: unknown; headers: Record<string, string> };
let calls: Call[] = [];
let current: typeof summary = summary;
let publicUrl: string | null = null;
let jvmRaw = "";
let jvmWarning: string | null = null;

function mockFetch(routes: (c: Call) => unknown) {
  calls = [];
  vi.stubGlobal(
    "fetch",
    vi.fn(async (url: string, init: RequestInit) => {
      const c: Call = {
        method: init.method ?? "GET",
        path: url.replace("/admin/api/v1", ""),
        body: typeof init.body === "string" ? JSON.parse(init.body) : init.body,
        headers: init.headers as Record<string, string>,
      };
      calls.push(c);
      const r = routes(c);
      if (r instanceof Failure)
        return new Response(JSON.stringify({ code: r.code, message: "internal english" }), {
          status: r.status,
        });
      return new Response(r === undefined ? "" : JSON.stringify(r), { status: 200 });
    }),
  );
}

function routes(c: Call): unknown {
  if (c.path === "/gateways" && c.method === "GET") return [current];
  if (c.path === "/gateways" && c.method === "POST")
    return { gateway: summary, connection_code: "endship://h/survival?token=es_first&tls=1" };
  if (c.path === "/detect") return { target };
  if (c.path === "/gateways/survival/pending")
    return {
      from_revision: 7,
      added: [
        {
          item_id: "modrinth:BBBB",
          title: "Lithium",
          version: "0.14",
          reason: "explicit",
          requirement: "required",
          server: true,
          client: true,
        },
      ],
      updated: [],
      removed: [],
      modified: [],
      target_changed: false,
    };
  if (c.path === "/gateways/survival/publish") return { revision: 8 };
  if (c.path === "/gateways/survival/discard") return { revision: 7 };
  if (c.path === "/gateways/survival" && c.method === "GET")
    return { summary: current, items: [item], revisions: [] };
  if (c.path === "/gateways/survival" && c.method === "PATCH")
    return { ...summary, ...(c.body as object) };
  if (c.path === "/gateways/survival" && c.method === "DELETE") return {};
  if (c.path === "/gateways/survival/changes")
    return {
      preview: {
        from_revision: 7,
        added: [
          {
            item_id: "modrinth:BBBB",
            title: "Lithium",
            version: "0.14",
            reason: "explicit",
            requirement: "required",
            server: true,
            client: true,
          },
        ],
        updated: [],
        removed: [],
        modified: [],
        target_changed: false,
      },
      revision: (c.body as { dry_run: boolean }).dry_run ? null : 8,
      published: false,
    };
  if (c.path === "/gateways/survival/jvm-args") {
    if (c.method === "PUT") {
      const raw = (c.body as { raw: string }).raw;
      if (raw.length > 100) return new Failure(400, "invalid_jvm_args");
      jvmRaw = raw;
    }
    return {
      raw: jvmRaw,
      effective: jvmRaw.replace(/^#.*$/gm, "").trim() || null,
      warning: jvmWarning,
    };
  }
  if (c.path === "/gateways/survival/token" && c.method === "GET")
    return { created_at: "2026-11-20T00:00:00Z", last_used_at: null };
  if (c.path === "/gateways/survival/token" && c.method === "POST")
    return { connection_code: "endship://h/survival?token=es_new&tls=1" };
  if (c.path === "/gateways/survival/untracked")
    return {
      files: [
        {
          file: "krypton.jar",
          sha512: "k",
          size: 1,
          modrinth: {
            project_id: "K",
            title: "Krypton",
            version_id: "kv",
            version_number: "0.2.8",
          },
          meta: null,
          reason: "unmanaged",
        },
        {
          file: "myplugin.jar",
          sha512: "m",
          size: 1,
          modrinth: null,
          meta: null,
          reason: "unmanaged",
        },
      ],
    };
  if (c.path === "/gateways/survival/outdated")
    return [{ item_id: "modrinth:AAAA", title: "Sodium", from: "0.6.0", to: "0.6.1" }];
  if (c.path.startsWith("/uploads"))
    return { sha512: "up", size: 3, file_name: "tool.jar", meta: null };
  if (c.path === "/gateways/survival/untracked/ignore") return {};
  if (c.path === "/update") return { version: "9.9.9", url: "https://example.invalid/r" };
  if (c.path === "/config") {
    if (c.method === "PATCH" && (c.body as { key: string }).key === "public_url")
      publicUrl = (c.body as { value: string }).value;
    return {
      listen: "127.0.0.1:25590",
      admin_listen: "127.0.0.1:25591",
      public_url: publicUrl,
      locale:
        c.method === "PATCH" && (c.body as { key: string }).key === "locale"
          ? (c.body as { value: string }).value
          : "auto",
    };
  }
  return undefined;
}

beforeEach(() => {
  current = summary;
  publicUrl = "https://gw.example.com";
  jvmRaw = "# gc\n-Xmx4G";
  jvmWarning = null;
  mockFetch(routes);
});
afterEach(() => vi.unstubAllGlobals());

const row = async () =>
  (await screen.findByText("みんなのサバイバル")).closest("tr") as HTMLElement;
const dialog = (name: string) => screen.findByRole("dialog", { name });
const changeBodies = () =>
  calls
    .filter((c) => c.path === "/gateways/survival/changes")
    .map((c) => c.body as { dry_run: boolean; ops: unknown[]; publish: boolean });

test("exchanges the one-time token from the URL", async () => {
  window.location.hash = "#t=abc";
  render(<App />);
  await screen.findByText("みんなのサバイバル");
  expect(calls[0]).toMatchObject({ method: "POST", path: "/session", body: { token: "abc" } });
  expect(window.location.hash).toBe("");
  expect(calls.every((c) => c.headers["X-End-Ship"] === "1")).toBe(true);
});

test("a row shows the counts, flags unmanaged files and fills no next step when all is done", async () => {
  render(<App />);
  const r = within(await row());
  expect(await r.findByRole("button", { name: "MOD を開く" })).toHaveTextContent("1*");
  expect(r.getByRole("button", { name: "ファイルを開く" })).toHaveTextContent("2");
  expect(r.getByRole("button", { name: "接続" })).not.toHaveClass("primary");
  expect(r.getByRole("button", { name: "公開" })).toBeDisabled();
  expect(r.getByRole("button", { name: "公開" })).not.toHaveClass("primary");
  expect(r.getByText("公開済み", { selector: ".sr" })).toBeInTheDocument();
});

test("the next step is Connect while the public URL is unset", async () => {
  publicUrl = null;
  current = { ...summary, written_revision: 8 };
  render(<App />);
  const r = within(await row());
  expect(r.getByRole("button", { name: "接続" })).toHaveClass("primary");
  expect(r.getByRole("button", { name: "公開" })).not.toHaveClass("primary");
});

test("the next step is Publish when a revision is written", async () => {
  current = { ...summary, written_revision: 8 };
  render(<App />);
  const r = within(await row());
  expect(r.getByRole("button", { name: "公開" })).toHaveClass("primary");
  expect(r.getByRole("button", { name: "接続" })).not.toHaveClass("primary");
  expect(r.getByText("未公開の変更あり", { selector: ".sr" })).toBeInTheDocument();
});

test("a stopped distribution comes before the unpublished state", async () => {
  current = { ...summary, enabled: false, disabled_message: "入れ替え中", written_revision: 8 };
  render(<App />);
  const r = within(await row());
  expect(r.getByText("配布の停止", { selector: ".sr" })).toBeInTheDocument();
  expect(r.getByText("入れ替え中")).toBeInTheDocument();
  expect(r.getByText(/書き込み済み: rev 8/)).toBeInTheDocument();
});

test("registers a server, then shows the connection code once", async () => {
  render(<App />);
  await row();
  fireEvent.click(screen.getAllByRole("button", { name: "サーバを登録" })[0] as HTMLElement);
  await dialog("サーバを登録");
  fireEvent.change(screen.getByLabelText(/^Gateway ID/), { target: { value: "survival" } });
  fireEvent.change(screen.getByLabelText("MC サーバのディレクトリ"), {
    target: { value: "/srv/mc" },
  });
  fireEvent.click(screen.getByRole("button", { name: "検出" }));
  expect(await screen.findByText(/検出: Minecraft 1.21.1 · Fabric 0.16.5/)).toBeInTheDocument();
  fireEvent.click(screen.getByRole("button", { name: "登録" }));
  await dialog("接続コード");
  expect(screen.getByRole("textbox", { name: "接続コード" })).toHaveValue(
    "endship://h/survival?token=es_first&tls=1",
  );
  const post = calls.find((c) => c.method === "POST" && c.path === "/gateways");
  expect(post?.body).toMatchObject({
    gateway_id: "survival",
    dir: "/srv/mc",
    display_name: "survival",
    target,
    server_address: null,
  });
});

test("warns when the public URL is unset and saves it before registering", async () => {
  publicUrl = null;
  render(<App />);
  await row();
  fireEvent.click(screen.getAllByRole("button", { name: "サーバを登録" })[0] as HTMLElement);
  await dialog("サーバを登録");
  expect(screen.getByText(/接続コードに入るアドレスにプレイヤーが届きません/)).toBeInTheDocument();
  fireEvent.change(screen.getByLabelText(/^Gateway ID/), { target: { value: "survival" } });
  fireEvent.change(screen.getByLabelText("MC サーバのディレクトリ"), {
    target: { value: "/srv/mc" },
  });
  fireEvent.change(screen.getByLabelText(/^公開 URL/), {
    target: { value: "https://play.example.com" },
  });
  fireEvent.click(screen.getByRole("button", { name: "登録" }));
  await dialog("接続コード");
  const order = calls.filter((c) => c.method !== "GET").map((c) => `${c.method} ${c.path}`);
  expect(order.indexOf("PATCH /config")).toBeLessThan(order.indexOf("POST /gateways"));
  expect(calls.find((c) => c.method === "PATCH" && c.path === "/config")?.body).toEqual({
    key: "public_url",
    value: "https://play.example.com",
  });
});

test("a loopback public URL also warns", async () => {
  publicUrl = "http://127.0.0.1:25590";
  render(<App />);
  await row();
  fireEvent.click(screen.getAllByRole("button", { name: "サーバを登録" })[0] as HTMLElement);
  await dialog("サーバを登録");
  expect(screen.getByText(/接続コードに入るアドレスにプレイヤーが届きません/)).toBeInTheDocument();
});

test("registration errors are shown as a translated sentence", async () => {
  mockFetch((c) =>
    c.path === "/gateways" && c.method === "POST" ? new Failure(409, "gateway_exists") : routes(c),
  );
  render(<App />);
  await row();
  fireEvent.click(screen.getAllByRole("button", { name: "サーバを登録" })[0] as HTMLElement);
  await dialog("サーバを登録");
  fireEvent.change(screen.getByLabelText(/^Gateway ID/), { target: { value: "survival" } });
  fireEvent.change(screen.getByLabelText("MC サーバのディレクトリ"), {
    target: { value: "/srv/mc" },
  });
  fireEvent.click(screen.getByRole("button", { name: "登録" }));
  expect(await screen.findByRole("alert")).toHaveTextContent(
    "その Gateway ID はすでに登録されています",
  );
  expect(screen.queryByText(/internal english/)).not.toBeInTheDocument();
});

test("closing the connection code without copying asks first", async () => {
  render(<App />);
  await row();
  fireEvent.click(screen.getByRole("button", { name: "接続" }));
  fireEvent.click(await screen.findByRole("button", { name: "作り直す" }));
  fireEvent.click(await screen.findByRole("button", { name: "作り直す" }));
  await dialog("接続コード");
  fireEvent.click(screen.getByRole("button", { name: "閉じる" }));
  const confirm = await dialog("接続コードを閉じる");
  expect(confirm).toBeInTheDocument();
  fireEvent.click(screen.getByRole("button", { name: "戻る" }));
  await dialog("接続コード");
  expect(screen.getByRole("textbox", { name: "接続コード" })).toHaveValue(
    "endship://h/survival?token=es_new&tls=1",
  );
});

test("copying the connection code is shown on the button and lets it close", async () => {
  const writeText = vi.fn().mockResolvedValue(undefined);
  Object.defineProperty(navigator, "clipboard", { value: { writeText }, configurable: true });
  render(<App />);
  await row();
  fireEvent.click(screen.getByRole("button", { name: "接続" }));
  fireEvent.click(await screen.findByRole("button", { name: "作り直す" }));
  fireEvent.click(await screen.findByRole("button", { name: "作り直す" }));
  await dialog("接続コード");
  fireEvent.click(screen.getByRole("button", { name: "コピー" }));
  expect(await screen.findByRole("button", { name: "コピーしました" })).toBeInTheDocument();
  expect(writeText).toHaveBeenCalledWith("endship://h/survival?token=es_new&tls=1");
  fireEvent.click(screen.getByRole("button", { name: "閉じる" }));
  await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
});

test("rotating the connection code asks for confirmation and can be cancelled", async () => {
  render(<App />);
  await row();
  fireEvent.click(screen.getByRole("button", { name: "接続" }));
  fireEvent.click(await screen.findByRole("button", { name: "作り直す" }));
  await dialog("接続コードの作り直し");
  fireEvent.click(screen.getByRole("button", { name: "やめる" }));
  await dialog("survival の接続".replace("survival", "みんなのサバイバル"));
  expect(calls.some((c) => c.method === "POST" && c.path.endsWith("/token"))).toBe(false);
});

test("saves only the fields that changed in Connect", async () => {
  render(<App />);
  await row();
  fireEvent.click(screen.getByRole("button", { name: "接続" }));
  await dialog("みんなのサバイバル の接続");
  const save = screen.getByRole("button", { name: "保存" });
  expect(save).toBeDisabled();
  fireEvent.change(screen.getByLabelText(/^MC サーバのアドレス/), {
    target: { value: "play.example.com" },
  });
  fireEvent.click(save);
  expect(await screen.findByText("保存しました")).toBeInTheDocument();
  expect(calls.some((c) => c.method === "PATCH" && c.path === "/config")).toBe(false);
  expect(calls.find((c) => c.method === "PATCH" && c.path === "/gateways/survival")?.body).toEqual({
    server_address: "play.example.com",
  });
});

test("adds a mod through the preview without publishing", async () => {
  render(<App />);
  await row();
  fireEvent.click(screen.getByRole("button", { name: "MOD を開く" }));
  await dialog("みんなのサバイバル の MOD");
  expect(screen.getByText("Sodium")).toBeInTheDocument();
  fireEvent.change(screen.getByRole("textbox", { name: "Modrinth の URL、slug、project ID" }), {
    target: { value: "lithium" },
  });
  fireEvent.click(screen.getByRole("button", { name: "追加" }));
  await screen.findByText("Lithium");
  fireEvent.click(screen.getByRole("switch", { name: "すぐに公開する" }));
  fireEvent.click(screen.getByRole("button", { name: "反映" }));
  await waitFor(() => expect(changeBodies().some((b) => !b.dry_run)).toBe(true));
  expect(changeBodies().find((b) => !b.dry_run)).toMatchObject({
    publish: false,
    ops: [{ op: "add_modrinth", project: "lithium" }],
  });
  expect(await screen.findByText("反映しました")).toBeInTheDocument();
});

test("going back from the change review changes nothing", async () => {
  render(<App />);
  await row();
  fireEvent.click(screen.getByRole("button", { name: "MOD を開く" }));
  await dialog("みんなのサバイバル の MOD");
  fireEvent.click(screen.getByRole("button", { name: "削除" }));
  await screen.findByRole("heading", { name: "変更の確認" });
  fireEvent.click(screen.getAllByRole("button", { name: "戻る" }).at(-1) as HTMLElement);
  await screen.findByText("Sodium");
  expect(changeBodies().every((b) => b.dry_run)).toBe(true);
});

test("the required toggle goes through the change review", async () => {
  render(<App />);
  await row();
  fireEvent.click(screen.getByRole("button", { name: "MOD を開く" }));
  await dialog("みんなのサバイバル の MOD");
  fireEvent.click(screen.getByRole("switch", { name: "必須にする" }));
  await screen.findByRole("heading", { name: "変更の確認" });
  expect(changeBodies()[0]?.ops).toMatchObject([{ op: "set", requirement: "optional" }]);
});

test("imports unmanaged files after choosing how to handle unknown ones", async () => {
  render(<App />);
  await row();
  fireEvent.click(screen.getByRole("button", { name: "MOD を開く" }));
  await dialog("みんなのサバイバル の MOD");
  fireEvent.click(await screen.findByRole("button", { name: "取り込む" }));
  expect(await screen.findByRole("checkbox", { name: "取り込む: krypton.jar" })).toBeChecked();
  const submit = () => screen.getAllByRole("button", { name: "取り込む" }).at(-1) as HTMLElement;
  expect(submit()).toBeDisabled();
  fireEvent.change(screen.getByRole("combobox", { name: "取り込み方: myplugin.jar" }), {
    target: { value: "custom" },
  });
  fireEvent.click(submit());
  await waitFor(() => expect(changeBodies().length).toBeGreaterThan(0));
  expect(changeBodies()[0]?.ops).toEqual([
    { op: "import", file: "krypton.jar", as: "modrinth" },
    { op: "import", file: "myplugin.jar", as: "custom" },
  ]);
});

test("checking for updates lets the admin pick what to update", async () => {
  render(<App />);
  await row();
  fireEvent.click(screen.getByRole("button", { name: "MOD を開く" }));
  await dialog("みんなのサバイバル の MOD");
  fireEvent.click(screen.getByRole("button", { name: "更新を確認" }));
  expect(await screen.findByRole("checkbox", { name: "Sodium" })).toBeChecked();
  fireEvent.click(screen.getByRole("button", { name: "更新" }));
  await waitFor(() => expect(changeBodies().length).toBeGreaterThan(0));
  expect(changeBodies()[0]?.ops).toEqual([{ op: "update", item_ids: ["modrinth:AAAA"] }]);
});

test("with nothing to update, the list says so in place", async () => {
  mockFetch((c) => (c.path === "/gateways/survival/outdated" ? [] : routes(c)));
  render(<App />);
  await row();
  fireEvent.click(screen.getByRole("button", { name: "MOD を開く" }));
  await dialog("みんなのサバイバル の MOD");
  fireEvent.click(screen.getByRole("button", { name: "更新を確認" }));
  expect(await screen.findByText("最新です")).toBeInTheDocument();
  expect(screen.getByRole("dialog", { name: "みんなのサバイバル の MOD" })).toBeInTheDocument();
});

test("uploading a jar previews adding it as a custom mod", async () => {
  render(<App />);
  await row();
  fireEvent.click(screen.getByRole("button", { name: "MOD を開く" }));
  await dialog("みんなのサバイバル の MOD");
  const input = screen.getByLabelText("jar をアップロード", { selector: "input" });
  fireEvent.change(input, { target: { files: [new File(["abc"], "tool.jar")] } });
  await waitFor(() => expect(changeBodies().length).toBeGreaterThan(0));
  expect(calls.some((c) => c.path === "/uploads?name=tool.jar" && c.method === "POST")).toBe(true);
  expect(changeBodies()[0]?.ops).toEqual([
    { op: "add_custom", sha512: "up", requirement: "required", tags: [], comment: null, env: null },
  ]);
});

test("adds a distributed file through the files dialog", async () => {
  render(<App />);
  await row();
  fireEvent.click(screen.getByRole("button", { name: "ファイルを開く" }));
  await dialog("みんなのサバイバル のファイル");
  const input = screen.getByLabelText("ファイルを選ぶ", { selector: "input" });
  fireEvent.change(input, { target: { files: [new File(["x"], "minimap.txt")] } });
  await dialog("ファイルを追加");
  expect(screen.getByRole("textbox", { name: "配る先" })).toHaveValue("config/minimap.txt");
  fireEvent.click(screen.getByRole("radio", { name: "常に" }));
  fireEvent.click(screen.getByRole("button", { name: "追加" }));
  await waitFor(() => expect(changeBodies().length).toBeGreaterThan(0));
  expect(calls.some((c) => c.path === "/uploads?kind=file&name=minimap.txt")).toBe(true);
  expect(changeBodies()[0]?.ops).toEqual([
    {
      op: "add_file",
      sha512: "up",
      path: "config/minimap.txt",
      policy: "always",
      requirement: "required",
    },
  ]);
});

test("publishes the written revision and shows its changes", async () => {
  current = { ...summary, written_revision: 8 };
  render(<App />);
  await row();
  fireEvent.click(screen.getByRole("button", { name: "公開" }));
  await dialog("みんなのサバイバル の公開");
  expect(await screen.findByText("Lithium")).toBeInTheDocument();
  fireEvent.click(screen.getAllByRole("button", { name: "公開" }).at(-1) as HTMLElement);
  await waitFor(() =>
    expect(calls.some((c) => c.method === "POST" && c.path === "/gateways/survival/publish")).toBe(
      true,
    ),
  );
  await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
});

test("discarding asks for confirmation first", async () => {
  current = { ...summary, written_revision: 8 };
  render(<App />);
  await row();
  fireEvent.click(screen.getByRole("button", { name: "公開" }));
  await dialog("みんなのサバイバル の公開");
  fireEvent.click(screen.getByRole("button", { name: "破棄" }));
  await dialog("みんなのサバイバル の変更を破棄");
  expect(calls.some((c) => c.path.endsWith("/discard"))).toBe(false);
  fireEvent.click(screen.getAllByRole("button", { name: "破棄" }).at(-1) as HTMLElement);
  await waitFor(() =>
    expect(calls.some((c) => c.path === "/gateways/survival/discard")).toBe(true),
  );
});

test("stopping the distribution is immediate and can be undone from the toast", async () => {
  render(<App />);
  await row();
  fireEvent.click(screen.getByRole("button", { name: "登録の設定" }));
  await dialog("みんなのサバイバル の登録の設定");
  fireEvent.click(screen.getByRole("switch", { name: "有効" }));
  await waitFor(() => expect(calls.some((c) => c.method === "PATCH")).toBe(true));
  expect(calls.find((c) => c.method === "PATCH")?.body).toMatchObject({ enabled: false });
  fireEvent.click(await screen.findByRole("button", { name: "元に戻す" }));
  await waitFor(() => expect(calls.filter((c) => c.method === "PATCH").length).toBe(2));
  expect(calls.filter((c) => c.method === "PATCH")[1]?.body).toEqual({ enabled: true });
});

test("the Java arguments are loaded on open and saved only when changed", async () => {
  render(<App />);
  await row();
  fireEvent.click(screen.getByRole("button", { name: "登録の設定" }));
  await dialog("みんなのサバイバル の登録の設定");
  const field = (await screen.findByRole("textbox", {
    name: "Java の引数",
  })) as HTMLTextAreaElement;
  await waitFor(() => expect(field.value).toBe("# gc\n-Xmx4G"));
  const save = screen.getByRole("button", { name: "保存" });
  expect(save).toBeDisabled();
  fireEvent.change(field, { target: { value: "-Xmx6G" } });
  expect(save).toBeEnabled();
  fireEvent.click(save);
  await waitFor(() => expect(calls.some((c) => c.method === "PUT")).toBe(true));
  expect(calls.find((c) => c.method === "PUT")?.body).toEqual({ raw: "-Xmx6G" });
  await waitFor(() => expect(screen.getByRole("button", { name: "保存" })).toBeDisabled());
});

test("shows the warning for an unreadable Java arguments file", async () => {
  jvmWarning = "jvm-args.txt is longer than 1000 characters, so it is ignored";
  render(<App />);
  await row();
  fireEvent.click(screen.getByRole("button", { name: "登録の設定" }));
  await dialog("みんなのサバイバル の登録の設定");
  expect(await screen.findByText(/jvm-args.txt is longer/)).toBeInTheDocument();
});

test("a too long Java arguments value shows the translated error", async () => {
  render(<App />);
  await row();
  fireEvent.click(screen.getByRole("button", { name: "登録の設定" }));
  await dialog("みんなのサバイバル の登録の設定");
  const field = await screen.findByRole("textbox", { name: "Java の引数" });
  fireEvent.change(field, { target: { value: "x".repeat(101) } });
  fireEvent.click(screen.getByRole("button", { name: "保存" }));
  expect(await screen.findByText(/1000 文字以内/)).toBeInTheDocument();
});

test("deleting a registration needs the Gateway ID typed", async () => {
  render(<App />);
  await row();
  fireEvent.click(screen.getByRole("button", { name: "登録の設定" }));
  await dialog("みんなのサバイバル の登録の設定");
  fireEvent.click(screen.getByRole("button", { name: "登録を削除" }));
  await dialog("survival の登録を削除");
  const del = screen.getAllByRole("button", { name: "削除" }).at(-1) as HTMLElement;
  expect(del).toBeDisabled();
  fireEvent.click(screen.getByRole("switch", { name: "MC サーバに置いたファイルも削除する" }));
  fireEvent.change(screen.getByRole("textbox"), { target: { value: "survival" } });
  expect(del).toBeEnabled();
  fireEvent.click(del);
  await waitFor(() =>
    expect(
      calls.some((c) => c.method === "DELETE" && c.path === "/gateways/survival?purge_files=true"),
    ).toBe(true),
  );
});

test("shows a newer Gateway release", async () => {
  render(<App />);
  expect(await screen.findByText(/新しい版 9.9.9 が出ています/)).toBeInTheDocument();
});

test("switches the language from the settings dialog and saves it in the Gateway", async () => {
  render(<App />);
  await row();
  fireEvent.click(await screen.findByRole("button", { name: "設定" }));
  await dialog("設定");
  fireEvent.click(screen.getByRole("radio", { name: "English" }));
  expect(await screen.findByRole("heading", { name: "Servers" })).toBeInTheDocument();
  expect(calls.find((c) => c.method === "PATCH" && c.path === "/config")?.body).toEqual({
    key: "locale",
    value: "en",
  });
});

test("switches the color theme from the top right", async () => {
  render(<App />);
  const b = await screen.findByRole("button", { name: "カラーテーマ: 自動（システムの設定）" });
  fireEvent.click(b);
  expect(document.documentElement.dataset.theme).toBe("light");
  fireEvent.click(b);
  fireEvent.click(b);
  expect(document.documentElement.dataset.theme).toBeUndefined();
});

test("an empty list shows the large add button and the explanation", async () => {
  mockFetch((c) => (c.path === "/gateways" && c.method === "GET" ? [] : routes(c)));
  render(<App />);
  expect(
    await screen.findByText("MC サーバを登録すると、MOD を配れるようになります。"),
  ).toBeInTheDocument();
  expect(screen.getAllByRole("button", { name: "サーバを登録" })).toHaveLength(2);
});
