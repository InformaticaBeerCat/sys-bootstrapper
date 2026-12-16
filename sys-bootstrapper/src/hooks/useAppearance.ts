import { useSyncExternalStore } from 'react'

/**
 * Tema de la interfaz: claro, oscuro o el del sistema. Se guarda en
 * localStorage (es una preferencia visual de este equipo, no hace falta en
 * config.json) y se aplica con la clase .dark en <html> (ver styles/theme.css).
 */
export type ResolvedAppearance = 'light' | 'dark'
export type Appearance = ResolvedAppearance | 'system'

export const APPEARANCES: Appearance[] = ['light', 'dark', 'system']

const STORAGE_KEY = 'appearance'

const listeners = new Set<() => void>()
let current: Appearance = 'system'

function systemQuery(): MediaQueryList {
  return window.matchMedia('(prefers-color-scheme: dark)')
}

function readStored(): Appearance {
  try {
    const value = localStorage.getItem(STORAGE_KEY)
    return value === 'light' || value === 'dark' || value === 'system' ? value : 'system'
  } catch {
    return 'system'
  }
}

function resolve(appearance: Appearance): ResolvedAppearance {
  if (appearance === 'system') return systemQuery().matches ? 'dark' : 'light'
  return appearance
}

function apply(): void {
  const dark = resolve(current) === 'dark'
  document.documentElement.classList.toggle('dark', dark)
  document.documentElement.style.colorScheme = dark ? 'dark' : 'light'
}

function notify(): void {
  listeners.forEach((listener) => listener())
}

/** Se llama una vez antes del primer render, para no pintar un instante con el tema equivocado. */
export function initAppearance(): void {
  current = readStored()
  apply()
  systemQuery().addEventListener('change', () => {
    if (current !== 'system') return
    apply()
    notify()
  })
}

export function setAppearance(next: Appearance): void {
  current = next
  try {
    localStorage.setItem(STORAGE_KEY, next)
  } catch {
    // Sin almacenamiento: el cambio vale solo para esta sesión.
  }
  apply()
  notify()
}

function subscribe(listener: () => void) {
  listeners.add(listener)
  return () => {
    listeners.delete(listener)
  }
}

// La instantánea combina ambos valores para que el modo "sistema" también
// vuelva a renderizar cuando cambia el tema del sistema operativo.
function snapshot(): string {
  return `${current}:${resolve(current)}`
}

export function useAppearance() {
  const value = useSyncExternalStore(subscribe, snapshot)
  const [appearance, resolvedAppearance] = value.split(':') as [Appearance, ResolvedAppearance]
  return { appearance, resolvedAppearance, setAppearance }
}
