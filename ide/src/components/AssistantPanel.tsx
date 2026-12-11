import { Bot, Send, Sparkles, User } from 'lucide-react'
import { useState } from 'react'
import type { ChatMessage, ModelInfo } from '../types'

type Props = {
  messages: ChatMessage[]
  models: ModelInfo[]
  model: string
  onModel: (model: string) => void
  busy: boolean
  onSend: (text: string) => void
  onExplain: () => void
}

function MessageBody({ content }: { content: string }) {
  const parts = content.split(/```/g)
  return (
    <div className="message-body">
      {parts.map((part, index) =>
        index % 2 === 1 ? (
          <pre key={index} className="message-code">
            {part.replace(/^[a-zA-Z0-9_-]*\n/, '')}
          </pre>
        ) : (
          <span key={index}>{part}</span>
        ),
      )}
    </div>
  )
}

export function AssistantPanel({
  messages,
  models,
  model,
  onModel,
  busy,
  onSend,
  onExplain,
}: Props) {
  const [text, setText] = useState('')

  const submit = () => {
    const value = text.trim()
    if (!value || busy) return
    onSend(value)
    setText('')
  }

  return (
    <aside className="assistant-panel">
      <div className="assistant-head">
        <div className="assistant-title">
          <span className="assistant-orb">
            <Sparkles size={16} />
          </span>
          <div>
            <strong>مساعد CharCoal</strong>
            <span>موديلات + شرح الأخطاء</span>
          </div>
        </div>
        <select
          className="model-select"
          value={model}
          onChange={(event) => onModel(event.target.value)}
          title="الموديل"
        >
          {models.map((item) => (
            <option key={item.id} value={item.id}>
              {item.label}
            </option>
          ))}
        </select>
      </div>

      <div className="chat-scroll">
        {messages.length === 0 ? (
          <div className="assistant-empty">
            <Bot size={28} />
            <p>اسألني عن الكود، أو خلّيني أشرح لك الأخطاء الحالية.</p>
            <button className="btn btn-ghost" onClick={onExplain}>
              اشرح المشاكل الحالية
            </button>
          </div>
        ) : (
          messages.map((message, index) => (
            <div key={index} className={`chat-message ${message.role}`}>
              <span className="chat-avatar">
                {message.role === 'user' ? <User size={14} /> : <Bot size={14} />}
              </span>
              <MessageBody content={message.content} />
            </div>
          ))
        )}
        {busy && (
          <div className="chat-message assistant">
            <span className="chat-avatar">
              <Bot size={14} />
            </span>
            <div className="typing">
              <span />
              <span />
              <span />
            </div>
          </div>
        )}
      </div>

      <div className="chat-compose">
        <textarea
          value={text}
          onChange={(event) => setText(event.target.value)}
          onKeyDown={(event) => {
            if (event.key === 'Enter' && !event.shiftKey) {
              event.preventDefault()
              submit()
            }
          }}
          placeholder="اكتب سؤالك… (Enter للإرسال)"
          rows={3}
        />
        <button className="send-btn" onClick={submit} disabled={busy || !text.trim()}>
          <Send size={16} />
        </button>
      </div>
    </aside>
  )
}
