import type { GeneratedFile } from '../generated-file'

export type MySQLHostPreset = 'localhost' | '%' | 'custom'
export type MySQLPrivilegePreset = 'personalizado' | 'produccion' | 'desarrollo' | 'solo_lectura'

export interface MySQLScriptInput {
  dbName: string
  userName: string
  userPassword: string
  privileges: string
  host: string
  preset: MySQLPrivilegePreset
  charset: string
}

export interface MySQLScript extends MySQLScriptInput {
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
