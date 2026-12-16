import { invoke } from '@tauri-apps/api/core'
import type { AppConfig, Locale } from './shared/config'
import type { GeneratedFileStatus } from './shared/generated-file'
import type * as MongoDB from './shared/databases/mongodb'
import type * as MySQL from './shared/databases/mysql'
import type * as PostgreSQL from './shared/databases/postgresql'
import type * as Apache from './shared/http-servers/apache'
import type * as Caddy from './shared/http-servers/caddy'
import type * as Nginx from './shared/http-servers/nginx'
import type * as Net from './shared/network'

interface SaveFileResult {
  success: boolean
  filePath?: string
  error?: string
}

/**
 * Las 6 herramientas usan los mismos comandos de Rust; `tool` elige el archivo de registros y la carpeta.
 * `Params` identifica el archivo generado: nombre, carpeta y dbName o domains según la herramienta.
 */
function toolApi<Item, Input, Params>(tool: string) {
  return {
    getAll: () => invoke<Item[]>('tool_get_all', { tool }),
    add: (input: Input) => invoke<Item[]>('tool_add', { tool, input }),
    update: (id: string, input: Input) => invoke<Item[]>('tool_update', { tool, id, input }),
    removeAt: (id: string) => invoke<Item[]>('tool_remove', { tool, id }),
    getDefaultSaveDir: () => invoke<string>('tool_get_default_save_dir', { tool }),
    fileExists: (params: Params) => invoke<boolean>('tool_file_exists', { tool, params }),
    saveFile: (params: Params & { content: string; id?: string }) => invoke<SaveFileResult>('tool_save_file', { tool, params }),
    openDir: () => invoke<void>('tool_open_dir', { tool }),
    /** Estado del último archivo generado de cada registro; `content` es lo que se generaría hoy. */
    filesStatus: (queries: Array<{ id: string; content: string }>) =>
      invoke<GeneratedFileStatus[]>('tool_files_status', { tool, queries }),
    /** Muestra en el gestor de archivos el último archivo generado del registro. */
    revealFile: (id: string) => invoke<void>('tool_reveal_file', { tool, id })
  }
}

// Las vistas de servidores HTTP y de bases de datos nombran distinto los mismos dos métodos.
function httpServerApi<Item, Input, Params>(tool: string) {
  const { saveFile, openDir, ...rest } = toolApi<Item, Input, Params>(tool)
  return { ...rest, saveConfFile: saveFile, openConfigDir: openDir }
}

function databaseApi<Item, Input, Params>(tool: string) {
  const { saveFile, openDir, ...rest } = toolApi<Item, Input, Params>(tool)
  return { ...rest, saveScriptFile: saveFile, openScriptsDir: openDir }
}

const api = {
  config: {
    get: () => invoke<AppConfig>('config_get'),
    getPath: () => invoke<string>('config_get_path'),
    getDefaultWorkingDirectory: () => invoke<string>('config_get_default_working_directory'),
    setWorkingDirectory: (workingDirectory: string) =>
      invoke<AppConfig>('config_set_working_directory', { workingDirectory }),
    setLanguage: (language: Locale) => invoke<AppConfig>('config_set_language', { language })
  },
  dialog: {
    selectDirectory: () => invoke<string | null>('dialog_select_directory')
  },
  network: {
    getPrivateIp: () => invoke<Net.PrivateIpInfo>('network_get_private_ip'),
    getPublicIp: () => invoke<Net.PublicIpInfo>('network_get_public_ip'),
    getOverview: () => invoke<Net.NetworkOverview>('network_get_overview'),
    getPublicIpDetails: () => invoke<Net.PublicIpDetails>('network_get_public_ip_details'),
    getRoutes: () => invoke<Net.RoutesResult>('network_get_routes'),
    getNeighbors: () => invoke<Net.NeighborsResult>('network_get_neighbors'),
    getListeningPorts: () => invoke<Net.ListeningPortsResult>('network_get_listening_ports'),
    dnsLookup: (params: Net.DnsLookupParams) => invoke<Net.DnsLookupResult>('network_dns_lookup', { params }),
    checkPorts: (params: Net.PortCheckParams) => invoke<Net.PortCheckResult>('network_check_ports', { params }),
    inspectTls: (params: Net.TlsInspectParams) => invoke<Net.TlsInspectResult>('network_inspect_tls', { params }),
    getReport: () => invoke<Net.NetworkReport>('network_get_report'),
    saveReport: () => invoke<Net.SaveNetworkReportResult>('network_save_report')
  },
  apache: httpServerApi<Apache.ApacheServer, Apache.ApacheServerInput, Apache.FileExistsParams>('apache'),
  nginx: httpServerApi<Nginx.NginxServer, Nginx.NginxServerInput, Nginx.FileExistsParams>('nginx'),
  caddy: httpServerApi<Caddy.CaddyServer, Caddy.CaddyServerInput, Caddy.FileExistsParams>('caddy'),
  mysql: databaseApi<MySQL.MySQLScript, MySQL.MySQLScriptInput, MySQL.FileExistsParams>('mysql'),
  postgresql: databaseApi<PostgreSQL.PostgreSQLScript, PostgreSQL.PostgreSQLScriptInput, PostgreSQL.FileExistsParams>(
    'postgresql'
  ),
  mongodb: databaseApi<MongoDB.MongoDBScript, MongoDB.MongoDBScriptInput, MongoDB.FileExistsParams>('mongodb')
}

export type SysBootstrapperApi = typeof api

// Las vistas acceden al backend por window.sysBootstrapper.
window.sysBootstrapper = api
