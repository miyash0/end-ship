import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { App } from "./App";

const target = { mc_version: "1.21.1", loader: "fabric", loader_version: "0.16.5" };
const summary = {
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

type Call = { method: string; path: string; body: unknown; headers: Record<string, string> };
let calls: Call[] = [];

function mockFetch(routes: (c: Call) => unknown) {
  calls = [];
  vi.stubGlobal(
    "fetch",
    vi.fn(async (url: string, init: RequestInit) => {
      const c: Call = {
        method: init.method ?? "GET",
        path: url.replace("/admin/api/v1", ""),
        body: init.body ? JSON.parse(init.body as string) : undefined,
        headers: init.headers as Record<string, string>,
      };
      calls.push(c);
      const r = routes(c);
      return new Response(r === undefined ? "" : JSON.stringify(r), { status: 200 });
    }),
  );
}

function routes(c: Call): unknown {
  if (c.path === "/gateways" && c.method === "GET") return [summary];
  if (c.path === "/gateways/survival" && c.method === "GET")
    return { summary, items: [item], revisions: [] };
  if (c.path === "/gateways/survival" && c.method === "PATCH")
    return { ...summary, ...(c.body as object) };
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
  if (c.path === "/gateways/survival/token" && c.method === "GET")
    return { created_at: "2026-11-20T00:00:00Z", last_used_at: null };
  if (c.path === "/gateways/survival/token" && c.method === "POST")
    return { connection_code: "endship://h/survival?token=es_new&tls=1" };
  if (c.path === "/config")
    return { listen: "127.0.0.1:25590", admin_listen: "127.0.0.1:25591", public_url: null };
  return undefined;
}

beforeEach(() => mockFetch(routes));
afterEach(() => vi.unstubAllGlobals());

async function openDetail() {
  render(<App />);
  fireEvent.click(await screen.findByRole("link", { name: "みんなのサバイバル" }));
  await screen.findByRole("heading", { level: 1, name: "みんなのサバイバル" });
}

test("exchanges the one-time token from the URL", async () => {
  window.location.hash = "#t=abc";
  render(<App />);
  await screen.findByText("みんなのサバイバル");
  expect(calls[0]).toMatchObject({ method: "POST", path: "/session", body: { token: "abc" } });
  expect(window.location.hash).toBe("");
  expect(calls.every((c) => c.headers["X-End-Ship"] === "1")).toBe(true);
});

test("adds a mod through the preview without publishing", async () => {
  await openDetail();
  expect(screen.getByText("Sodium")).toBeInTheDocument();
  fireEvent.change(screen.getByRole("textbox", { name: "Modrinth の URL か名前で追加" }), {
    target: { value: "lithium" },
  });
  fireEvent.click(screen.getByRole("button", { name: "追加" }));
  await screen.findByText("Lithium");
  fireEvent.click(screen.getByRole("switch", { name: "すぐに公開する" }));
  fireEvent.click(screen.getByRole("button", { name: "反映" }));
  await waitFor(() =>
    expect(
      calls.some(
        (c) =>
          c.path === "/gateways/survival/changes" &&
          (c.body as { dry_run: boolean }).dry_run === false,
      ),
    ).toBe(true),
  );
  const applied = calls.find(
    (c) => c.path === "/gateways/survival/changes" && !(c.body as { dry_run: boolean }).dry_run,
  );
  expect(applied?.body).toMatchObject({
    publish: false,
    ops: [{ op: "add_modrinth", project: "lithium" }],
  });
});

test("disables the gateway with the toggle", async () => {
  await openDetail();
  fireEvent.click(screen.getByRole("link", { name: "設定" }));
  fireEvent.click(screen.getByRole("switch", { name: "有効" }));
  await waitFor(() => expect(calls.some((c) => c.method === "PATCH")).toBe(true));
  expect(calls.find((c) => c.method === "PATCH")?.body).toMatchObject({ enabled: false });
});

test("rotating the token shows the code once", async () => {
  vi.stubGlobal("confirm", () => true);
  await openDetail();
  fireEvent.click(screen.getByRole("link", { name: "接続" }));
  await act(async () => {
    fireEvent.click(await screen.findByRole("button", { name: "作り直す" }));
  });
  expect(await screen.findByRole("dialog", { name: "接続コード" })).toBeInTheDocument();
  expect(screen.getByRole("textbox", { name: "接続コード" })).toHaveValue(
    "endship://h/survival?token=es_new&tls=1",
  );
});
