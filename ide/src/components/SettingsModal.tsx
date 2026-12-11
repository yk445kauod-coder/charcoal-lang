import { Bot, Folder, Keyboard, Server, X } from 'lucide-react'
import type { Health } from '../types'

type Props = {
  open: boolean
  health?: Health
  onClose: () => void
}

export function SettingsModal({ open, health, onClose }: Props) {
  if (!open) return null
  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal" onClick={(event) => event.stopPropagation()}>
        <div className="modal-head">
          <div>
            <strong>إعدادات CharCoal Studio</strong>
            <span>الران تايم، المشروع، والموديلات</span>
          </div>
          <button className="icon-btn" onClick={onClose}>
            <X size={18} />
          </button>
        </div>

        <div className="settings-grid">
          <section className="settings-card">
            <h3>
              <Server size={16} /> الران تايم
            </h3>
            <dl>
              <dt>الإصدار</dt>
              <dd>{health?.version ?? '…'}</dd>
              <dt>حالة الـ API</dt>
              <dd className="ok">متصل</dd>
              <dt>المشروع</dt>
              <dd>{health?.project ?? '…'}</dd>
              <dt>ملف الدخول</dt>
              <dd>{health?.entry ?? 'main.coal'}</dd>
            </dl>
          </section>

          <section className="settings-card">
            <h3>
              <Folder size={16} /> مسار المشروع
            </h3>
            <code className="path-box">{health?.root ?? '…'}</code>
            <p className="muted small">
              غيّر المسار من متغير <code>CHARCOAL_IDE_PROJECT</code> عند تشغيل
              السيرفر.
            </p>
          </section>

          <section className="settings-card">
            <h3>
              <Bot size={16} /> الموديلات
            </h3>
            <dl>
              <dt>الموديل الحالي</dt>
              <dd>{health?.model ?? 'gpt-4o-mini'}</dd>
              <dt>OPENAI_API_KEY</dt>
              <dd className={health?.aiConfigured ? 'ok' : 'warn'}>
                {health?.aiConfigured ? 'متظبط' : 'غير متظبط'}
              </dd>
            </dl>
            <p className="muted small">
              لدعم موديلات OpenAI-compatible، شغّل السيرفر بـ{' '}
              <code>OPENAI_API_KEY</code> واختياري <code>OPENAI_BASE_URL</code> و{' '}
              <code>CHARCOAL_AI_MODEL</code>.
            </p>
          </section>

          <section className="settings-card">
            <h3>
              <Keyboard size={16} /> اختصارات
            </h3>
            <ul className="shortcut-list">
              <li><kbd>Ctrl</kbd> + <kbd>S</kbd> حفظ</li>
              <li><kbd>F5</kbd> تشغيل</li>
              <li><kbd>Ctrl</kbd> + <kbd>Shift</kbd> + <kbd>B</kbd> فحص</li>
              <li><kbd>Ctrl</kbd> + <kbd>Enter</kbd> تشغيل</li>
            </ul>
          </section>
        </div>
      </div>
    </div>
  )
}
