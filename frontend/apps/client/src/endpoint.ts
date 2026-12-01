/** Gateway のエンドポイント URL を、接続方式・ホスト・ポート・パスに分けたもの */
export type Endpoint = { scheme: "http" | "https"; host: string; port: string; path: string };

// new URL() は既定のポート（https の 443 など）を消してしまい、入力どおりに戻せないので使わない
const pattern = /^(https?):\/\/(\[[^\]/]+\]|[^:/?#]+)(?::([^/?#]*))?(\/[^?#]*)?$/;

/** 読み取れなければ null。ポートは書かれていたとおりに残し、末尾の / は除く */
export function parseEndpoint(url: string): Endpoint | null {
  const m = pattern.exec(url.trim());
  if (!m) return null;
  const [, scheme, rawHost = "", port = "", rawPath = ""] = m;
  const host = rawHost.startsWith("[") ? rawHost.slice(1, -1) : rawHost;
  if (!host) return null;
  if (port !== "" && !(/^\d+$/.test(port) && Number(port) >= 1 && Number(port) <= 65535))
    return null;
  return {
    scheme: scheme as Endpoint["scheme"],
    host,
    port,
    path: rawPath.replace(/\/+$/, ""),
  };
}

/** ポートが空なら書かない。IPv6 のホストは角括弧で囲む */
export function formatEndpoint(e: Endpoint): string {
  const host = e.host.includes(":") ? `[${e.host}]` : e.host;
  const port = e.port ? `:${e.port}` : "";
  return `${e.scheme}://${host}${port}${e.path}`;
}
