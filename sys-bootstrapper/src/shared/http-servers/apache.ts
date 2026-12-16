import type { GeneratedFile } from '../generated-file'

export type ApacheSSLMode = 'certbot' | 'snakeoil' | 'custom'

export interface ApacheServerInput {
  domains: string
  http: boolean
  https: boolean
  path: string
  ssl: ApacheSSLMode
  sslCustomCert?: string
  sslCustomKey?: string
  redirect: boolean
  isProxy: boolean
  proxyTarget: string
}

export interface ApacheServer extends ApacheServerInput {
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
