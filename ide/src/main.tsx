import { loader } from '@monaco-editor/react'
import * as monaco from 'monaco-editor'
import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import App from './App.tsx'
import './index.css'

self.MonacoEnvironment = {
  getWorkerUrl: () => '/monaco/editor.worker.js',
}
loader.config({ monaco })

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <App />
  </StrictMode>,
)
