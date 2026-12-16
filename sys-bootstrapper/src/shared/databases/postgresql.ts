import type { GeneratedFile } from '../generated-file'

export type PostgreSQLPrivilegePreset = 'personalizado' | 'produccion' | 'desarrollo' | 'solo_lectura'

export interface PostgreSQLScriptInput {
  dbName: string
  userName: string
  userPassword: string
  privileges: string
  preset: PostgreSQLPrivilegePreset
  encoding: string
  allowedHost: string
}

export interface PostgreSQLScript extends PostgreSQLScriptInput {
  id: string
  createdAt: string
  /** Último archivo generado; no existe si nunca se generó. */
  generated?: GeneratedFile
}

export interface SaveScriptFileParams {
  /** Registro al que pertenece: el backend anota ahí dónde quedó el archivo. */
  id?: string
  filename: string
  content: string
  saveDir: string | null
  dbName: string
}

export interface FileExistsParams {
  filename: string
  saveDir: string | null
  dbName: string
}

export interface SaveScriptFileResult {
  success: boolean
  filePath?: string
  error?: string
}
