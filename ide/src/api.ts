import type {
  BuildResult,
  BuildTarget,
  ChatMessage,
  ChatResponse,
  Diagnostic,
  FrameworkInfo,
  Health,
  ModelInfo,
  PackageInfo,
  PluginInfo,
  RunResponse,
  TreeNode,
} from './types'

let tokenPromise: Promise<string> | null = null

async function sessionToken(): Promise<string> {
  if (!tokenPromise) {
    tokenPromise = fetch('/api/token', { cache: 'no-store' })
      .then(async (response) =>
        response.ok ? ((await response.json()) as { token: string }).token : '',
      )
      .catch(() => '')
  }
  return tokenPromise
}

async function request<T>(url: string, init?: RequestInit): Promise<T> {
  const token = await sessionToken()
  const response = await fetch(url, {
    headers: {
      'content-type': 'application/json',
      ...(token ? { 'x-charcoal-token': token } : {}),
      ...(init?.headers ?? {}),
    },
    ...init,
  })
  const text = await response.text()
  let payload: unknown = null
  try {
    payload = text ? JSON.parse(text) : null
  } catch {
    payload = { error: text }
  }
  if (!response.ok) {
    const message =
      typeof payload === 'object' && payload && 'error' in payload
        ? String((payload as { error: unknown }).error)
        : `HTTP ${response.status}`
    throw new Error(message)
  }
  return payload as T
}

export const api = {
  health: () => request<Health>('/api/health'),
  tree: () => request<TreeNode[]>('/api/tree'),
  file: (path: string) =>
    request<{ path: string; content: string }>(
      `/api/file?path=${encodeURIComponent(path)}`,
    ),
  saveFile: (path: string, content: string) =>
    request<{ ok: boolean }>('/api/file', {
      method: 'PUT',
      body: JSON.stringify({ path, content }),
    }),
  createFile: (path: string, kind: 'file' | 'dir' = 'file') =>
    request<{ ok: boolean }>('/api/file/create', {
      method: 'POST',
      body: JSON.stringify({ path, kind }),
    }),
  deleteFile: (path: string) =>
    request<{ ok: boolean }>(`/api/file?path=${encodeURIComponent(path)}`, {
      method: 'DELETE',
    }),
  manifest: () =>
    request<{
      path: string
      content: string
      manifest: {
        name: string
        version: string
        entry: string
        dependencies: Record<string, string>
      }
    }>('/api/manifest'),
  saveManifest: (content: string) =>
    request<{ ok: boolean }>('/api/manifest', {
      method: 'PUT',
      body: JSON.stringify({ content }),
    }),
  run: (source: string, name: string) =>
    request<RunResponse>('/api/run', {
      method: 'POST',
      body: JSON.stringify({ source, name }),
    }),
  check: (source: string, name: string) =>
    request<RunResponse>('/api/check', {
      method: 'POST',
      body: JSON.stringify({ source, name }),
    }),
  packages: () => request<PackageInfo[]>('/api/packages'),
  installPackage: (name: string, version?: string) =>
    request<{ ok: boolean }>('/api/packages/install', {
      method: 'POST',
      body: JSON.stringify({ name, version }),
    }),
  removePackage: (name: string) =>
    request<{ ok: boolean }>('/api/packages/remove', {
      method: 'POST',
      body: JSON.stringify({ name }),
    }),
  frameworks: () => request<FrameworkInfo[]>('/api/frameworks'),
  plugins: () => request<PluginInfo[]>('/api/plugins'),
  addPlugin: (name: string) =>
    request<{ ok: boolean }>('/api/plugins/add', {
      method: 'POST',
      body: JSON.stringify({ name }),
    }),
  removePlugin: (name: string) =>
    request<{ ok: boolean }>('/api/plugins/remove', {
      method: 'POST',
      body: JSON.stringify({ name }),
    }),
  buildTargets: () => request<BuildTarget[]>('/api/build/targets'),
  build: (target: string, source?: string, name?: string) =>
    request<BuildResult>('/api/build', {
      method: 'POST',
      body: JSON.stringify({ target, source, name }),
    }),
  models: () =>
    request<{ configured: boolean; models: ModelInfo[] }>('/api/ai/models'),
  chat: (messages: ChatMessage[], model: string) =>
    request<ChatResponse>('/api/ai/chat', {
      method: 'POST',
      body: JSON.stringify({ messages, model }),
    }),
}

export function problemSummary(diagnostics: Diagnostic[]): string {
  if (diagnostics.length === 0) return 'لا توجد مشاكل'
  return diagnostics
    .map(
      (diagnostic) =>
        `${diagnostic.code} (${diagnostic.file}:${diagnostic.line}:${diagnostic.column}) ${diagnostic.message_en}`,
    )
    .join('\n')
}
