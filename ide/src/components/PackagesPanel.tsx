import { Box, Check, Download, PackageOpen, Search, Trash2 } from 'lucide-react'
import { useMemo, useState } from 'react'
import type { PackageInfo } from '../types'

type Props = {
  packages: PackageInfo[]
  busy?: string | null
  onInstall: (name: string) => void
  onRemove: (name: string) => void
}

export function PackagesPanel({ packages, busy, onInstall, onRemove }: Props) {
  const [query, setQuery] = useState('')
  const [category, setCategory] = useState('all')
  const installed = packages.filter((item) => item.installed)
  const categories = useMemo(
    () => ['all', ...Array.from(new Set(packages.map((item) => item.category))).sort()],
    [packages],
  )
  const visible = useMemo(() => {
    const needle = query.trim().toLowerCase()
    return packages
      .filter((item) => category === 'all' || item.category === category)
      .filter(
        (item) =>
          !needle ||
          item.name.toLowerCase().includes(needle) ||
          item.description.toLowerCase().includes(needle),
      )
      .sort((left, right) => {
        if (left.installed !== right.installed) return left.installed ? -1 : 1
        return left.name.localeCompare(right.name)
      })
  }, [packages, query, category])

  return (
    <section className="sidebar-section packages-section">
      <div className="sidebar-heading">
        <span>حزم المشروع</span>
        <span className="muted small">{installed.length} مثبتة</span>
      </div>
      <p className="muted small package-hint">
        بتتكتب في <code>charcoal.toml</code> تحت <code>[dependencies]</code>.
      </p>
      <div className="package-search">
        <Search size={13} />
        <input
          value={query}
          onChange={(event) => setQuery(event.target.value)}
          placeholder="ابحث في 106 حزمة…"
        />
      </div>
      <select
        className="package-filter"
        value={category}
        onChange={(event) => setCategory(event.target.value)}
      >
        {categories.map((item) => (
          <option key={item} value={item}>
            {item === 'all' ? 'كل التصنيفات' : item}
          </option>
        ))}
      </select>
      <div className="package-list">
        {visible.map((item) => (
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
        {visible.length === 0 && (
          <div className="empty-state">
            <PackageOpen size={18} />
            <span>مفيش حزم مطابقة للبحث.</span>
          </div>
        )}
      </div>
    </section>
  )
}
