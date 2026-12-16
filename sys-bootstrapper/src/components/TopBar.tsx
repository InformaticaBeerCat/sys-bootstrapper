import { useI18n } from '../contexts/I18nContext'
import { useAppearance } from '../hooks/useAppearance'
import { IconChevronRight, IconMoon, IconSun } from '../icons'
import { buildNavGroups, type ViewId } from './Sidebar'
import logo from '../assets/beercat.png'

interface TopBarProps {
  active: ViewId
  onNavigate: (view: ViewId) => void
}

/** Barra superior: marca a la izquierda (del ancho de la sidebar), ruta de la sección y tema. */
export function TopBar({ active, onNavigate }: TopBarProps) {
  const { t } = useI18n()
  const { resolvedAppearance, setAppearance } = useAppearance()
  const dark = resolvedAppearance === 'dark'
  const toggleLabel = dark ? t.settings.switchToLight : t.settings.switchToDark

  const group = buildNavGroups(t).find((g) => g.items.some((item) => item.id === active))
  const item = group?.items.find((entry) => entry.id === active)

  return (
    <header className="topbar">
      <button type="button" className="topbar-brand" onClick={() => onNavigate('dashboard')}>
        <img className="brand-mark" src={logo} alt="" />
        <span className="brand-title">SYS-BOOTSTRAPPER</span>
      </button>

      <nav className="topbar-crumbs" aria-label={t.nav.home}>
        {group?.label && (
          <>
            <span className="topbar-crumb-muted">{group.label}</span>
            <IconChevronRight className="topbar-crumb-sep" />
          </>
        )}
        {item && <span className="topbar-crumb-current">{item.label}</span>}
      </nav>

      <div className="topbar-actions">
        <button
          type="button"
          className="topbar-icon-btn"
          onClick={() => setAppearance(dark ? 'light' : 'dark')}
          aria-label={toggleLabel}
          data-tooltip={toggleLabel}
        >
          {dark ? <IconSun /> : <IconMoon />}
        </button>
      </div>
    </header>
  )
}
