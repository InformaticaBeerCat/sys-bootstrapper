import { useCallback, useEffect, useId, useLayoutEffect, useRef, useState } from 'react'
import type { CSSProperties, KeyboardEvent, ReactNode } from 'react'
import { createPortal } from 'react-dom'
import { IconChevronDown } from '../../icons'

export interface SelectOption<T extends string> {
  value: T
  label: ReactNode
  /** Texto para la búsqueda por teclado cuando el label no es un string. */
  searchText?: string
}

interface SelectProps<T extends string> {
  value: T
  options: readonly SelectOption<T>[]
  onChange: (value: T) => void
  disabled?: boolean
  id?: string
  className?: string
  'aria-label'?: string
}

const LIST_MAX_HEIGHT = 260
const LIST_GAP = 4
const TYPEAHEAD_RESET_MS = 600

/**
 * Select dibujado con HTML propio: se ve igual en macOS, Windows y Linux,
 * porque no depende del control nativo del sistema. La lista se monta en un
 * portal con posición fija para que no la recorten los modales ni los paneles
 * con overflow.
 */
export function Select<T extends string>({
  value,
  options,
  onChange,
  disabled = false,
  id,
  className,
  'aria-label': ariaLabel
}: SelectProps<T>) {
  const listId = useId()
  const triggerRef = useRef<HTMLButtonElement>(null)
  const listRef = useRef<HTMLUListElement>(null)
  const typeaheadRef = useRef({ text: '', timer: 0 })
  const [open, setOpen] = useState(false)
  const [activeIndex, setActiveIndex] = useState(-1)
  const [position, setPosition] = useState<CSSProperties>({})

  const selectedIndex = options.findIndex((option) => option.value === value)
  const selected = selectedIndex >= 0 ? options[selectedIndex] : undefined

  const updatePosition = useCallback(() => {
    const trigger = triggerRef.current
    if (!trigger) return
    const rect = trigger.getBoundingClientRect()
    const spaceBelow = window.innerHeight - rect.bottom - LIST_GAP
    const spaceAbove = rect.top - LIST_GAP
    const openUp = spaceBelow < Math.min(LIST_MAX_HEIGHT, 160) && spaceAbove > spaceBelow
    const maxHeight = Math.max(80, Math.min(LIST_MAX_HEIGHT, (openUp ? spaceAbove : spaceBelow) - 8))
    setPosition({
      left: rect.left,
      width: rect.width,
      maxHeight,
      ...(openUp ? { bottom: window.innerHeight - rect.top + LIST_GAP } : { top: rect.bottom + LIST_GAP })
    })
  }, [])

  const openList = useCallback(() => {
    if (disabled) return
    updatePosition()
    setActiveIndex(selectedIndex >= 0 ? selectedIndex : 0)
    setOpen(true)
  }, [disabled, selectedIndex, updatePosition])

  const closeList = useCallback((refocus = true) => {
    setOpen(false)
    if (refocus) triggerRef.current?.focus()
  }, [])

  const choose = useCallback(
    (index: number) => {
      const option = options[index]
      if (!option) return
      if (option.value !== value) onChange(option.value)
      closeList()
    },
    [options, value, onChange, closeList]
  )

  // Mientras está abierto, la lista sigue al botón y se cierra al hacer clic fuera.
  useEffect(() => {
    if (!open) return
    function handlePointerDown(event: MouseEvent) {
      const target = event.target as Node
      if (triggerRef.current?.contains(target) || listRef.current?.contains(target)) return
      closeList(false)
    }
    function handleScroll(event: Event) {
      if (listRef.current?.contains(event.target as Node)) return
      updatePosition()
    }
    document.addEventListener('mousedown', handlePointerDown)
    window.addEventListener('resize', updatePosition)
    window.addEventListener('scroll', handleScroll, true)
    return () => {
      document.removeEventListener('mousedown', handlePointerDown)
      window.removeEventListener('resize', updatePosition)
      window.removeEventListener('scroll', handleScroll, true)
    }
  }, [open, closeList, updatePosition])

  useEffect(() => {
    if (disabled && open) setOpen(false)
  }, [disabled, open])

  // Mantiene visible la opción activa al moverse con el teclado.
  useLayoutEffect(() => {
    if (!open || activeIndex < 0) return
    const item = listRef.current?.children[activeIndex] as HTMLElement | undefined
    item?.scrollIntoView({ block: 'nearest' })
  }, [open, activeIndex])

  function typeahead(char: string) {
    const state = typeaheadRef.current
    window.clearTimeout(state.timer)
    state.text += char.toLowerCase()
    state.timer = window.setTimeout(() => (state.text = ''), TYPEAHEAD_RESET_MS)
    const start = open ? activeIndex : selectedIndex
    const textOf = (option: SelectOption<T>) =>
      (option.searchText ?? (typeof option.label === 'string' ? option.label : option.value)).toLowerCase()
    // Con una sola letra se salta a la siguiente coincidencia; con varias
    // (se está escribiendo una palabra) la actual sigue valiendo.
    const offset = state.text.length > 1 ? 0 : 1
    for (let step = 0; step < options.length; step++) {
      const index = (Math.max(start, 0) + offset + step) % options.length
      if (textOf(options[index]).startsWith(state.text)) {
        if (open) setActiveIndex(index)
        else if (options[index].value !== value) onChange(options[index].value)
        return
      }
    }
  }

  function handleKeyDown(event: KeyboardEvent<HTMLButtonElement>) {
    if (disabled) return
    const last = options.length - 1
    switch (event.key) {
      case 'ArrowDown':
      case 'ArrowUp': {
        event.preventDefault()
        if (!open) return openList()
        const delta = event.key === 'ArrowDown' ? 1 : -1
        setActiveIndex((index) => Math.min(last, Math.max(0, index + delta)))
        return
      }
      case 'Home':
      case 'End':
        if (!open) return
        event.preventDefault()
        setActiveIndex(event.key === 'Home' ? 0 : last)
        return
      case 'Enter':
      case ' ':
        event.preventDefault()
        if (open) choose(activeIndex)
        else openList()
        return
      case 'Escape':
        if (!open) return
        // Que el Escape cierre solo la lista y no el modal que la contiene.
        event.preventDefault()
        event.stopPropagation()
        closeList()
        return
      case 'Tab':
        if (open) closeList(false)
        return
      default:
        if (event.key.length === 1 && !event.ctrlKey && !event.metaKey && !event.altKey) {
          typeahead(event.key)
        }
    }
  }

  return (
    <>
      <button
        ref={triggerRef}
        id={id}
        type="button"
        className={`text-input select-trigger${open ? ' select-trigger-open' : ''}${className ? ` ${className}` : ''}`}
        role="combobox"
        aria-haspopup="listbox"
        aria-expanded={open}
        aria-controls={open ? listId : undefined}
        aria-activedescendant={open && activeIndex >= 0 ? `${listId}-${activeIndex}` : undefined}
        aria-label={ariaLabel}
        disabled={disabled}
        onClick={() => (open ? closeList() : openList())}
        onKeyDown={handleKeyDown}
      >
        <span className="select-value">{selected?.label ?? ''}</span>
        <IconChevronDown className="select-chevron" />
      </button>
      {open &&
        createPortal(
          <ul ref={listRef} id={listId} className="select-list" role="listbox" style={position}>
            {options.map((option, index) => (
              <li
                key={option.value}
                id={`${listId}-${index}`}
                role="option"
                aria-selected={option.value === value}
                className={`select-option${index === activeIndex ? ' select-option-active' : ''}${
                  option.value === value ? ' select-option-selected' : ''
                }`}
                onMouseEnter={() => setActiveIndex(index)}
                // mousedown evita que el botón pierda el foco antes del clic.
                onMouseDown={(event) => event.preventDefault()}
                onClick={() => choose(index)}
              >
                {option.label}
              </li>
            ))}
          </ul>,
          document.body
        )}
    </>
  )
}
