import { Check, Info, Play, Settings, Sparkles } from 'lucide-react'

type Props = {
  project: string
  dirty: boolean
  running: boolean
  onRun: () => void
  onCheck: () => void
  onSettings: () => void
  onAbout: () => void
}

export function TitleBar({
  project,
  dirty,
  running,
  onRun,
  onCheck,
  onSettings,
  onAbout,
}: Props) {
  return (
    <header className="titlebar">
      <div className="brand">
        <img src="/logo-light.svg" alt="CharCoal" className="brand-logo" />
        <div className="brand-text">
          <strong>CharCoal</strong>
          <span>لغة برمجة كاملة، وأدواتها أصلية</span>
        </div>
      </div>

      <div className="titlebar-project">
        <span className="project-dot" />
        <span>{project || 'charcoal-demo'}</span>
        {dirty && <span className="dirty-pill">غير محفوظ</span>}
      </div>

      <div className="titlebar-actions">
        <button className="btn btn-ghost" onClick={onCheck} title="Ctrl+Shift+B">
          <Check size={16} />
          فحص
        </button>
        <button className="btn btn-run" onClick={onRun} disabled={running}>
          <Play size={16} fill="currentColor" />
          {running ? 'بيشغّل…' : 'تشغيل'}
        </button>
        <button className="icon-btn" onClick={onAbout} title="حول CharCoal">
          <Info size={18} />
        </button>
        <button className="icon-btn" onClick={onSettings} title="الإعدادات">
          <Settings size={18} />
        </button>
        <div className="ai-badge" title="مساعد CharCoal">
          <Sparkles size={14} />
          AI
        </div>
      </div>
    </header>
  )
}
