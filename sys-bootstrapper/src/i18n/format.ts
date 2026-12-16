import type { Locale } from '../shared/config'

/*
 * Formato de números y fechas escrito a mano en vez de Intl / toLocaleString.
 * Intl depende de los datos de idioma de cada motor (WebKit usa los del sistema
 * en macOS y Linux, Chromium trae los suyos en Windows) y el mismo dato sale
 * distinto: "p. m." frente a "p.m.", espacios finos o normales, agrupar o no
 * los miles con cuatro cifras... Así el texto es idéntico en todas partes.
 */

interface LocaleFormat {
  decimal: string
  group: string
  months: readonly string[]
  /** Fecha corta con el mes abreviado: "16 dic 2026" / "Dec 16, 2026". */
  date: (day: number, month: string, year: number) => string
}

const FORMATS: Record<Locale, LocaleFormat> = {
  es: {
    decimal: ',',
    group: '.',
    months: ['ene', 'feb', 'mar', 'abr', 'may', 'jun', 'jul', 'ago', 'sept', 'oct', 'nov', 'dic'],
    date: (day, month, year) => `${day} ${month} ${year}`
  },
  en: {
    decimal: '.',
    group: ',',
    months: ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'],
    date: (day, month, year) => `${month} ${day}, ${year}`
  }
}

const pad = (value: number) => String(value).padStart(2, '0')

function toDate(value: string | number | Date): Date | null {
  const date = value instanceof Date ? value : new Date(value)
  return Number.isNaN(date.getTime()) ? null : date
}

/** 1234567.89 → "1.234.567,9" (es) / "1,234,567.9" (en). */
export function formatNumber(value: number, locale: Locale, maxFractionDigits = 0): string {
  if (!Number.isFinite(value)) return String(value)
  const { decimal, group } = FORMATS[locale]
  const factor = 10 ** maxFractionDigits
  const rounded = Math.round(Math.abs(value) * factor) / factor
  const [integer, fraction = ''] = rounded.toFixed(maxFractionDigits).split('.')
  const grouped = integer.replace(/\B(?=(\d{3})+(?!\d))/g, group)
  const trimmedFraction = fraction.replace(/0+$/, '')
  const sign = value < 0 && rounded !== 0 ? '-' : ''
  return `${sign}${grouped}${trimmedFraction ? decimal + trimmedFraction : ''}`
}

const BYTE_UNITS = ['B', 'KB', 'MB', 'GB', 'TB', 'PB']

/** 1536 → "1,5 KB" (es) / "1.5 KB" (en). Múltiplos de 1024. */
export function formatBytes(bytes: number, locale: Locale): string {
  let value = bytes
  let unit = 0
  while (value >= 1024 && unit < BYTE_UNITS.length - 1) {
    value /= 1024
    unit++
  }
  return `${formatNumber(value, locale, unit === 0 ? 0 : 1)} ${BYTE_UNITS[unit]}`
}

/** "14:05:09", en 24 horas en ambos idiomas. */
export function formatTime(value: string | number | Date): string {
  const date = toDate(value)
  if (!date) return String(value)
  return `${pad(date.getHours())}:${pad(date.getMinutes())}:${pad(date.getSeconds())}`
}

/** "16 dic 2026" (es) / "Dec 16, 2026" (en). */
export function formatDate(value: string | number | Date, locale: Locale): string {
  const date = toDate(value)
  if (!date) return String(value)
  const format = FORMATS[locale]
  return format.date(date.getDate(), format.months[date.getMonth()], date.getFullYear())
}

/** "16 dic 2026, 14:05" (es) / "Dec 16, 2026, 14:05" (en). */
export function formatDateTime(value: string | number | Date, locale: Locale): string {
  const date = toDate(value)
  if (!date) return String(value)
  return `${formatDate(date, locale)}, ${pad(date.getHours())}:${pad(date.getMinutes())}`
}
