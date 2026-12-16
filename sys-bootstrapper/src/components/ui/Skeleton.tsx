import type { CSSProperties, ReactNode } from 'react'

/*
 * Piezas de skeleton loading: bloques grises con un brillo que avanza, con la
 * forma del contenido que todavía no llega. Se arman vistas completas con
 * ellas (ver ViewSkeleton) o se usan sueltas dentro de un panel que carga.
 */

type Size = number | string

interface SkeletonProps {
  width?: Size
  height?: Size
  /** 'text' sigue el alto de la línea; 'circle' es redondo; 'block' es un rectángulo. */
  variant?: 'text' | 'block' | 'circle'
  radius?: Size
  className?: string
  style?: CSSProperties
}

export function Skeleton({ width, height, variant = 'text', radius, className, style }: SkeletonProps) {
  return (
    <span
      aria-hidden="true"
      className={`skeleton skeleton-${variant}${className ? ` ${className}` : ''}`}
      style={{ width, height, borderRadius: radius, ...style }}
    />
  )
}

/** Varias líneas de texto; la última más corta, como un párrafo real. */
export function SkeletonText({ lines = 2, lastWidth = '60%', gap = 8 }: { lines?: number; lastWidth?: Size; gap?: number }) {
  return (
    <span className="skeleton-lines" style={{ gap }} aria-hidden="true">
      {Array.from({ length: lines }, (_, index) => (
        <Skeleton key={index} width={index === lines - 1 && lines > 1 ? lastWidth : '100%'} />
      ))}
    </span>
  )
}

// Anchos que se repiten por fila para que la tabla no se vea como una grilla perfecta.
const CELL_WIDTHS = ['72%', '48%', '86%', '58%', '40%', '66%', '52%', '78%']

/** Filas de tabla con celdas de skeleton, para meter dentro de un <tbody>. */
export function SkeletonTableRows({ rows = 5, columns }: { rows?: number; columns: number }) {
  return (
    <>
      {Array.from({ length: rows }, (_, row) => (
        <tr key={row} className="skeleton-row" aria-hidden="true">
          {Array.from({ length: columns }, (_, column) => (
            <td key={column}>
              <Skeleton width={CELL_WIDTHS[(row * 3 + column) % CELL_WIDTHS.length]} />
            </td>
          ))}
        </tr>
      ))}
    </>
  )
}

/** Tarjeta de resumen (.card) con ícono, etiqueta, valor y pista. */
export function SkeletonCard({ alt = false, valueWidth = '55%' }: { alt?: boolean; valueWidth?: Size }) {
  return (
    <div className={`card skeleton-card${alt ? ' card-alt' : ''}`} aria-hidden="true">
      <Skeleton variant="circle" width={36} height={36} style={{ marginBottom: 10 }} />
      <Skeleton width="40%" height={10} style={{ marginBottom: 10 }} />
      <Skeleton width={valueWidth} height={20} style={{ marginBottom: 8 }} />
      <Skeleton width="70%" height={10} />
    </div>
  )
}

/** Lista de pares clave/valor con la grilla de .net-kv. */
export function SkeletonKeyValue({ rows = 4 }: { rows?: number }) {
  return (
    <dl className="net-kv" aria-hidden="true">
      {Array.from({ length: rows }, (_, index) => (
        <SkeletonKeyValueRow key={index} valueWidth={CELL_WIDTHS[(index * 2) % CELL_WIDTHS.length]} />
      ))}
    </dl>
  )
}

function SkeletonKeyValueRow({ valueWidth }: { valueWidth: Size }) {
  return (
    <>
      <dt>
        <Skeleton width={84} />
      </dt>
      <dd>
        <Skeleton width={valueWidth} />
      </dd>
    </>
  )
}

/**
 * Contenedor de una zona que carga: anuncia "cargando" a los lectores de
 * pantalla y aparece con una breve demora, para que las cargas rápidas no
 * parpadeen.
 */
export function SkeletonRegion({ label, children, className }: { label: string; children: ReactNode; className?: string }) {
  return (
    <div className={`skeleton-region${className ? ` ${className}` : ''}`} role="status" aria-busy="true" aria-label={label}>
      {children}
    </div>
  )
}
