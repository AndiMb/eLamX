// First the language, then the app. The app's modules name the example's
// material and laminate while they load, so they cannot be loaded before there
// are words for it - and one language is all a start has to wait for.
import './lib/plainHttp'
import { initialLocale, loadCatalog } from './i18n'

async function begin() {
  await loadCatalog(initialLocale)
  await import('./start.tsx')
}

begin().catch((error: unknown) => {
  console.error(error)
  // No catalog and no app to say it with.
  document.getElementById('root')!.textContent =
    'eLamX konnte nicht geladen werden. Bitte die Seite neu laden. – eLamX could not be loaded. Please reload the page.'
})
