import { useEffect, useState } from 'react'
import type { MySQLPrivilegePreset, MySQLScriptInput } from '../../shared/databases/mysql'
import { useI18n } from '../../contexts/I18nContext'
import { Modal } from '../modals/Modal'
import { generateMySQLPassword } from './generateMySQLPassword'
import { Select } from '../ui/Select'

const PRESET_PRIVILEGES: Record<string, string> = {
  produccion: 'SELECT, INSERT, UPDATE, DELETE, CREATE, DROP, INDEX, ALTER, TRIGGER, REFERENCES',
  desarrollo: 'ALL PRIVILEGES',
  solo_lectura: 'SELECT'
}

type HostMode = 'localhost' | '%' | 'custom'

function detectHostMode(host: string): HostMode {
  if (host === 'localhost' || host === '%') return host
  return 'custom'
}

const EMPTY_VALUES: MySQLScriptInput = {
  dbName: '',
  userName: '',
  userPassword: '',
  privileges: '',
  host: 'localhost',
  preset: 'personalizado',
  charset: 'utf8mb4'
}

interface MySQLFormModalProps {
  mode: 'create' | 'edit'
  initialValues?: MySQLScriptInput
  onCancel: () => void
  onSave: (values: MySQLScriptInput) => void
}

export function MySQLFormModal({ mode, initialValues, onCancel, onSave }: MySQLFormModalProps) {
  const { t } = useI18n()
  const [values, setValues] = useState<MySQLScriptInput>(initialValues ?? EMPTY_VALUES)
  const [hostMode, setHostMode] = useState<HostMode>(detectHostMode((initialValues ?? EMPTY_VALUES).host))
  const [showPassword, setShowPassword] = useState(false)

  function update<K extends keyof MySQLScriptInput>(key: K, value: MySQLScriptInput[K]) {
    setValues((prev) => ({ ...prev, [key]: value }))
  }

  useEffect(() => {
    if (values.preset !== 'personalizado') {
      update('privileges', PRESET_PRIVILEGES[values.preset] ?? '')
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [values.preset])

  function handleHostModeChange(mode: HostMode) {
    setHostMode(mode)
    if (mode !== 'custom') update('host', mode)
    else update('host', '')
  }

  const error = !values.dbName.trim() || !values.userName.trim() || !values.userPassword.trim() || !values.privileges.trim() || !values.host.trim()
    ? t.database.allRequired
    : null

  return (
    <Modal
      title={mode === 'create' ? t.database.newTitle('MySQL') : t.database.editTitle('MySQL')}
      onClose={onCancel}
      size="lg"
      footer={(requestClose) => (
        <>
          <button type="button" className="btn" onClick={() => requestClose(onCancel)}>
            {t.common.cancel}
          </button>
          <button
            type="button"
            className="btn btn-primary"
            disabled={!!error}
            onClick={() => requestClose(() => onSave(values))}
          >
            {mode === 'create' ? t.common.create : t.common.saveChanges}
          </button>
        </>
      )}
    >
      <div className="form-row">
        <div className="form-group">
          <label className="form-label">{t.database.dbNameInput}</label>
          <input
            className="text-input"
            type="text"
            placeholder={t.database.dbNamePlaceholder}
            value={values.dbName}
            onChange={(event) => update('dbName', event.target.value)}
          />
        </div>
        <div className="form-group">
          <label className="form-label">{t.database.user}</label>
          <input
            className="text-input"
            type="text"
            placeholder={t.database.userPlaceholder}
            value={values.userName}
            onChange={(event) => update('userName', event.target.value)}
          />
        </div>
      </div>

      <div className="form-row form-row-1">
        <div className="form-group">
          <label className="form-label">{t.database.password}</label>
          <div className="field-row">
            <input
              className="text-input"
              type={showPassword ? 'text' : 'password'}
              placeholder={t.database.passwordPlaceholder}
              value={values.userPassword}
              onChange={(event) => update('userPassword', event.target.value)}
            />
            <button type="button" className="btn btn-sm" onClick={() => setShowPassword((v) => !v)} tabIndex={-1}>
              {showPassword ? t.common.hide : t.common.show}
            </button>
            <button
              type="button"
              className="btn btn-primary btn-sm"
              onClick={() => update('userPassword', generateMySQLPassword(20))}
            >
              {t.database.generatePassword}
            </button>
          </div>
        </div>
      </div>

      <div className="form-row">
        <div className="form-group">
          <label className="form-label">{t.database.privilegesPreset}</label>
          <Select<MySQLPrivilegePreset>
            value={values.preset}
            options={[
              { value: 'personalizado', label: t.database.presets.personalizado },
              { value: 'produccion', label: t.database.presets.produccion },
              { value: 'desarrollo', label: t.database.presets.desarrollo },
              { value: 'solo_lectura', label: t.database.presets.solo_lectura }
            ]}
            onChange={(preset) => update('preset', preset)}
          />
        </div>
        <div className="form-group">
          <label className="form-label">{t.database.privileges}</label>
          <input
            className="text-input"
            type="text"
            placeholder={t.database.privilegesPlaceholder}
            value={values.privileges}
            onChange={(event) => update('privileges', event.target.value)}
          />
        </div>
      </div>

      <div className="form-row">
        <div className="form-group">
          <label className="form-label">Host</label>
          <Select<HostMode>
            value={hostMode}
            options={[
              { value: 'localhost', label: 'localhost' },
              { value: '%', label: t.mysql.allHosts },
              { value: 'custom', label: t.database.custom }
            ]}
            onChange={handleHostModeChange}
          />
          {hostMode === 'custom' && (
            <input
              className="text-input"
              type="text"
              placeholder={t.mysql.hostPlaceholder}
              value={values.host}
              onChange={(event) => update('host', event.target.value)}
              style={{ marginTop: 8 }}
            />
          )}
        </div>
        <div className="form-group">
          <label className="form-label">{t.mysql.charsetInput}</label>
          <Select
            value={values.charset}
            options={[
              { value: 'utf8mb4', label: t.mysql.utf8mb4 },
              { value: 'utf8', label: 'UTF-8' },
              { value: 'latin1', label: 'Latin1' },
              { value: 'ascii', label: 'ASCII' },
              { value: 'ucs2', label: 'UCS-2' },
              { value: 'utf16', label: 'UTF-16' },
              { value: 'utf32', label: 'UTF-32' }
            ]}
            onChange={(charset) => update('charset', charset)}
          />
        </div>
      </div>

      {error && <p className="form-error">{error}</p>}
    </Modal>
  )
}
