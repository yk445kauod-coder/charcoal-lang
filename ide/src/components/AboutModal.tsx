import { X } from 'lucide-react'

type Props = {
  open: boolean
  version?: string
  onClose: () => void
}

export function AboutModal({ open, version, onClose }: Props) {
  if (!open) return null
  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal about-modal" onClick={(event) => event.stopPropagation()}>
        <div className="modal-head">
          <div>
            <strong>Cortex</strong>
            <span>لغة برمجة كاملة، وأدواتها أصلية</span>
          </div>
          <button className="icon-btn" onClick={onClose} aria-label="إغلاق">
            <X size={18} />
          </button>
        </div>
        <img src="/brand-lockup.svg" alt="Cortex — كورتكس" className="about-logo" />
        <p className="about-name-ar" lang="ar">كورتكس</p>
        <p className="muted small">
          الإصدار {version ?? '…'} · Rust VM · WebAssembly · LSP · DAP
        </p>
      </div>
    </div>
  )
}
