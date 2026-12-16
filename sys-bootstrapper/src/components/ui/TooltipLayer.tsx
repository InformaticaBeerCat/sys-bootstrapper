import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import type { CSSProperties } from 'react'
import { createPortal } from 'react-dom'

const SHOW_DELAY_MS = 450
const GAP = 6
const VIEWPORT_MARGIN = 6

interface TooltipState {
  target: HTMLElement
  text: string
}

/**
 * Tooltips propios para toda la app. Se monta una sola vez y muestra el texto
 * de cualquier elemento con `data-tooltip`. Reemplaza al atributo `title`, que
 * dibuja el sistema operativo y se ve distinto (y con otra demora) en cada uno.
 */
export function TooltipLayer() {
  const [tooltip, setTooltip] = useState<TooltipState | null>(null)
  const [style, setStyle] = useState<CSSProperties>({ visibility: 'hidden' })
  const bubbleRef = useRef<HTMLDivElement>(null)

  useEffect(() => {
    let timer = 0
    let current: HTMLElement | null = null

    const findTarget = (node: EventTarget | null) =>
      node instanceof Element ? (node.closest('[data-tooltip]') as HTMLElement | null) : null

    function show(target: HTMLElement, delay: number) {
      window.clearTimeout(timer)
      current = target
      timer = window.setTimeout(() => {
        const text = target.dataset.tooltip
        if (text && target.isConnected) setTooltip({ target, text })
      }, delay)
    }

    function hide() {
      window.clearTimeout(timer)
      current = null
      setTooltip(null)
    }

    function handleMouseOver(event: MouseEvent) {
      const target = findTarget(event.target)
      if (target === current) return
      if (target) show(target, SHOW_DELAY_MS)
      else hide()
    }

    function handleFocusIn(event: FocusEvent) {
      const target = findTarget(event.target)
      // Solo con foco de teclado, no al hacer clic.
      if (target && target.matches(':focus-visible')) show(target, SHOW_DELAY_MS)
    }

    function handleFocusOut(event: FocusEvent) {
      if (findTarget(event.target) === current) hide()
    }

    function handleKeyDown(event: KeyboardEvent) {
      if (event.key === 'Escape') hide()
    }

    document.addEventListener('mouseover', handleMouseOver)
    document.addEventListener('focusin', handleFocusIn)
    document.addEventListener('focusout', handleFocusOut)
    document.addEventListener('mousedown', hide)
    document.addEventListener('keydown', handleKeyDown)
    document.documentElement.addEventListener('mouseleave', hide)
    window.addEventListener('scroll', hide, true)
    window.addEventListener('blur', hide)
    return () => {
      window.clearTimeout(timer)
      document.removeEventListener('mouseover', handleMouseOver)
      document.removeEventListener('focusin', handleFocusIn)
      document.removeEventListener('focusout', handleFocusOut)
      document.removeEventListener('mousedown', hide)
      document.removeEventListener('keydown', handleKeyDown)
      document.documentElement.removeEventListener('mouseleave', hide)
      window.removeEventListener('scroll', hide, true)
      window.removeEventListener('blur', hide)
    }
  }, [])

  // Si el texto cambia con el tooltip abierto (p. ej. "Copiar" → "Copiado"),
  // se actualiza; si el elemento desaparece, se cierra.
  useEffect(() => {
    if (!tooltip) return
    const { target } = tooltip
    const observer = new MutationObserver(() => {
      const text = target.dataset.tooltip
      if (!text || !target.isConnected) setTooltip(null)
      else if (text !== tooltip.text) setTooltip({ target, text })
    })
    observer.observe(target, { attributes: true, attributeFilter: ['data-tooltip'] })
    const parent = target.parentNode
    if (parent) observer.observe(parent, { childList: true })
    return () => observer.disconnect()
  }, [tooltip])

  // Se mide la burbuja ya dibujada y se coloca sobre el elemento (o debajo si
  // no cabe), sin salirse de la ventana.
  useLayoutEffect(() => {
    if (!tooltip) {
      setStyle({ visibility: 'hidden' })
      return
    }
    const bubble = bubbleRef.current
    if (!bubble) return
    const rect = tooltip.target.getBoundingClientRect()
    const { width, height } = bubble.getBoundingClientRect()
    let top = rect.top - height - GAP
    if (top < VIEWPORT_MARGIN) top = rect.bottom + GAP
    const centered = rect.left + rect.width / 2 - width / 2
    const left = Math.min(Math.max(VIEWPORT_MARGIN, centered), window.innerWidth - width - VIEWPORT_MARGIN)
    setStyle({ top, left, visibility: 'visible' })
  }, [tooltip])

  if (!tooltip) return null
  return createPortal(
    <div ref={bubbleRef} className="tooltip" role="tooltip" style={style}>
      {tooltip.text}
    </div>,
    document.body
  )
}
