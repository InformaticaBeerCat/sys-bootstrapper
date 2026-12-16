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
import type { AppConfig } from './shared/config'
import type { ApacheServer } from './shared/http-servers/apache'
import type { NginxServer } from './shared/http-servers/nginx'
import type { CaddyServer } from './shared/http-servers/caddy'
import type { MySQLScript } from './shared/databases/mysql'
import type { PostgreSQLScript } from './shared/databases/postgresql'
import type { MongoDBScript } from './shared/databases/mongodb'
import type { NetworkOverview } from './shared/network'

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
  network?: NetworkOverview
}

/** Trae de una sola vez todo lo que la vista destino necesita, antes de mostrarla. */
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
    case 'network':
      return { network: await window.sysBootstrapper.network.getOverview() }
    default:
      return {}
  }
}

function renderView(view: ViewId, data: ViewData, onNavigate: (view: ViewId) => void) {
  switch (view) {
    case 'dashboard':
      return <DashboardView config={data.config ?? null} onNavigate={onNavigate} />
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
      return <NetworkView initialOverview={data.network ?? null} />
    default:
      return <DashboardView config={data.config ?? null} onNavigate={onNavigate} />
  }
}

export default function App() {
  const [view, setView] = useState<ViewId>('dashboard')
  const [data, setData] = useState<ViewData>({})
  const [navigating, setNavigating] = useState(false)
  const navigatingRef = useRef(false)

  async function goTo(next: ViewId) {
    navigatingRef.current = true
    setNavigating(true)
    try {
      const result = await loadViewData(next)
      setData((prev) => ({ ...prev, ...result }))
      setView(next)
    } finally {
      navigatingRef.current = false
      setNavigating(false)
    }
  }

  useEffect(() => {
    goTo('dashboard')
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [])

  function handleNavigate(next: ViewId) {
    if (next === view || navigatingRef.current) return
    goTo(next)
  }

  return (
    <div className="app-shell">
      <TopLoadingBar active={navigating} />
      <Sidebar active={view} onNavigate={handleNavigate} />
      <main className="content">{renderView(view, data, handleNavigate)}</main>
      <TooltipLayer />
    </div>
  )
}
