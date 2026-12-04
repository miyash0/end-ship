import type {
  ChangeRequest,
  ChangeResponse,
  ConfigResponse,
  DetectResponse,
  GatewayDetail,
  GatewaySummary,
  JvmArgsResponse,
  OutdatedItem,
  Preview,
  RegisterRequest,
  RegisterResponse,
  RevisionResponse,
  TokenInfo,
  TokenResponse,
  UntrackedResponse,
  UpdateGatewayRequest,
  UpdateInfo,
  UploadResponse,
} from "@end-ship/api-types";

const BASE = "/admin/api/v1";

export class ApiError extends Error {
  constructor(
    public status: number,
    public code: string,
    message: string,
  ) {
    super(message);
  }
}

async function request<T>(method: string, path: string, body?: unknown, raw?: Blob): Promise<T> {
  const headers: Record<string, string> = { "X-End-Ship": "1" };
  if (body !== undefined) headers["Content-Type"] = "application/json";
  if (raw !== undefined) headers["Content-Type"] = "application/java-archive";
  const r = await fetch(BASE + path, {
    method,
    headers,
    credentials: "same-origin",
    body: raw ?? (body === undefined ? undefined : JSON.stringify(body)),
  });
  const text = await r.text();
  const data = text ? JSON.parse(text) : undefined;
  if (!r.ok)
    throw new ApiError(r.status, data?.code ?? "http", data?.message ?? `HTTP ${r.status}`);
  return data as T;
}

/** URL の #t= の一時トークンをセッションに交換し、URL から消す */
export async function login(): Promise<void> {
  const m = /[#&]t=([^&]+)/.exec(window.location.hash);
  if (!m?.[1]) return;
  history.replaceState(null, "", window.location.pathname + window.location.search);
  await request<void>("POST", "/session", { token: decodeURIComponent(m[1]) });
}

export const api = {
  list: () => request<GatewaySummary[]>("GET", "/gateways"),
  detail: (id: string) => request<GatewayDetail>("GET", `/gateways/${id}`),
  register: (r: RegisterRequest) => request<RegisterResponse>("POST", "/gateways", r),
  update: (id: string, r: UpdateGatewayRequest) =>
    request<GatewaySummary>("PATCH", `/gateways/${id}`, r),
  remove: (id: string, purge: boolean) =>
    request<unknown>("DELETE", `/gateways/${id}?purge_files=${purge}`),
  change: (id: string, r: ChangeRequest) =>
    request<ChangeResponse>("POST", `/gateways/${id}/changes`, r),
  jvmArgs: (id: string) => request<JvmArgsResponse>("GET", `/gateways/${id}/jvm-args`),
  setJvmArgs: (id: string, raw: string) =>
    request<JvmArgsResponse>("PUT", `/gateways/${id}/jvm-args`, { raw }),
  pending: (id: string) => request<Preview>("GET", `/gateways/${id}/pending`),
  publish: (id: string) => request<RevisionResponse>("POST", `/gateways/${id}/publish`),
  discard: (id: string) => request<RevisionResponse>("POST", `/gateways/${id}/discard`),
  rotateToken: (id: string) => request<TokenResponse>("POST", `/gateways/${id}/token`),
  tokenInfo: (id: string) => request<TokenInfo>("GET", `/gateways/${id}/token`),
  detect: (dir: string) => request<DetectResponse>("POST", "/detect", { dir }),
  upload: (file: File) =>
    request<UploadResponse>(
      "POST",
      `/uploads?name=${encodeURIComponent(file.name)}`,
      undefined,
      file,
    ),
  uploadFile: (file: File) =>
    request<UploadResponse>(
      "POST",
      `/uploads?kind=file&name=${encodeURIComponent(file.name)}`,
      undefined,
      file,
    ),
  outdated: (id: string) => request<OutdatedItem[]>("GET", `/gateways/${id}/outdated`),
  untracked: (id: string) => request<UntrackedResponse>("GET", `/gateways/${id}/untracked`),
  restore: (id: string, file: string) =>
    request<unknown>("POST", `/gateways/${id}/untracked/restore`, { file }),
  ignore: (id: string, sha512: string) =>
    request<unknown>("POST", `/gateways/${id}/untracked/ignore`, { sha512 }),
  releaseInfo: () => request<UpdateInfo | null>("GET", "/update"),
  config: () => request<ConfigResponse>("GET", "/config"),
  setConfig: (key: string, value: string) =>
    request<ConfigResponse>("PATCH", "/config", { key, value }),
};
