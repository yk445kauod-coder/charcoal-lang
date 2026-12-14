import { X } from 'lucide-react'

type Props = {
  open: boolean
  version?: string
  logo: string
  onClose: () => void
}

export function AboutModal({ open, version, logo, onClose }: Props) {
  if (!open) return null
  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal about-modal" onClick={(event) => event.stopPropagation()}>
        <div className="modal-head">
          <div>
            <strong>CharCoal</strong>
            <span>لغة برمجة كاملة، وأدواتها أصلية</span>
          </div>
          <button className="icon-btn" onClick={onClose} aria-label="إغلاق">
            <X size={18} />
          </button>
        </div>
        <img src="/logo-light.svg" alt="" className="about-logo" />
        <pre className="welcome-ascii about-ascii" aria-label="CharCoal wordmark">
          {logo}
        </pre>
        <p className="muted small">
          الإصدار {version ?? '…'} · Rust VM · WebAssembly · LSP · DAP
        </p>
      </div>
    </div>
  )
}
