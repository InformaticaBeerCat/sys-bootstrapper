/** Último archivo generado de un registro, anotado por el backend al guardarlo. */
export interface GeneratedFile {
  path: string
  filename: string
  /** null si se guardó en la carpeta por defecto de la herramienta. */
  saveDir: string | null
  savedAt: string
}

/**
 * none: nunca se generó · missing: se generó pero el archivo ya no está ·
 * outdated: el archivo no coincide con lo que se generaría hoy · current: al día.
 */
export type GeneratedFileState = 'none' | 'missing' | 'outdated' | 'current'

export interface GeneratedFileStatus {
  id: string
  status: GeneratedFileState
  path?: string
  savedAt?: string
}
