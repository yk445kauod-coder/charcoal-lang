import { Check, Layers, Plus, Puzzle, Trash2 } from 'lucide-react'
import { useState } from 'react'
import type { FrameworkInfo, PluginInfo } from '../types'

type Props = {
  frameworks: FrameworkInfo[]
  plugins: PluginInfo[]
  busy?: string | null
  onAddPlugin: (name: string) => void
  onRemovePlugin: (name: string) => void
}

export function EcosystemPanel({
  frameworks,
  plugins,
  busy,
  onAddPlugin,
  onRemovePlugin,
}: Props) {
  const [tab, setTab] = useState<'frameworks' | 'plugins'>('frameworks')
  return (
    <section className="sidebar-section ecosystem-section">
      <div className="sidebar-heading">
        <span>المنظومة</span>
        <span className="muted small">{plugins.filter((item) => item.configured).length} إضافات</span>
      </div>
      <div className="ecosystem-tabs">
        <button className={tab === 'frameworks' ? 'active' : ''} onClick={() => setTab('frameworks')}>
          <Layers size={13} />
          أطر العمل
        </button>
        <button className={tab === 'plugins' ? 'active' : ''} onClick={() => setTab('plugins')}>
          <Puzzle size={13} />
          الإضافات
        </button>
      </div>
      {tab === 'frameworks' && (
        <div className="package-list">
          {frameworks.map((item) => (
            <article key={item.name} className="package-card">
              <div className="package-card-head">
                <span className="package-icon">
                  <Layers size={14} />
                </span>
                <div>
                  <strong>{item.name}</strong>
                  <span className="package-version">v{item.version}</span>
                </div>
              </div>
              <p>{item.description_ar}</p>
              <p className="ecosystem-deps">
                {item.dependencies.length ? item.dependencies.join(' · ') : 'بدون تبعيات'}
              </p>
            </article>
          ))}
        </div>
      )}
      {tab === 'plugins' && (
        <div className="package-list">
          {plugins.map((item) => (
            <article key={item.name} className={`package-card ${item.configured ? 'installed' : ''}`}>
              <div className="package-card-head">
                <span className="package-icon">
                  {item.configured ? <Check size={14} /> : <Puzzle size={14} />}
                </span>
                <div>
                  <strong>{item.name}</strong>
                  <span className="package-version">v{item.version}</span>
                </div>
              </div>
              <p>{item.description_ar}</p>
              <p className="ecosystem-deps">hooks: {item.hooks.join(', ')}</p>
              <div className="package-actions">
                {item.configured ? (
                  <button
                    className="btn btn-ghost small"
                    disabled={busy === item.name}
                    onClick={() => onRemovePlugin(item.name)}
                  >
                    <Trash2 size={13} />
                    إزالة
                  </button>
                ) : (
                  <button
                    className="btn btn-run small"
                    disabled={busy === item.name}
                    onClick={() => onAddPlugin(item.name)}
                  >
                    <Plus size={13} />
                    تفعيل
                  </button>
                )}
              </div>
            </article>
          ))}
        </div>
      )}
    </section>
  )
}
