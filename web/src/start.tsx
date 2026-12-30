import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import './index.css'
import App from './App.tsx'
import { getDefaultStore } from 'jotai'
import { LOCALES, loadCatalog } from './i18n'
import { OfflineNotices } from './components/OfflineNotices'
import { nameMaterialsWith } from './lib/coreMessages'
import { materialsAtom } from './store/materialsAtoms'
import { afterFirstResult, startCore } from './lib/wasm'
import './lib/offline/install'
import { registerOffline } from './lib/offline/serviceWorker'
import { watchStorage } from './lib/offline/storage'
import { seedExampleAtom } from './store/workspaceAtoms'

startCore()

const store = getDefaultStore()
nameMaterialsWith((id) => store.get(materialsAtom).find((m) => m.id === id)?.name)

// Before the first render, so that a first start opens on a finished
// calculation and not on an empty page that fills itself.
store.set(seedExampleAtom)

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <App />
    <OfflineNotices />
  </StrictMode>,
)

// Everything else that is loaded waits for the first result, or it would
// share the line with what that result needs.
void afterFirstResult().then(() => {
  for (const { id } of LOCALES) loadCatalog(id).catch(() => {})
  registerOffline()
  watchStorage()
})
