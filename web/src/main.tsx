import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import 'katex/dist/katex.min.css'
import './index.css'
import App from './App.tsx'
import { getDefaultStore } from 'jotai'
import { seedExampleAtom } from './store/workspaceAtoms'

// Before the first render, so that a first start opens on a finished
// calculation and not on an empty page that fills itself.
getDefaultStore().set(seedExampleAtom)

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <App />
  </StrictMode>,
)
