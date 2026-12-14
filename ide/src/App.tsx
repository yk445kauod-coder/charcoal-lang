import Editor, { type OnMount } from '@monaco-editor/react'
import type { Monaco } from '@monaco-editor/react'
import type { editor } from 'monaco-editor'
import { Bot, Files, Hammer, Layers, Package, Sparkles, X } from 'lucide-react'
import { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import { api, problemSummary } from './api'
import charcoalLogo from './assets/charcoal-logo.txt?raw'
import { AboutModal } from './components/AboutModal'
import { AssistantPanel } from './components/AssistantPanel'
import { BottomPanel } from './components/BottomPanel'
import { BuildPanel } from './components/BuildPanel'
import { EcosystemPanel } from './components/EcosystemPanel'
import { FileTree } from './components/FileTree'
import { PackagesPanel } from './components/PackagesPanel'
import { SettingsModal } from './components/SettingsModal'
import { StatusBar } from './components/StatusBar'
import { TitleBar } from './components/TitleBar'
import { registerCharcoal } from './lib/charcoalLanguage'
import type {
  BuildResult,
  BuildTarget,
  ChatMessage,
  Diagnostic,
  FrameworkInfo,
  Health,
  ModelInfo,
  OpenFile,
  PackageInfo,
  PluginInfo,
  TreeNode,
} from './types'

type Sidebar = 'files' | 'packages' | 'ecosystem' | 'build' | 'assistant'
type BottomTab = 'output' | 'problems'

function languageFor(path: string) {
  if (path.endsWith('.coal')) return 'charcoal'
  if (path.endsWith('.toml')) return 'ini'
  if (path.endsWith('.json')) return 'json'
  if (path.endsWith('.md')) return 'markdown'
  return 'plaintext'
}

function findFile(nodes: TreeNode[], path: string): TreeNode | undefined {
  for (const node of nodes) {
    if (node.path === path) return node
    if (node.children) {
      const found = findFile(node.children, path)
      if (found) return found
    }
  }
  return undefined
}

export default function App() {
  const [health, setHealth] = useState<Health>()
  const [tree, setTree] = useState<TreeNode[]>([])
  const [openFiles, setOpenFiles] = useState<OpenFile[]>([])
  const [activePath, setActivePath] = useState<string>()
  const [diagnostics, setDiagnostics] = useState<Diagnostic[]>([])
  const [output, setOutput] = useState('')
  const [running, setRunning] = useState(false)
  const [bottomTab, setBottomTab] = useState<BottomTab>('output')
  const [sidebar, setSidebar] = useState<Sidebar>('files')
  const [assistantOpen, setAssistantOpen] = useState(true)
  const [packages, setPackages] = useState<PackageInfo[]>([])
  const [packageBusy, setPackageBusy] = useState<string | null>(null)
  const [frameworks, setFrameworks] = useState<FrameworkInfo[]>([])
  const [pluginList, setPluginList] = useState<PluginInfo[]>([])
  const [pluginBusy, setPluginBusy] = useState<string | null>(null)
  const [buildTargets, setBuildTargets] = useState<BuildTarget[]>([])
  const [buildTarget, setBuildTarget] = useState('web')
  const [buildBusy, setBuildBusy] = useState(false)
  const [buildResult, setBuildResult] = useState<BuildResult>()
  const [models, setModels] = useState<ModelInfo[]>([])
  const [model, setModel] = useState('local')
  const [messages, setMessages] = useState<ChatMessage[]>([])
  const [aiBusy, setAiBusy] = useState(false)
  const [settingsOpen, setSettingsOpen] = useState(false)
  const [aboutOpen, setAboutOpen] = useState(false)
  const [toast, setToast] = useState('')
  const [cursor, setCursor] = useState({ line: 1, column: 1 })
  const [connectionError, setConnectionError] = useState('')

  const editorRef = useRef<editor.IStandaloneCodeEditor | null>(null)
  const monacoRef = useRef<Monaco | null>(null)
  const toastTimer = useRef<number | undefined>(undefined)
  const openFilesRef = useRef<OpenFile[]>([])

  useEffect(() => {
    openFilesRef.current = openFiles
  }, [openFiles])

  const activeFile = useMemo(
    () => openFiles.find((file) => file.path === activePath),
    [openFiles, activePath],
  )

  const notify = useCallback((text: string) => {
    setToast(text)
    window.clearTimeout(toastTimer.current)
    toastTimer.current = window.setTimeout(() => setToast(''), 2600)
  }, [])

  const refreshTree = useCallback(async () => {
    setTree(await api.tree())
  }, [])

  const refreshPackages = useCallback(async () => {
    setPackages(await api.packages())
  }, [])

  const refreshEcosystem = useCallback(async () => {
    const [nextFrameworks, nextPlugins] = await Promise.all([
      api.frameworks(),
      api.plugins(),
    ])
    setFrameworks(nextFrameworks)
    setPluginList(nextPlugins)
  }, [])

  const openFile = useCallback(
    async (path: string) => {
      setActivePath(path)
      if (openFilesRef.current.some((file) => file.path === path)) return
      try {
        const file = await api.file(path)
        setOpenFiles((files) =>
          files.some((item) => item.path === file.path)
            ? files
            : [
                ...files,
                { path: file.path, content: file.content, dirty: false },
              ],
        )
      } catch (error) {
        notify(String(error))
      }
    },
    [notify],
  )

  useEffect(() => {
    let alive = true
    Promise.all([
      api.health(),
      api.tree(),
      api.packages(),
      api.models(),
      api.frameworks(),
      api.plugins(),
      api.buildTargets().catch(() => []),
    ])
      .then(([nextHealth, nextTree, nextPackages, nextModels, nextFrameworks, nextPlugins, nextBuildTargets]) => {
        if (!alive) return
        setHealth(nextHealth)
        setTree(nextTree)
        setPackages(nextPackages)
        setModels(nextModels.models)
        setFrameworks(nextFrameworks)
        setPluginList(nextPlugins)
        setBuildTargets(nextBuildTargets)
        const preferredTarget =
          nextBuildTargets.find((target) => target.id === 'web' && target.available) ??
          nextBuildTargets.find((target) => target.available)
        if (preferredTarget) setBuildTarget(preferredTarget.id)
        setModel(nextModels.models[0]?.id ?? 'local')
        const entry = nextHealth.entry ?? 'main.coal'
        const path = findFile(nextTree, entry)
          ? entry
          : findFile(nextTree, 'main.coal')?.path
        if (path) void openFile(path)
      })
      .catch((error) => {
        if (alive) setConnectionError(String(error))
      })
    return () => {
      alive = false
    }
  }, [openFile])

  useEffect(() => {
    const monaco = monacoRef.current
    const model = editorRef.current?.getModel()
    if (!monaco || !model) return
    monaco.editor.setModelMarkers(
      model,
      'charcoal',
      diagnostics.map((diagnostic) => ({
        startLineNumber: diagnostic.line,
        startColumn: diagnostic.column,
        endLineNumber: diagnostic.line,
        endColumn: Math.max(diagnostic.column + 1, diagnostic.end_column),
        message: `${diagnostic.code}: ${diagnostic.message_en}\n${diagnostic.message_ar}`,
        severity:
          diagnostic.severity === 'error'
            ? monaco.MarkerSeverity.Error
            : monaco.MarkerSeverity.Warning,
      })),
    )
  }, [diagnostics, activePath])

  const updateContent = (value: string | undefined) => {
    if (!activePath) return
    setOpenFiles((files) =>
      files.map((file) =>
        file.path === activePath
          ? { ...file, content: value ?? '', dirty: true }
          : file,
      ),
    )
  }

  const saveActive = useCallback(async () => {
    const file = openFiles.find((item) => item.path === activePath)
    if (!file) return
    try {
      await api.saveFile(file.path, file.content)
      setOpenFiles((files) =>
        files.map((item) =>
          item.path === file.path ? { ...item, dirty: false } : item,
        ),
      )
      notify(`تم حفظ ${file.path}`)
      void refreshTree()
    } catch (error) {
      notify(String(error))
    }
  }, [activePath, notify, openFiles, refreshTree])

  const runActive = useCallback(async () => {
    const file = openFiles.find((item) => item.path === activePath)
    if (!file) {
      notify('افتح ملف CharCoal الأول')
      return
    }
    setRunning(true)
    setBottomTab('output')
    setOutput('')
    try {
      const result = await api.run(file.content, file.path)
      setOutput(
        `${result.output}${result.output && !result.output.endsWith('\n') ? '\n' : ''}[process exited ${result.ok ? 0 : 1}]`,
      )
      setDiagnostics(result.diagnostics)
      if (!result.ok) setBottomTab('problems')
    } catch (error) {
      setOutput(String(error))
      setBottomTab('problems')
    } finally {
      setRunning(false)
    }
  }, [activePath, notify, openFiles])

  const checkActive = useCallback(async () => {
    const file = openFiles.find((item) => item.path === activePath)
    if (!file) {
      notify('افتح ملف CharCoal الأول')
      return
    }
    setRunning(true)
    try {
      const result = await api.check(file.content, file.path)
      setDiagnostics(result.diagnostics)
      setBottomTab(result.ok ? 'output' : 'problems')
      setOutput(
        result.ok
          ? `✓ ${file.path}: لا توجد مشاكل\n`
          : `${result.diagnostics.length} مشكلة في ${file.path}\n`,
      )
    } catch (error) {
      setOutput(String(error))
      setBottomTab('problems')
    } finally {
      setRunning(false)
    }
  }, [activePath, notify, openFiles])

  const runBuild = useCallback(async () => {
    const target = buildTargets.find((item) => item.id === buildTarget)
    if (!target?.available) {
      notify(target?.requirement ?? 'هدف البناء غير متاح')
      return
    }
    const file = activeFile?.path.endsWith('.coal') ? activeFile : undefined
    setBuildBusy(true)
    setBottomTab('output')
    setOutput(`بيبني ${target.label_ar}…\n`)
    try {
      const result = await api.build(buildTarget, file?.content, file?.path)
      setBuildResult(result)
      setOutput(
        `${result.message}\n\n${result.files.map((item) => `• ${item}`).join('\n')}\n${result.log ? `\n${result.log}` : ''}`,
      )
      await refreshTree()
      notify(result.message)
    } catch (error) {
      setBuildResult(undefined)
      setOutput(String(error))
      setBottomTab('problems')
      notify(String(error))
    } finally {
      setBuildBusy(false)
    }
  }, [activeFile, buildTarget, buildTargets, notify, refreshTree])

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      const command = event.ctrlKey || event.metaKey
      if (command && event.key.toLowerCase() === 's') {
        event.preventDefault()
        void saveActive()
      }
      if (event.key === 'F5' || (command && event.key === 'Enter')) {
        event.preventDefault()
        void runActive()
      }
      if (command && event.shiftKey && event.key.toLowerCase() === 'b') {
        event.preventDefault()
        void checkActive()
      }
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  }, [checkActive, runActive, saveActive])

  const closeTab = (path: string) => {
    const file = openFiles.find((item) => item.path === path)
    if (file?.dirty && !window.confirm(`حفظ ${path} قبل الإغلاق؟`)) {
      return
    }
    setOpenFiles((files) => files.filter((item) => item.path !== path))
    if (activePath === path) {
      const next = openFiles.find((item) => item.path !== path)
      setActivePath(next?.path)
    }
  }

  const createEntry = async (kind: 'file' | 'dir') => {
    const path = window.prompt(
      kind === 'dir' ? 'اسم المجلد الجديد:' : 'مسار الملف الجديد:',
    )
    if (!path) return
    try {
      await api.createFile(path, kind)
      await refreshTree()
      if (kind === 'file') void openFile(path)
      notify(kind === 'dir' ? 'تم إنشاء المجلد' : 'تم إنشاء الملف')
    } catch (error) {
      notify(String(error))
    }
  }

  const deleteEntry = async (path: string) => {
    if (!window.confirm(`حذف ${path}؟`)) return
    try {
      await api.deleteFile(path)
      setOpenFiles((files) => files.filter((item) => item.path !== path))
      if (activePath === path) setActivePath(undefined)
      await refreshTree()
      notify('تم الحذف')
    } catch (error) {
      notify(String(error))
    }
  }

  const installPackage = async (name: string) => {
    setPackageBusy(name)
    try {
      await api.installPackage(name)
      await Promise.all([refreshPackages(), refreshTree()])
      if (openFiles.some((file) => file.path === 'charcoal.toml')) {
        const manifest = await api.file('charcoal.toml')
        setOpenFiles((files) =>
          files.map((file) =>
            file.path === 'charcoal.toml' && !file.dirty
              ? { ...file, content: manifest.content }
              : file,
          ),
        )
      }
      notify(`تم تثبيت ${name}`)
    } catch (error) {
      notify(String(error))
    } finally {
      setPackageBusy(null)
    }
  }

  const removePackage = async (name: string) => {
    setPackageBusy(name)
    try {
      await api.removePackage(name)
      await Promise.all([refreshPackages(), refreshTree()])
      notify(`تمت إزالة ${name}`)
    } catch (error) {
      notify(String(error))
    } finally {
      setPackageBusy(null)
    }
  }

  const addPlugin = async (name: string) => {
    setPluginBusy(name)
    try {
      await api.addPlugin(name)
      await Promise.all([refreshEcosystem(), refreshTree()])
      notify(`تم تفعيل ${name}`)
    } catch (error) {
      notify(String(error))
    } finally {
      setPluginBusy(null)
    }
  }

  const removePlugin = async (name: string) => {
    setPluginBusy(name)
    try {
      await api.removePlugin(name)
      await Promise.all([refreshEcosystem(), refreshTree()])
      notify(`تمت إزالة ${name}`)
    } catch (error) {
      notify(String(error))
    } finally {
      setPluginBusy(null)
    }
  }

  const sendMessage = async (text: string) => {
    const context = activeFile
      ? `File: ${activeFile.path}\n\n\`\`\`\n${activeFile.content}\n\`\`\`\n\nDiagnostics:\n${problemSummary(diagnostics)}`
      : ''
    const userMessage: ChatMessage = { role: 'user', content: text }
    const next = [...messages, userMessage]
    setMessages(next)
    setAiBusy(true)
    try {
      const result = await api.chat(
        [
          ...messages,
          {
            role: 'user',
            content: `${context}\n\nRequest:\n${text}`,
          },
        ],
        model,
      )
      setMessages([...next, { role: 'assistant', content: result.content }])
    } catch (error) {
      setMessages([
        ...next,
        {
          role: 'assistant',
          content: `مش قادر أوصل للموديل: ${String(error)}`,
        },
      ])
    } finally {
      setAiBusy(false)
    }
  }

  const explainProblems = () => {
    if (diagnostics.length === 0) {
      void sendMessage('راجع الكود الحالي واقترح تحسينات.')
    } else {
      void sendMessage('اشرح لي الأخطاء الحالية بالتفصيل وإزاي أصلحها.')
    }
  }

  const onMount: OnMount = (mountedEditor, monaco) => {
    editorRef.current = mountedEditor
    monacoRef.current = monaco
    mountedEditor.onDidChangeCursorPosition((event) => {
      setCursor({
        line: event.position.lineNumber,
        column: event.position.column,
      })
    })
    mountedEditor.focus()
  }

  const installedCount = packages.filter((item) => item.installed).length
  const projectName = health?.project ?? 'charcoal-demo'

  return (
    <div className="app">
      <TitleBar
        project={projectName}
        dirty={Boolean(activeFile?.dirty)}
        running={running}
        onRun={() => void runActive()}
        onCheck={() => void checkActive()}
        onSettings={() => setSettingsOpen(true)}
        onAbout={() => setAboutOpen(true)}
      />

      {connectionError && (
        <div className="connection-banner">
          مش قادر أوصل لسيرفر CharCoal: {connectionError}
        </div>
      )}

      <div className="workspace">
        <nav className="activitybar">
          <button
            className={`activity ${sidebar === 'files' ? 'active' : ''}`}
            onClick={() => {
              setSidebar('files')
              setAssistantOpen(false)
            }}
            title="الملفات"
          >
            <Files size={20} />
          </button>
          <button
            className={`activity ${sidebar === 'packages' ? 'active' : ''}`}
            onClick={() => {
              setSidebar('packages')
              setAssistantOpen(false)
            }}
            title="الحزم"
          >
            <Package size={20} />
          </button>
          <button
            className={`activity ${sidebar === 'ecosystem' ? 'active' : ''}`}
            onClick={() => {
              setSidebar('ecosystem')
              setAssistantOpen(false)
            }}
            title="أطر العمل والإضافات"
          >
            <Layers size={20} />
          </button>
          <button
            className={`activity ${sidebar === 'build' ? 'active' : ''}`}
            onClick={() => {
              setSidebar('build')
              setAssistantOpen(false)
            }}
            title="بناء التطبيق"
          >
            <Hammer size={20} />
          </button>
          <button
            className={`activity ${assistantOpen ? 'active' : ''}`}
            onClick={() => setAssistantOpen((value) => !value)}
            title="المساعد"
          >
            <Sparkles size={20} />
          </button>
          <div className="activity-spacer" />
          <button
            className="activity"
            onClick={() => setSidebar('assistant')}
            title="المساعد"
          >
            <Bot size={20} />
          </button>
        </nav>

        <aside className="sidebar">
          {sidebar === 'files' && (
            <FileTree
              tree={tree}
              activePath={activePath}
              onOpen={(path) => void openFile(path)}
              onCreate={(kind) => void createEntry(kind)}
              onDelete={(path) => void deleteEntry(path)}
            />
          )}
          {sidebar === 'packages' && (
            <PackagesPanel
              packages={packages}
              busy={packageBusy}
              onInstall={(name) => void installPackage(name)}
              onRemove={(name) => void removePackage(name)}
            />
          )}
          {sidebar === 'ecosystem' && (
            <EcosystemPanel
              frameworks={frameworks}
              plugins={pluginList}
              busy={pluginBusy}
              onAddPlugin={(name) => void addPlugin(name)}
              onRemovePlugin={(name) => void removePlugin(name)}
            />
          )}
          {sidebar === 'build' && (
            <BuildPanel
              targets={buildTargets}
              selected={buildTarget}
              busy={buildBusy}
              result={buildResult}
              onSelect={setBuildTarget}
              onBuild={() => void runBuild()}
            />
          )}
          {sidebar === 'assistant' && (
            <div className="sidebar-hint">
              <Sparkles size={18} />
              <p>المساعد في اللوحة اليمين. اسأله عن الكود أو الأخطاء.</p>
            </div>
          )}
        </aside>

        <main className="editor-area">
          <div className="tabs">
            {openFiles.map((file) => (
              <button
                key={file.path}
                className={`tab ${file.path === activePath ? 'active' : ''}`}
                onClick={() => setActivePath(file.path)}
              >
                <span className={`tab-dot ${file.dirty ? 'dirty' : ''}`} />
                {file.path}
                <span
                  className="tab-close"
                  role="button"
                  tabIndex={0}
                  onClick={(event) => {
                    event.stopPropagation()
                    closeTab(file.path)
                  }}
                  onKeyDown={(event) => {
                    if (event.key === 'Enter') closeTab(file.path)
                  }}
                >
                  <X size={13} />
                </span>
              </button>
            ))}
            {openFiles.length === 0 && (
              <span className="tabs-empty">لا ملفات مفتوحة</span>
            )}
          </div>

          <div className="editor-wrap">
            {activeFile ? (
              <Editor
                path={activeFile.path}
                language={languageFor(activeFile.path)}
                theme="charcoal"
                value={activeFile.content}
                onChange={updateContent}
                beforeMount={(monaco) => registerCharcoal(monaco)}
                onMount={onMount}
                options={{
                  minimap: { enabled: false },
                  fontFamily:
                    "'JetBrains Mono', 'Fira Code', 'Cascadia Code', monospace",
                  fontSize: 14,
                  lineHeight: 22,
                  padding: { top: 18, bottom: 18 },
                  automaticLayout: true,
                  smoothScrolling: true,
                  cursorBlinking: 'smooth',
                  renderLineHighlight: 'all',
                  scrollBeyondLastLine: false,
                  tabSize: 2,
                  bracketPairColorization: { enabled: true },
                  guides: { bracketPairs: true, indentation: true },
                  suggest: { showKeywords: true },
                }}
              />
            ) : (
              <div className="welcome">
                <img src="/logo-light.svg" alt="" className="welcome-logo" />
                <h1>CharCoal</h1>
                <pre className="welcome-ascii" aria-hidden="true">
                  {charcoalLogo}
                </pre>
                <p>
                  لغة برمجة كاملة بأدوات أصلية: محرر، رانتايم، حزم، بناء، ومساعد
                  موديلات.
                </p>
                <div className="welcome-actions">
                  <button
                    className="btn btn-run"
                    onClick={() => activePath && void runActive()}
                  >
                    شغّل الملف الحالي
                  </button>
                  <button
                    className="btn btn-ghost"
                    onClick={() => void openFile('main.coal')}
                  >
                    افتح main.coal
                  </button>
                  <button
                    className="btn btn-ghost"
                    onClick={() => {
                      setOutput(`${charcoalLogo}\nCharCoal ${health?.version ?? ''}`)
                      setBottomTab('output')
                    }}
                  >
                    الشعار
                  </button>
                </div>
                <div className="welcome-grid">
                  <span>Monaco + CharCoal syntax</span>
                  <span>Runtime diagnostics</span>
                  <span>Native builds</span>
                  <span>Web + WASM + APK</span>
                </div>
              </div>
            )}
          </div>

          <BottomPanel
            tab={bottomTab}
            onTab={setBottomTab}
            output={output}
            diagnostics={diagnostics}
            running={running}
            onProblemClick={async (diagnostic) => {
              setBottomTab('problems')
              if (diagnostic.file && diagnostic.file !== activePath) {
                await openFile(diagnostic.file)
              }
              window.setTimeout(() => {
                editorRef.current?.setPosition({
                  lineNumber: diagnostic.line,
                  column: diagnostic.column,
                })
                editorRef.current?.revealPositionInCenter({
                  lineNumber: diagnostic.line,
                  column: diagnostic.column,
                })
                editorRef.current?.focus()
              }, 40)
            }}
          />
        </main>

        {assistantOpen && (
          <AssistantPanel
            messages={messages}
            models={models}
            model={model}
            onModel={setModel}
            busy={aiBusy}
            onSend={(text) => void sendMessage(text)}
            onExplain={explainProblems}
          />
        )}
      </div>

      <StatusBar
        line={cursor.line}
        column={cursor.column}
        diagnostics={diagnostics.length}
        packages={installedCount}
        version={health?.version ?? '0.1.0'}
        model={model}
      />

      <AboutModal
        open={aboutOpen}
        version={health?.version}
        logo={charcoalLogo}
        onClose={() => setAboutOpen(false)}
      />

      <SettingsModal
        open={settingsOpen}
        health={health}
        onClose={() => setSettingsOpen(false)}
      />

      {toast && <div className="toast">{toast}</div>}
    </div>
  )
}
