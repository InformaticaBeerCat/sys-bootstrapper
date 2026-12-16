import { useCallback, useState } from 'react'
import { SiNginx, SiNginxHex } from '@icons-pack/react-simple-icons'
import type { NginxServer, NginxServerInput } from '../../shared/http-servers/nginx'
import { useI18n } from '../../contexts/I18nContext'
import { useToast } from '../../contexts/ToastContext'
import {
  IconArrowRight,
  IconEdit,
  IconEye,
  IconFolderOpen,
  IconPlus,
  IconTable,
  IconTools,
  IconTrash
} from '../../icons'
import { ConfirmModal } from '../modals/ConfirmModal'
import { NginxConfPreviewModal } from './NginxConfPreviewModal'
import { NginxFormModal } from './NginxFormModal'
import { NginxShowModal } from './NginxShowModal'
import { generateNginxConf } from './generateNginxConf'
import { GeneratedFileCell } from '../tools/GeneratedFileCell'
import { ListCell } from '../tools/ListCell'
import { useGeneratedFiles } from '../tools/useGeneratedFiles'

type FormState = { mode: 'create' } | { mode: 'edit'; server: NginxServer }

interface NginxViewProps {
  initialServers: NginxServer[]
}

export function NginxView({ initialServers }: NginxViewProps) {
  const { showToast } = useToast()
  const { t } = useI18n()
  const [servers, setServers] = useState<NginxServer[]>(initialServers)
  // Lo que generaría hoy cada registro, para comparar con el archivo guardado.
  const generate = useCallback((item: NginxServer) => generateNginxConf(item), [t])
  const { statuses } = useGeneratedFiles(window.sysBootstrapper.nginx, servers, generate)
  const [formState, setFormState] = useState<FormState | null>(null)
  const [showServer, setShowServer] = useState<NginxServer | null>(null)
  const [confServer, setConfServer] = useState<NginxServer | null>(null)
  const [deleteTarget, setDeleteTarget] = useState<NginxServer | null>(null)

  async function handleSave(values: NginxServerInput) {
    try {
      if (formState?.mode === 'edit') {
        const updated = await window.sysBootstrapper.nginx.update(formState.server.id, values)
        setServers(updated)
        showToast(t.httpServer.edited, 'success')
      } else {
        const updated = await window.sysBootstrapper.nginx.add(values)
        setServers(updated)
        showToast(t.httpServer.created, 'success')
      }
      setFormState(null)
    } catch {
      showToast(t.httpServer.saveError, 'danger')
    }
  }

  async function handleDelete() {
    if (!deleteTarget) return
    try {
      const updated = await window.sysBootstrapper.nginx.removeAt(deleteTarget.id)
      setServers(updated)
      showToast(t.httpServer.deleted, 'success')
    } catch {
      showToast(t.httpServer.deleteError, 'danger')
    } finally {
      setDeleteTarget(null)
    }
  }

  async function handleOpenConfigDir() {
    await window.sysBootstrapper.nginx.openConfigDir()
  }

  async function handleFileSaved() {
    setServers(await window.sysBootstrapper.nginx.getAll())
  }

  return (
    <div className="view view-wide view-fluid">
      <div className="tool-header">
        <span className="tool-logo" style={{ background: `${SiNginxHex}22`, boxShadow: `inset 0 0 0 1px ${SiNginxHex}55` }}>
          <SiNginx size={30} color={SiNginxHex} title="" aria-hidden />
        </span>
        <div>
          <h1 className="view-title">Nginx</h1>
          <p className="view-description">{t.nginx.description}</p>
        </div>
      </div>

      <div className="panel panel-flush">
        <div className="panel-head">
          <h2 className="panel-title">
            <IconTable />
            {t.httpServer.configurations}
          </h2>
          <div className="comp-row">
            <span className="badge badge-neutral">{t.common.records(servers.length)}</span>
            <button type="button" className="btn btn-sm" onClick={handleOpenConfigDir}>
              <IconFolderOpen />
              {t.common.openDirectory}
            </button>
            <button type="button" className="btn btn-primary btn-sm" onClick={() => setFormState({ mode: 'create' })}>
              <IconPlus />
              {t.common.new}
            </button>
          </div>
        </div>

        <div className="panel-body">
          <div className="table-wrap">
            <table>
              <thead>
                <tr>
                  <th>{t.httpServer.domains}</th>
                  <th>HTTP</th>
                  <th>HTTPS</th>
                  <th>Path / Proxy</th>
                  <th>SSL</th>
                  <th>Redirect</th>
                  <th>{t.generatedFile.column}</th>
                  <th className="col-actions">{t.common.actions}</th>
                </tr>
              </thead>
              <tbody>
                {servers.length === 0 ? (
                  <tr>
                    <td colSpan={8} className="table-empty">
                      {t.httpServer.empty}
                    </td>
                  </tr>
                ) : (
                  servers.map((server) => (
                    <tr key={server.id}>
                      <td>
                        <ListCell value={server.domains} max={2} />
                      </td>
                      <td>{server.http ? '80' : '—'}</td>
                      <td>{server.https ? '443' : '—'}</td>
                      <td>{server.isProxy ? `http://${server.proxyTarget}` : server.path || '—'}</td>
                      <td>{server.https ? server.ssl : '—'}</td>
                      <td>
                        {server.redirect ? (
                          <>
                            301 <IconArrowRight className="inline-arrow" /> https
                          </>
                        ) : (
                          t.common.no
                        )}
                      </td>
                      <td>
                        <GeneratedFileCell
                          status={statuses[server.id]}
                          revealFile={window.sysBootstrapper.nginx.revealFile}
                        />
                      </td>
                      <td className="col-actions">
                        <div className="row-actions">
                          <button
                            type="button"
                            className="btn btn-xs btn-icon"
                            onClick={() => setShowServer(server)}
                            aria-label={t.common.view}
                            data-tooltip={t.common.view}
                          >
                            <IconEye />
                          </button>
                          <button
                            type="button"
                            className="btn btn-warning btn-xs btn-icon"
                            onClick={() => setFormState({ mode: 'edit', server })}
                            aria-label={t.common.edit}
                            data-tooltip={t.common.edit}
                          >
                            <IconEdit />
                          </button>
                          <button
                            type="button"
                            className="btn btn-xs btn-icon"
                            onClick={() => setConfServer(server)}
                            aria-label={t.common.generate('.conf')}
                            data-tooltip={t.common.generate('.conf')}
                          >
                            <IconTools />
                          </button>
                          <button
                            type="button"
                            className="btn btn-danger btn-xs btn-icon"
                            onClick={() => setDeleteTarget(server)}
                            aria-label={t.httpServer.deleteTitle}
                            data-tooltip={t.httpServer.deleteTitle}
                          >
                            <IconTrash />
                          </button>
                        </div>
                      </td>
                    </tr>
                  ))
                )}
              </tbody>
            </table>
          </div>
        </div>
      </div>

      {formState && (
        <NginxFormModal
          mode={formState.mode}
          initialValues={formState.mode === 'edit' ? formState.server : undefined}
          onCancel={() => setFormState(null)}
          onSave={handleSave}
        />
      )}

      {showServer && <NginxShowModal server={showServer} onClose={() => setShowServer(null)} />}

      {confServer && (
        <NginxConfPreviewModal server={confServer} onClose={() => setConfServer(null)} onSaved={handleFileSaved} />
      )}

      {deleteTarget && (
        <ConfirmModal
          title={t.httpServer.deleteTitle}
          message={t.common.deleteRecordMessage(deleteTarget.domains)}
          confirmLabel={t.common.delete}
          onConfirm={handleDelete}
          onCancel={() => setDeleteTarget(null)}
        />
      )}
    </div>
  )
}
