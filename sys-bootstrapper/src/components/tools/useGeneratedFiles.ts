import { useCallback, useEffect, useRef, useState } from 'react'
import type { GeneratedFileStatus } from '../../shared/generated-file'

interface GeneratedFilesApi {
  filesStatus: (queries: Array<{ id: string; content: string }>) => Promise<GeneratedFileStatus[]>
}

/**
 * Estado del archivo generado de cada registro de una herramienta. Se vuelve a
 * calcular cuando cambian los registros, cuando cambia `generate` (p. ej. el
 * idioma de los comentarios) y cuando la ventana recupera el foco, por si el
 * archivo se borró o editó fuera de la app.
 *
 * `generate` debe ser estable (useCallback): es lo que produciría hoy el registro.
 */
export function useGeneratedFiles<Item extends { id: string }>(
  api: GeneratedFilesApi,
  items: Item[],
  generate: (item: Item) => string
) {
  const [statuses, setStatuses] = useState<Record<string, GeneratedFileStatus>>({})
  const requestRef = useRef(0)

  const refresh = useCallback(async () => {
    const request = ++requestRef.current
    if (items.length === 0) {
      setStatuses({})
      return
    }
    try {
      const result = await api.filesStatus(items.map((item) => ({ id: item.id, content: generate(item) })))
      if (request !== requestRef.current) return
      setStatuses(Object.fromEntries(result.map((status) => [status.id, status])))
    } catch {
      // Sin estado se muestra la celda vacía; no vale la pena avisar con un toast.
    }
  }, [api, items, generate])

  useEffect(() => {
    refresh()
  }, [refresh])

  useEffect(() => {
    window.addEventListener('focus', refresh)
    return () => window.removeEventListener('focus', refresh)
  }, [refresh])

  return { statuses, refresh }
}
