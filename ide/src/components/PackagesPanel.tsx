import { Box, Check, Download, PackageOpen, Trash2 } from 'lucide-react'
import type { PackageInfo } from '../types'

type Props = {
  packages: PackageInfo[]
  busy?: string | null
  onInstall: (name: string) => void
  onRemove: (name: string) => void
}

export function PackagesPanel({ packages, busy, onInstall, onRemove }: Props) {
  const installed = packages.filter((item) => item.installed)
  return (
    <section className="sidebar-section packages-section">
      <div className="sidebar-heading">
        <span>حزم المشروع</span>
        <span className="muted small">{installed.length} مثبتة</span>
      </div>
      <p className="muted small package-hint">
        بتتكتب في <code>charcoal.toml</code> تحت <code>[dependencies]</code>.
      </p>
      <div className="package-list">
        {packages.map((item) => (
          <article key={item.name} className={`package-card ${item.installed ? 'installed' : ''}`}>
            <div className="package-card-head">
              <span className="package-icon">
                {item.installed ? <Check size={14} /> : <Box size={14} />}
              </span>
              <div>
                <strong>{item.name}</strong>
                <span className="package-version">v{item.installed_version || item.version}</span>
              </div>
              <span className="package-category">{item.category}</span>
            </div>
            <p>{item.description}</p>
            <div className="package-actions">
              {item.installed ? (
                <button
                  className="btn btn-ghost small"
                  disabled={busy === item.name}
                  onClick={() => onRemove(item.name)}
                >
                  <Trash2 size={13} />
                  إزالة
                </button>
              ) : (
                <button
                  className="btn btn-run small"
                  disabled={busy === item.name}
                  onClick={() => onInstall(item.name)}
                >
                  <Download size={13} />
                  تثبيت
                </button>
              )}
            </div>
          </article>
        ))}
        {packages.length === 0 && (
          <div className="empty-state">
            <PackageOpen size={18} />
            <span>كتالوج الحزم لسه بيتحمّل…</span>
          </div>
        )}
      </div>
    </section>
  )
}
