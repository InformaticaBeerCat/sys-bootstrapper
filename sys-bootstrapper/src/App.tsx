import { useEffect, useRef, useState } from 'react'
import { Sidebar, type ViewId } from './components/Sidebar'
import { DashboardView } from './components/DashboardView'
import { SettingsView } from './components/SettingsView'
import { AboutView } from './components/AboutView'
import { ApacheView } from './components/apache/ApacheView'
import { NginxView } from './components/nginx/NginxView'
import { CaddyView } from './components/caddy/CaddyView'
import { MySQLView } from './components/mysql/MySQLView'
import { PostgreSQLView } from './components/postgresql/PostgreSQLView'
import { MongoDBView } from './components/mongodb/MongoDBView'
import { NetworkView } from './components/network/NetworkView'
import { TopLoadingBar } from './components/TopLoadingBar'
import { TooltipLayer } from './components/ui/TooltipLayer'
import { ViewSkeleton, hasViewSkeleton } from './components/ui/ViewSkeletons'
import { useI18n } from './contexts/I18nContext'
import { useToast } from './contexts/ToastContext'
import type { AppConfig } from './shared/config'
import type { ApacheServer } from './shared/http-servers/apache'
import type { NginxServer } from './shared/http-servers/nginx'
import type { CaddyServer } from './shared/http-servers/caddy'
import type { MySQLScript } from './shared/databases/mysql'
import type { PostgreSQLScript } from './shared/databases/postgresql'
import type { MongoDBScript } from './shared/databases/mongodb'

interface ViewData {
  config?: AppConfig
  configPath?: string
  defaultWorkingDirectory?: string
  apache?: ApacheServer[]
  nginx?: NginxServer[]
  caddy?: CaddyServer[]
  mysql?: MySQLScript[]
  postgresql?: PostgreSQLScript[]
  mongodb?: MongoDBScript[]
}

/**
 * Trae lo que la vista necesita. Mientras tanto la vista ya está en pantalla
 * con su skeleton (o, en el inicio y en Red, con sus propias zonas de carga).
 */
async function loadViewData(view: ViewId): Promise<ViewData> {
  switch (view) {
    case 'dashboard':
      return { config: await window.sysBootstrapper.config.get() }
    case 'settings': {
      const [config, configPath, defaultWorkingDirectory] = await Promise.all([
        window.sysBootstrapper.config.get(),
        window.sysBootstrapper.config.getPath(),
        window.sysBootstrapper.config.getDefaultWorkingDirectory()
      ])
      return { config, configPath, defaultWorkingDirectory }
    }
    case 'http-apache':
      return { apache: await window.sysBootstrapper.apache.getAll() }
    case 'http-nginx':
      return { nginx: await window.sysBootstrapper.nginx.getAll() }
    case 'http-caddy':
      return { caddy: await window.sysBootstrapper.caddy.getAll() }
    case 'db-mysql':
      return { mysql: await window.sysBootstrapper.mysql.getAll() }
    case 'db-postgresql':
      return { postgresql: await window.sysBootstrapper.postgresql.getAll() }
    case 'db-mongodb':
      return { mongodb: await window.sysBootstrapper.mongodb.getAll() }
    default:
      return {}
  }
}

function renderView(view: ViewId, data: ViewData, ready: boolean, onNavigate: (view: ViewId) => void) {
  // Las herramientas y Ajustes toman sus datos solo al montarse, así que hasta
  // tenerlos se muestra su skeleton en vez de la vista con datos viejos.
  if (!ready && hasViewSkeleton(view)) return <ViewSkeleton view={view} />

  switch (view) {
    case 'dashboard':
      // undefined = todavía cargando la primera vez (el inicio muestra skeleton
      // solo en lo que depende de la configuración).
      return <DashboardView config={ready ? data.config ?? null : data.config} onNavigate={onNavigate} />
    case 'about':
      return <AboutView />
    case 'settings':
      return (
        <SettingsView
          config={data.config ?? null}
          configPath={data.configPath ?? ''}
          defaultWorkingDirectory={data.defaultWorkingDirectory ?? ''}
        />
      )
    case 'http-apache':
      return <ApacheView initialServers={data.apache ?? []} />
    case 'http-nginx':
      return <NginxView initialServers={data.nginx ?? []} />
    case 'http-caddy':
      return <CaddyView initialServers={data.caddy ?? []} />
    case 'db-mysql':
      return <MySQLView initialScripts={data.mysql ?? []} />
    case 'db-postgresql':
      return <PostgreSQLView initialScripts={data.postgresql ?? []} />
    case 'db-mongodb':
      return <MongoDBView initialScripts={data.mongodb ?? []} />
    case 'network':
      // Red carga sus datos por partes y muestra skeleton en cada una.
      return <NetworkView />
    default:
      return <DashboardView config={data.config ?? null} onNavigate={onNavigate} />
  }
}

export default function App() {
  const { t } = useI18n()
  const { showToast } = useToast()
  const [view, setView] = useState<ViewId>('dashboard')
  // La vista cuyos datos ya llegaron; mientras no coincida con `view`, se muestra su skeleton.
  const [readyView, setReadyView] = useState<ViewId | null>(null)
  const [data, setData] = useState<ViewData>({})
  const [navigating, setNavigating] = useState(false)
  // Cada navegación tiene un número; si llega la respuesta de una anterior
  // (el usuario ya se fue a otra vista), se descarta.
  const requestRef = useRef(0)

  async function goTo(next: ViewId) {
    const request = ++requestRef.current
    setView(next)
    setNavigating(true)
    try {
      const result = await loadViewData(next)
      if (request !== requestRef.current) return
      setData((prev) => ({ ...prev, ...result }))
    } catch {
      if (request !== requestRef.current) return
      showToast(t.common.loadViewError, 'danger')
    } finally {
      if (request === requestRef.current) {
        setReadyView(next)
        setNavigating(false)
      }
    }
  }

  useEffect(() => {
    goTo('dashboard')
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [])

  function handleNavigate(next: ViewId) {
    if (next === view) return
    goTo(next)
  }

  return (
    <div className="app-shell">
      <TopLoadingBar active={navigating} />
      <Sidebar active={view} onNavigate={handleNavigate} />
      <main className="content">{renderView(view, data, readyView === view, handleNavigate)}</main>
      <TooltipLayer />
    </div>
  )
}
