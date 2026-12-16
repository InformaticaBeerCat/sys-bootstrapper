import { useState } from 'react'
import { LOCALES, type AppConfig, type Locale } from '../shared/config'
import { IconAlert, IconCheckCircle, IconDesktop, IconFolder, IconFolderOpen, IconLanguage, IconMoon, IconSun, IconTrash } from '../icons'
import { APPEARANCES, useAppearance, type Appearance } from '../hooks/useAppearance'
import { LOCALE_NAMES } from '../i18n'
import { ConfirmModal } from './modals/ConfirmModal'
import { useI18n } from '../contexts/I18nContext'
import { useToast } from '../contexts/ToastContext'
import { Select } from './ui/Select'
import { formatDateTime } from '../i18n/format'
import { BreakableText } from './ui/BreakableText'

const APPEARANCE_ICONS: Record<Appearance, JSX.Element> = {
  light: <IconSun />,
  dark: <IconMoon />,
  system: <IconDesktop />
}

interface SettingsViewProps {
  config: AppConfig | null
  configPath: string
  defaultWorkingDirectory: string
}

export function SettingsView({ config: initialConfig, configPath, defaultWorkingDirectory }: SettingsViewProps) {
  const { showToast } = useToast()
  const { t, locale, setLocale } = useI18n()
  const { appearance, setAppearance } = useAppearance()
  const [config, setConfig] = useState<AppConfig | null>(initialConfig)
  const [saving, setSaving] = useState(false)
  const [savedAt, setSavedAt] = useState<number | null>(null)
  const [showClearConfirm, setShowClearConfirm] = useState(false)

  async function handleSelectDirectory() {
    const selected = await window.sysBootstrapper.dialog.selectDirectory()
    if (!selected) return
    setSaving(true)
    try {
      const updated = await window.sysBootstrapper.config.setWorkingDirectory(selected)
      setConfig(updated)
      setSavedAt(Date.now())
      showToast(t.settings.directoryUpdated, 'success')
    } catch {
      showToast(t.settings.directorySaveError, 'danger')
    } finally {
      setSaving(false)
    }
  }

  async function handleClearDirectory() {
    setShowClearConfirm(false)
    setSaving(true)
    try {
      const updated = await window.sysBootstrapper.config.setWorkingDirectory('')
      setConfig(updated)
      setSavedAt(Date.now())
      showToast(t.settings.directoryRemoved, 'success')
    } catch {
      showToast(t.settings.directoryRemoveError, 'danger')
    } finally {
      setSaving(false)
    }
  }

  async function handleLanguageChange(next: Locale) {
    setSaving(true)
    try {
      setConfig(await setLocale(next))
    } catch {
      showToast(t.settings.languageSaveError, 'danger')
    } finally {
      setSaving(false)
    }
  }

  const hasWorkingDirectory = !!config?.workingDirectory

  return (
    <div className="view">
      <div className="view-header">
        <h1 className="view-title">{t.nav.settings}</h1>
        <p className="view-description">{t.settings.description}</p>
      </div>

      <div className="panel">
        <h2 className="panel-title">
          <IconFolderOpen />
          {t.settings.workingDirectory}
        </h2>
        <p className="panel-hint">{t.settings.workingDirectoryHint}</p>

        <div className="field-row">
          <input
            className="text-input"
            type="text"
            readOnly
            placeholder={t.settings.noFolderSelected}
            value={config?.workingDirectory ?? ''}
          />
          <button type="button" className="btn btn-primary" onClick={handleSelectDirectory} disabled={saving}>
            <IconFolder />
            {hasWorkingDirectory ? t.settings.change : t.settings.chooseFolder}
          </button>
          {hasWorkingDirectory && (
            <button
              type="button"
              className="btn btn-ghost-danger"
              onClick={() => setShowClearConfirm(true)}
              disabled={saving}
            >
              <IconTrash />
              {t.settings.remove}
            </button>
          )}
        </div>

        {hasWorkingDirectory ? (
          <div className="status-line ok">
            <IconCheckCircle />
            {t.settings.directoryConfigured(!!savedAt)}
          </div>
        ) : (
          <>
            <div className="status-line warn">
              <IconAlert />
              {t.settings.directoryMissing}
            </div>
            {defaultWorkingDirectory && (
              <p className="panel-hint">{t.settings.defaultDirectory(
                  <code>
                    <BreakableText text={defaultWorkingDirectory} />
                  </code>
                )}</p>
            )}
          </>
        )}
      </div>

      <div className="panel">
        <h2 className="panel-title">
          <IconSun />
          {t.settings.appearance}
        </h2>
        <p className="panel-hint">{t.settings.appearanceHint}</p>

        <div className="segmented" role="radiogroup" aria-label={t.settings.appearance}>
          {APPEARANCES.map((option) => (
            <button
              key={option}
              type="button"
              role="radio"
              aria-checked={appearance === option}
              className={appearance === option ? 'active' : undefined}
              onClick={() => setAppearance(option)}
            >
              {APPEARANCE_ICONS[option]}
              {t.settings.appearanceOptions[option]}
            </button>
          ))}
        </div>
      </div>

      <div className="panel">
        <h2 className="panel-title">
          <IconLanguage />
          {t.settings.language}
        </h2>
        <p className="panel-hint">{t.settings.languageHint}</p>

        <div className="field-row">
          <Select<Locale>
            value={locale}
            options={LOCALES.map((code) => ({ value: code, label: LOCALE_NAMES[code] }))}
            onChange={handleLanguageChange}
            disabled={saving}
            aria-label={t.settings.language}
          />
        </div>
      </div>

      <div className="panel">
        <h2 className="panel-title">{t.settings.configFile}</h2>
        <p className="panel-hint">{t.settings.configFileHint}</p>
        <div className="meta-list">
          <div>
            {t.settings.path} <code>
              <BreakableText text={configPath || '…'} />
            </code>
          </div>
          <div>
            {t.settings.lastUpdated}{' '}
            {config && config.updatedAt !== new Date(0).toISOString()
              ? formatDateTime(config.updatedAt, locale)
              : t.settings.notSavedYet}
          </div>
        </div>
      </div>

      {showClearConfirm && (
        <ConfirmModal
          title={t.settings.removeDirectoryTitle}
          message={t.settings.removeDirectoryMessage}
          confirmLabel={t.settings.remove}
          onConfirm={handleClearDirectory}
          onCancel={() => setShowClearConfirm(false)}
        />
      )}
    </div>
  )
}
