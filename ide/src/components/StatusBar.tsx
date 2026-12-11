import { AlertTriangle, Boxes, Cpu, GitBranch } from 'lucide-react'

type Props = {
  line: number
  column: number
  diagnostics: number
  packages: number
  version: string
  model: string
}

export function StatusBar({
  line,
  column,
  diagnostics,
  packages,
  version,
  model,
}: Props) {
  return (
    <footer className="statusbar">
      <span>
        <GitBranch size={12} /> main
      </span>
      <span>
        Ln {line}, Col {column}
      </span>
      <span className={diagnostics > 0 ? 'status-error' : ''}>
        <AlertTriangle size={12} /> {diagnostics} مشاكل
      </span>
      <span>
        <Boxes size={12} /> {packages} حزم
      </span>
      <span className="status-spacer" />
      <span>
        <Cpu size={12} /> CharCoal {version}
      </span>
      <span className="status-model">{model}</span>
    </footer>
  )
}
