import { AlertTriangle, CheckCircle2, Terminal, XCircle } from 'lucide-react'
import type { Diagnostic } from '../types'

type Tab = 'output' | 'problems'

type Props = {
  tab: Tab
  onTab: (tab: Tab) => void
  output: string
  diagnostics: Diagnostic[]
  running: boolean
  onProblemClick: (diagnostic: Diagnostic) => void
}

export function BottomPanel({
  tab,
  onTab,
  output,
  diagnostics,
  running,
  onProblemClick,
}: Props) {
  return (
    <section className="bottom-panel">
      <div className="panel-tabs">
        <button
          className={`panel-tab ${tab === 'output' ? 'active' : ''}`}
          onClick={() => onTab('output')}
        >
          <Terminal size={14} />
          المخرجات
        </button>
        <button
          className={`panel-tab ${tab === 'problems' ? 'active' : ''}`}
          onClick={() => onTab('problems')}
        >
          <AlertTriangle size={14} />
          المشاكل
          {diagnostics.length > 0 && (
            <span className="count-badge error">{diagnostics.length}</span>
          )}
        </button>
        <div className="panel-spacer" />
        {running ? (
          <span className="panel-status running">بيشغّل…</span>
        ) : (
          <span className="panel-status">جاهز</span>
        )}
      </div>

      {tab === 'output' ? (
        <pre className="output-console">
          {output || '// اضغط تشغيل أو فحص لبدء التنفيذ\n'}
        </pre>
      ) : (
        <div className="problems-list">
          {diagnostics.length === 0 ? (
            <div className="empty-state">
              <CheckCircle2 size={18} />
              <span>لا توجد مشاكل. الكود نظيف.</span>
            </div>
          ) : (
            diagnostics.map((diagnostic, index) => (
              <button
                key={`${diagnostic.code}-${index}`}
                className="problem-row"
                onClick={() => onProblemClick(diagnostic)}
              >
                {diagnostic.severity === 'error' ? (
                  <XCircle size={16} className="problem-icon error" />
                ) : (
                  <AlertTriangle size={16} className="problem-icon warning" />
                )}
                <span className="problem-code">{diagnostic.code}</span>
                <span className="problem-message">{diagnostic.message_en}</span>
                <span className="problem-location">
                  {diagnostic.file && diagnostic.file !== '<editor>'
                    ? `${diagnostic.file}:`
                    : ''}
                  {diagnostic.line}:{diagnostic.column}
                </span>
              </button>
            ))
          )}
        </div>
      )}
    </section>
  )
}
