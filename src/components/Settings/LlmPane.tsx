import { useTranslation } from 'react-i18next'
import { useAppStore } from '../../stores/appStore'
import {
  LANGUAGES,
  LLM_PROVIDER_LABEL,
  STT_PROVIDER_LABEL,
  TARGET_LANGUAGES,
} from '../../lib/constants'
import { FormField } from './shared/FormField'
import { Toggle } from './shared/Toggle'

export function LlmPane() {
  const config = useAppStore((s) => s.config)
  const updateConfig = useAppStore((s) => s.updateConfig)
  const { t } = useTranslation()

  return (
    <div className="space-y-5">
      <div className="rounded-[12px] border border-border bg-bg-secondary/50 px-3 py-3 text-[12px] text-text-secondary">
        <p>{t('settings.storedLocally')}</p>
        <p className="mt-1">
          {STT_PROVIDER_LABEL} + {LLM_PROVIDER_LABEL}
        </p>
      </div>

      <FormField label="Doubao App ID">
        <input
          type="text"
          value={config.stt_app_id}
          onChange={(e) => updateConfig({ stt_app_id: e.target.value })}
          placeholder="Enter Doubao App ID..."
          className="w-full px-3 py-2.5 bg-bg-secondary border border-border rounded-[10px] text-[13px] text-text-primary outline-none focus:border-border-focus transition-colors"
        />
      </FormField>

      <FormField label="Doubao Access Token">
        <input
          type="password"
          value={config.stt_access_token}
          onChange={(e) => updateConfig({ stt_access_token: e.target.value })}
          placeholder="Enter Doubao Access Token..."
          className="w-full px-3 py-2.5 bg-bg-secondary border border-border rounded-[10px] text-[13px] text-text-primary outline-none focus:border-border-focus transition-colors"
        />
      </FormField>

      <FormField label={t('settings.sttLanguage')}>
        <select
          value={config.stt_language}
          onChange={(e) => updateConfig({ stt_language: e.target.value })}
          className="w-full px-3 py-2.5 bg-bg-secondary border border-border rounded-[10px] text-[13px] text-text-primary outline-none focus:border-border-focus transition-colors"
        >
          {LANGUAGES.map((l) => (
            <option key={l.value} value={l.value}>
              {l.label}
            </option>
          ))}
        </select>
      </FormField>

      <FormField label="Ark API Key">
        <input
          type="password"
          value={config.llm_api_key}
          onChange={(e) => updateConfig({ llm_api_key: e.target.value })}
          placeholder="Enter Ark API Key..."
          className="w-full px-3 py-2.5 bg-bg-secondary border border-border rounded-[10px] text-[13px] text-text-primary outline-none focus:border-border-focus transition-colors"
        />
      </FormField>

      <FormField label="Doubao Endpoint ID">
        <input
          type="text"
          value={config.llm_endpoint_id}
          onChange={(e) => updateConfig({ llm_endpoint_id: e.target.value })}
          placeholder="Enter endpoint ID like ep-xxxx..."
          className="w-full px-3 py-2.5 bg-bg-secondary border border-border rounded-[10px] text-[13px] text-text-primary outline-none focus:border-border-focus transition-colors"
        />
      </FormField>

      <div className="space-y-3 pt-1">
        <Toggle
          checked={config.polish_enabled}
          onChange={(checked) => updateConfig({ polish_enabled: checked })}
          label={t('settings.enableAiPolish')}
        />
        <Toggle
          checked={config.translate_enabled}
          onChange={(checked) => updateConfig({ translate_enabled: checked })}
          label={t('settings.translationMode')}
        />
        <Toggle
          checked={config.selected_text_enabled}
          onChange={(checked) => updateConfig({ selected_text_enabled: checked })}
          label={t('settings.selectedTextContext')}
        />
        {config.selected_text_enabled && (
          <p className="text-[11px] text-text-tertiary -mt-1 ml-[52px]">
            {t('settings.selectedTextContextDesc')}
          </p>
        )}
      </div>

      {config.translate_enabled && (
        <FormField label={t('settings.targetLanguage')}>
          <select
            value={config.target_lang}
            onChange={(e) => updateConfig({ target_lang: e.target.value })}
            className="w-full px-3 py-2.5 bg-bg-secondary border border-border rounded-[10px] text-[13px] text-text-primary outline-none focus:border-border-focus transition-colors"
          >
            {TARGET_LANGUAGES.map((l) => (
              <option key={l.value} value={l.value}>
                {l.label}
              </option>
            ))}
          </select>
        </FormField>
      )}
    </div>
  )
}
