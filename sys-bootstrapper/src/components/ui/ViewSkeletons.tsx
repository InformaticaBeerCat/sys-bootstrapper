import { ALL_TOOLS } from '../../data/tools'
import { useI18n } from '../../contexts/I18nContext'
import type { Dictionary } from '../../i18n'
import { IconFolderOpen, IconLanguage, IconTable } from '../../icons'
import { Skeleton, SkeletonCard, SkeletonRegion, SkeletonTableRows, SkeletonText } from './Skeleton'

/*
 * Esqueletos de vistas completas, mientras llegan sus datos. Lo que no depende
 * de los datos (encabezado, títulos de panel) se dibuja de verdad, para que al
 * cargar solo cambie el contenido y nada salte de lugar.
 */

type ToolKey = 'apache' | 'nginx' | 'caddy' | 'mysql' | 'postgresql' | 'mongodb'

const TOOL_KEYS: Record<string, { key: ToolKey; columns: number; panel: (t: Dictionary) => string }> = {
  'http-apache': { key: 'apache', columns: 8, panel: (t) => t.httpServer.configurations },
  'http-nginx': { key: 'nginx', columns: 8, panel: (t) => t.httpServer.configurations },
  'http-caddy': { key: 'caddy', columns: 7, panel: (t) => t.httpServer.configurations },
  'db-mysql': { key: 'mysql', columns: 8, panel: () => 'Scripts' },
  'db-postgresql': { key: 'postgresql', columns: 8, panel: () => 'Scripts' },
  'db-mongodb': { key: 'mongodb', columns: 8, panel: () => 'Scripts' }
}

export function hasViewSkeleton(view: string): boolean {
  return view in TOOL_KEYS || view === 'settings'
}

export function ViewSkeleton({ view }: { view: string }) {
  if (view === 'settings') return <SettingsSkeleton />
  if (view in TOOL_KEYS) return <ToolViewSkeleton toolId={view} />
  return null
}

/** Encabezado y tabla de las 6 herramientas (Apache, Nginx, Caddy, MySQL, PostgreSQL, MongoDB). */
function ToolViewSkeleton({ toolId }: { toolId: string }) {
  const { t } = useI18n()
  const tool = ALL_TOOLS.find((item) => item.id === toolId)
  const meta = TOOL_KEYS[toolId]
  if (!tool || !meta) return null

  return (
    <div className="view view-wide view-fluid">
      <div className="tool-header">
        <span
          className="tool-logo"
          style={{ background: `${tool.brandColor}22`, boxShadow: `inset 0 0 0 1px ${tool.brandColor}55` }}
        >
          <tool.Logo size={30} color={tool.brandColor} title="" aria-hidden />
        </span>
        <div>
          <h1 className="view-title">{tool.name}</h1>
          <p className="view-description">{t[meta.key].description}</p>
        </div>
      </div>

      <SkeletonRegion label={t.common.loading}>
        <div className="panel panel-flush">
          <div className="panel-head">
            <h2 className="panel-title">
              <IconTable />
              {meta.panel(t)}
            </h2>
            <div className="comp-row">
              <Skeleton variant="block" width={70} height={22} radius={11} />
              <Skeleton variant="block" width={120} height={28} />
              <Skeleton variant="block" width={70} height={28} />
            </div>
          </div>
          <div className="panel-body">
            <div className="table-wrap">
              <table>
                <thead>
                  <tr>
                    {Array.from({ length: meta.columns }, (_, index) => (
                      <th key={index}>
                        <Skeleton width={index === 0 ? 90 : 50} height={9} />
                      </th>
                    ))}
                  </tr>
                </thead>
                <tbody>
                  <SkeletonTableRows rows={4} columns={meta.columns} />
                </tbody>
              </table>
            </div>
          </div>
        </div>
      </SkeletonRegion>
    </div>
  )
}

function SettingsSkeleton() {
  const { t } = useI18n()
  return (
    <div className="view">
      <div className="view-header">
        <h1 className="view-title">{t.nav.settings}</h1>
        <p className="view-description">{t.settings.description}</p>
      </div>

      <SkeletonRegion label={t.common.loading}>
        <div className="panel">
          <h2 className="panel-title">
            <IconFolderOpen />
            {t.settings.workingDirectory}
          </h2>
          <p className="panel-hint">{t.settings.workingDirectoryHint}</p>
          <div className="field-row">
            <Skeleton variant="block" height={34} style={{ flex: 1 }} />
            <Skeleton variant="block" width={130} height={34} />
          </div>
          <Skeleton width="45%" style={{ marginTop: 12 }} />
        </div>

        <div className="panel">
          <h2 className="panel-title">
            <IconLanguage />
            {t.settings.language}
          </h2>
          <p className="panel-hint">{t.settings.languageHint}</p>
          <Skeleton variant="block" height={34} />
        </div>

        <div className="panel">
          <h2 className="panel-title">{t.settings.configFile}</h2>
          <p className="panel-hint">{t.settings.configFileHint}</p>
          <SkeletonText lines={2} lastWidth="35%" />
        </div>
      </SkeletonRegion>
    </div>
  )
}

/** Pestaña "Resumen" de Red: 4 tarjetas y los paneles de abajo. */
export function NetworkOverviewSkeleton() {
  const { t } = useI18n()
  return (
    <SkeletonRegion label={t.networkView.loading}>
      <div className="cards">
        <SkeletonCard valueWidth="60%" />
        <SkeletonCard valueWidth="45%" />
        <SkeletonCard valueWidth="55%" />
        <SkeletonCard valueWidth="70%" />
      </div>
      <div className="panel">
        <Skeleton width={180} height={13} style={{ marginBottom: 10 }} />
        <Skeleton width="55%" height={10} style={{ marginBottom: 16 }} />
        <SkeletonText lines={3} lastWidth="40%" gap={12} />
      </div>
      <div className="net-grid-2">
        {[0, 1].map((index) => (
          <div className="panel" key={index}>
            <Skeleton width={140} height={13} style={{ marginBottom: 10 }} />
            <Skeleton width="65%" height={10} style={{ marginBottom: 16 }} />
            <SkeletonText lines={5} lastWidth="50%" gap={12} />
          </div>
        ))}
      </div>
    </SkeletonRegion>
  )
}
