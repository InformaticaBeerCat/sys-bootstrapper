import type { SysBootstrapperApi } from '../api'

declare global {
  interface Window {
    sysBootstrapper: SysBootstrapperApi
  }
}

export {}
