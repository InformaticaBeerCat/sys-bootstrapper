import type { GeneratedFileState, GeneratedFileStatus } from '../../shared/generated-file'
import { useI18n } from '../../contexts/I18nContext'
import { useToast } from '../../contexts/ToastContext'
import { formatDateTime } from '../../i18n/format'
import { IconAlert, IconCheckCircle, IconCopy, IconFolderOpen, IconXCircle } from '../../icons'
import { Skeleton } from '../ui/Skeleton'

const TONES: Record<GeneratedFileState, string> = {
  none: 'badge-neutral',
  current: 'badge-success',
  outdated: 'badge-warning',
  missing: 'badge-danger'
}

const ICONS: Record<GeneratedFileState, JSX.Element | null> = {
  none: null,
  current: <IconCheckCircle />,
  outdated: <IconAlert />,
  missing: <IconXCircle />
}

interface GeneratedFileCellProps {
  /** undefined mientras se calcula. */
  status: GeneratedFileStatus | undefined
  revealFile: (id: string) => Promise<void>
}

/** Celda "Archivo": estado del último archivo generado y atajos para encontrarlo. */
export function GeneratedFileCell({ status, revealFile }: GeneratedFileCellProps) {
  const { t, locale } = useI18n()
  const { showToast } = useToast()

  if (!status) return <Skeleton width={90} height={18} radius={10} variant="block" />

  const tooltip = [
    t.generatedFile.hint[status.status],
    status.path,
    status.savedAt && t.generatedFile.savedAt(formatDateTime(status.savedAt, locale))
  ]
    .filter(Boolean)
    .join('\n')

  async function handleReveal() {
    if (!status) return
    try {
      await revealFile(status.id)
    } catch (error) {
      showToast(t.generatedFile.revealError(String(error)), 'danger')
    }
  }

  async function handleCopyPath() {
    if (!status?.path) return
    try {
      await navigator.clipboard.writeText(status.path)
      showToast(t.generatedFile.pathCopied, 'success')
    } catch {
      // Portapapeles no disponible: no hay nada útil que mostrar.
    }
  }

  return (
    <div className="file-cell">
      <span className={`badge badge-icon ${TONES[status.status]}`} data-tooltip={tooltip}>
        {ICONS[status.status]}
        {t.generatedFile.status[status.status]}
      </span>
      {status.path && (
        <span className="file-cell-actions">
          <button
            type="button"
            className="btn btn-xs btn-icon"
            onClick={handleReveal}
            aria-label={t.generatedFile.reveal}
            data-tooltip={t.generatedFile.reveal}
          >
            <IconFolderOpen />
          </button>
          <button
            type="button"
            className="btn btn-xs btn-icon"
            onClick={handleCopyPath}
            aria-label={t.generatedFile.copyPath}
            data-tooltip={t.generatedFile.copyPath}
          >
            <IconCopy />
          </button>
        </span>
      )}
    </div>
  )
}
