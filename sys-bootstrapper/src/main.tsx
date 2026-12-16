import './api'
import React from 'react'
import ReactDOM from 'react-dom/client'
import App from './App'
import { I18nProvider } from './contexts/I18nContext'
import { ToastProvider } from './contexts/ToastContext'
import { resolveLocale } from './i18n'
import { initAppearance } from './hooks/useAppearance'
import '@fontsource-variable/inter'
import '@fontsource-variable/jetbrains-mono'
import './styles/theme.css'
import './styles/app.css'

// El tema se aplica antes de todo para no pintar un instante con el equivocado.
initAppearance()

// El menú del clic derecho lo pone cada motor (WebKitGTK ofrece "Atrás" y
// "Recargar", macOS y Windows otros), así que se desactiva salvo en campos de
// texto y sobre texto seleccionado, donde copiar y pegar sí sirve. En
// desarrollo se deja para poder usar "Inspeccionar".
if (!import.meta.env.DEV) {
  document.addEventListener('contextmenu', (event) => {
    const target = event.target as HTMLElement | null
    if (target?.closest('input, textarea, [contenteditable="true"]')) return
    if (window.getSelection()?.toString()) return
    event.preventDefault()
  })
}

// Las fuentes se cargan antes del primer render para no pintar un instante con
// la del sistema. Si fallan, se sigue igual: no deben bloquear la app.
const fontsReady = Promise.all([
  document.fonts.load('400 13px "Inter Variable"'),
  document.fonts.load('600 13px "Inter Variable"'),
  document.fonts.load('400 13px "JetBrains Mono Variable"')
]).catch(() => undefined)

// El idioma se resuelve antes del primer render para no pintar la UI en un idioma y cambiarla al instante.
const configReady = window.sysBootstrapper.config.get().catch(() => null)

Promise.all([configReady, fontsReady]).then(([config]) => {
  ReactDOM.createRoot(document.getElementById('root') as HTMLElement).render(
    <React.StrictMode>
      <I18nProvider initialLocale={resolveLocale(config?.language)}>
        <ToastProvider>
          <App />
        </ToastProvider>
      </I18nProvider>
    </React.StrictMode>
  )
})
