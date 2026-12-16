import { useI18n } from '../../contexts/I18nContext'

interface ListCellProps {
  /** Lista separada por comas, como se guarda en el registro ("SELECT, INSERT, ..."). */
  value: string
  /** Cuántos elementos se muestran antes del "+N". */
  max?: number
  mono?: boolean
}

/**
 * Lista larga en una celda de tabla: muestra los primeros elementos y un "+N"
 * con la lista completa en el tooltip, en vez de un bloque de texto que estira la fila.
 */
export function ListCell({ value, max = 3, mono = false }: ListCellProps) {
  const { t } = useI18n()
  const items = value
    .split(',')
    .map((item) => item.trim())
    .filter(Boolean)

  if (items.length === 0) return <span className="text-muted">—</span>

  const visible = items.slice(0, max)
  const hidden = items.length - visible.length

  return (
    <span className={`list-cell${mono ? ' mono' : ''}`}>
      {visible.join(', ')}
      {hidden > 0 && (
        <span className="badge badge-neutral list-cell-more" data-tooltip={items.join(', ')}>
          {t.common.more(hidden)}
        </span>
      )}
    </span>
  )
}
