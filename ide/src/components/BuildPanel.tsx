import { Box, Cpu, Globe2, Hammer, Monitor, Smartphone } from 'lucide-react'
import type { BuildResult, BuildTarget } from '../types'

type Props = {
  targets: BuildTarget[]
  selected: string
  busy: boolean
  result?: BuildResult
  onSelect: (id: string) => void
  onBuild: () => void
}

const icons: Record<string, typeof Box> = {
  exe: Monitor,
  linux: Box,
  macapp: Monitor,
  wasm: Cpu,
  web: Globe2,
  apk: Smartphone,
}

export function BuildPanel({
  targets,
  selected,
  busy,
  result,
  onSelect,
  onBuild,
}: Props) {
  const current = targets.find((target) => target.id === selected)

  return (
    <div className="build-panel">
      <div className="sidebar-heading">
        <span>بناء التطبيق</span>
      </div>
      <p className="build-intro">
        اختر هدف البناء. الأهداف الأصلية والويب تنتج تطبيقًا مستقلًا، وAndroid ينشئ
        مشروعًا جاهزًا للبناء.
      </p>

      <div className="build-targets">
        {targets.map((target) => {
          const Icon = icons[target.id] ?? Hammer
          return (
            <button
              key={target.id}
              className={`build-target ${selected === target.id ? 'active' : ''} ${target.available ? '' : 'disabled'}`}
              onClick={() => target.available && onSelect(target.id)}
              disabled={!target.available || busy}
            >
              <span className="build-target-icon">
                <Icon size={18} />
              </span>
              <span className="build-target-text">
                <strong>{target.label_ar}</strong>
                <small>{target.description_ar}</small>
                {!target.available && target.requirement && (
                  <em>{target.requirement}</em>
                )}
              </span>
            </button>
          )
        })}
      </div>

      <button
        className="btn btn-run build-action"
        onClick={onBuild}
        disabled={busy || !current?.available}
      >
        <Hammer size={16} />
        {busy ? 'بيبني…' : `ابنِ ${current?.label_ar ?? ''}`}
      </button>

      {result && (
        <div className={`build-result ${result.ok ? 'ok' : 'bad'}`}>
          <strong>{result.message}</strong>
          <code className="path-box">{result.output_dir}</code>
          <ul>
            {result.files.map((file) => (
              <li key={file}>{file}</li>
            ))}
          </ul>
          {result.log && <pre>{result.log}</pre>}
        </div>
      )}
    </div>
  )
}
