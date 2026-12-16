import type { GeneratedFile } from '../generated-file'

export type CaddyMode = 'static' | 'proxy'

/**
 * Caddy no separa HTTP/HTTPS ni pide certificados manuales: por defecto gestiona
 * TLS automáticamente (Let's Encrypt) para cualquier dominio declarado.
 * - auto: HTTPS automático (comportamiento por defecto de Caddy)
 * - internal: certificado autofirmado de la CA interna, útil para dominios locales/dev
 * - custom: certificado y llave provistos manualmente
 * - off: fuerza el sitio a texto plano por HTTP (prefijo http://)
 */
export type CaddyTlsMode = 'auto' | 'internal' | 'custom' | 'off'

export interface CaddyServerInput {
  domains: string
  mode: CaddyMode
  path: string
  proxyTarget: string
  tls: CaddyTlsMode
  tlsCustomCert?: string
  tlsCustomKey?: string
  encodeGzip: boolean
}

export interface CaddyServer extends CaddyServerInput {
  id: string
  createdAt: string
  /** Último archivo generado; no existe si nunca se generó. */
  generated?: GeneratedFile
}

export interface SaveConfFileParams {
  /** Registro al que pertenece: el backend anota ahí dónde quedó el archivo. */
  id?: string
  filename: string
  content: string
  saveDir: string | null
  domains: string
}

export interface FileExistsParams {
  filename: string
  saveDir: string | null
  domains: string
}

export interface SaveConfFileResult {
  success: boolean
  filePath?: string
  error?: string
}
