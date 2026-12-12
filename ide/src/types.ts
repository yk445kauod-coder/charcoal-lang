export type Diagnostic = {
  code: string
  severity: 'error' | 'warning'
  message_en: string
  message_ar: string
  file: string
  line: number
  column: number
  end_column: number
  hint?: string | null
}

export type RunResponse = {
  ok: boolean
  output: string
  value?: string | null
  diagnostics: Diagnostic[]
}

export type TreeNode = {
  name: string
  path: string
  kind: 'file' | 'dir'
  children?: TreeNode[]
}

export type OpenFile = {
  path: string
  content: string
  dirty: boolean
}

export type PackageInfo = {
  name: string
  version: string
  description: string
  category: string
  installed: boolean
  installed_version?: string | null
}

export type FrameworkInfo = {
  name: string
  version: string
  description_ar: string
  description_en: string
  dependencies: string[]
}

export type PluginInfo = {
  name: string
  version: string
  description_ar: string
  description_en: string
  hooks: string[]
  configured: boolean
  enabled: boolean
}

export type Health = {
  name: string
  version: string
  root: string
  entry?: string | null
  project?: string | null
  aiConfigured: boolean
  model: string
}

export type BuildTarget = {
  id: string
  label_ar: string
  label_en: string
  description_ar: string
  available: boolean
  requirement?: string | null
}

export type BuildResult = {
  ok: boolean
  target: string
  output_dir: string
  files: string[]
  message: string
  log: string
}

export type ModelInfo = {
  id: string
  label: string
  provider: string
}

export type ChatMessage = {
  role: 'user' | 'assistant' | 'system'
  content: string
}

export type ChatResponse = {
  content: string
  model: string
  provider: string
}
