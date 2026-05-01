import { useState } from 'react'
import { useTranslation } from 'react-i18next'
import { useAppStore } from '../../stores/appStore'
import type { FunasrMode, LlmProvider, SttProvider } from '../../stores/appStore'
import {
  FUNASR_MODES,
  LANGUAGES,
  LLM_PROVIDERS,
  LLM_PROVIDER_LABEL,
  STT_PROVIDERS,
  STT_PROVIDER_LABEL,
  TARGET_LANGUAGES,
} from '../../lib/constants'
import { testSttConnection } from '../../lib/tauri'
import { FormField } from './shared/FormField'
import { Toggle } from './shared/Toggle'

export function LlmPane() {
  const config = useAppStore((s) => s.config)
  const updateConfig = useAppStore((s) => s.updateConfig)
  const { t } = useTranslation()
  const [sttTestStatus, setSttTestStatus] = useState<'idle' | 'testing' | 'success' | 'failed'>(
    'idle',
  )

  const handleTestStt = async () => {
    setSttTestStatus('testing')
    try {
      const ok = await testSttConnection(config)
      setSttTestStatus(ok ? 'success' : 'failed')
    } catch {
      setSttTestStatus('failed')
    }
  }

  return (
    <div className="space-y-5">
      <div className="rounded-[12px] border border-border bg-bg-secondary/50 px-3 py-3 text-[12px] text-text-secondary">
        <p>{t('settings.storedLocally')}</p>
        <p className="mt-1">
          {STT_PROVIDER_LABEL} + {LLM_PROVIDER_LABEL}
        </p>
      </div>

      <FormField label="STT Provider">
        <select
          value={config.stt_provider}
          onChange={(e) => {
            setSttTestStatus('idle')
            updateConfig({ stt_provider: e.target.value as SttProvider })
          }}
          className="w-full px-3 py-2.5 bg-bg-secondary border border-border rounded-[10px] text-[13px] text-text-primary outline-none focus:border-border-focus transition-colors"
        >
          {STT_PROVIDERS.map((p) => (
            <option key={p.value} value={p.value}>
              {p.label}
            </option>
          ))}
        </select>
      </FormField>

      {config.stt_provider === 'doubao' ? (
        <>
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
        </>
      ) : config.stt_provider === 'sensevoice_local_timestamp' ? (
        <>
          <FormField label="SenseVoice API URL">
            <input
              type="text"
              value={config.sensevoice_api_url}
              onChange={(e) => updateConfig({ sensevoice_api_url: e.target.value })}
              placeholder="http://127.0.0.1:50000/api/v1/asr"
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

          <p className="text-[11px] text-text-tertiary">
            SenseVoice buffers VAD-filtered audio and returns only the final result with timestamp
            fields in logs.
          </p>

          <Toggle
            checked={config.sensevoice_use_itn}
            onChange={(checked) => updateConfig({ sensevoice_use_itn: checked })}
            label="Enable inverse text normalization"
          />
        </>
      ) : config.stt_provider === 'whisper_local' ? (
        <>
          <FormField label="Whisper API URL">
            <input
              type="text"
              value={config.whisper_api_url}
              onChange={(e) => updateConfig({ whisper_api_url: e.target.value })}
              placeholder="http://127.0.0.1:8001/v1/audio/transcriptions"
              className="w-full px-3 py-2.5 bg-bg-secondary border border-border rounded-[10px] text-[13px] text-text-primary outline-none focus:border-border-focus transition-colors"
            />
          </FormField>

          <FormField label="Whisper Model">
            <input
              type="text"
              value={config.whisper_model}
              onChange={(e) => updateConfig({ whisper_model: e.target.value })}
              placeholder="Systran/faster-whisper-large-v3-turbo"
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

          <p className="text-[11px] text-text-tertiary">
            Whisper buffers VAD-filtered audio and sends it to an OpenAI-compatible local
            transcription API.
          </p>
        </>
      ) : config.stt_provider === 'fireredasr2s_local_timestamp' ? (
        <>
          <FormField label="FireRedASR2S API URL">
            <input
              type="text"
              value={config.fireredasr2s_api_url}
              onChange={(e) => updateConfig({ fireredasr2s_api_url: e.target.value })}
              placeholder="http://127.0.0.1:50001/api/v1/asr"
              className="w-full px-3 py-2.5 bg-bg-secondary border border-border rounded-[10px] text-[13px] text-text-primary outline-none focus:border-border-focus transition-colors"
            />
          </FormField>

          <FormField label="FireRedASR2S Model">
            <select
              value={config.fireredasr2s_model}
              onChange={(e) => updateConfig({ fireredasr2s_model: e.target.value })}
              className="w-full px-3 py-2.5 bg-bg-secondary border border-border rounded-[10px] text-[13px] text-text-primary outline-none focus:border-border-focus transition-colors"
            >
              <option value="aed">AED</option>
              <option value="asr_system">ASR System</option>
            </select>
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

          <p className="text-[11px] text-text-tertiary">
            FireRedASR2S buffers VAD-filtered audio and returns only the final result; timestamp
            fields are logged.
          </p>
        </>
      ) : config.stt_provider === 'fireredasr2s_streaming' ? (
        <>
          <FormField label="FireRedASR2S WebSocket URL">
            <input
              type="text"
              value={config.fireredasr2s_streaming_ws_url}
              onChange={(e) => updateConfig({ fireredasr2s_streaming_ws_url: e.target.value })}
              placeholder="ws://127.0.0.1:50002/ws/asr"
              className="w-full px-3 py-2.5 bg-bg-secondary border border-border rounded-[10px] text-[13px] text-text-primary outline-none focus:border-border-focus transition-colors"
            />
          </FormField>

          <FormField label="FireRedASR2S Model">
            <select
              value={config.fireredasr2s_streaming_model}
              onChange={(e) => updateConfig({ fireredasr2s_streaming_model: e.target.value })}
              className="w-full px-3 py-2.5 bg-bg-secondary border border-border rounded-[10px] text-[13px] text-text-primary outline-none focus:border-border-focus transition-colors"
            >
              <option value="aed">AED</option>
            </select>
          </FormField>

          <p className="text-[11px] text-text-tertiary">
            FireRedASR2S Streaming uses Stream VAD to split speech and returns final results after
            each segment. It is not token-by-token streaming.
          </p>
        </>
      ) : (
        <>
          <FormField label="FunASR WebSocket URL">
            <input
              type="text"
              value={config.funasr_ws_url}
              onChange={(e) => updateConfig({ funasr_ws_url: e.target.value })}
              placeholder="ws://127.0.0.1:10096"
              className="w-full px-3 py-2.5 bg-bg-secondary border border-border rounded-[10px] text-[13px] text-text-primary outline-none focus:border-border-focus transition-colors"
            />
          </FormField>

          {config.stt_provider === 'funasr_local' ? (
            <FormField label="FunASR Mode">
              <select
                value={config.funasr_mode}
                onChange={(e) => updateConfig({ funasr_mode: e.target.value as FunasrMode })}
                className="w-full px-3 py-2.5 bg-bg-secondary border border-border rounded-[10px] text-[13px] text-text-primary outline-none focus:border-border-focus transition-colors"
              >
                {FUNASR_MODES.map((m) => (
                  <option key={m.value} value={m.value}>
                    {m.label}
                  </option>
                ))}
              </select>
            </FormField>
          ) : (
            <p className="text-[11px] text-text-tertiary">
              Offline timestamp mode buffers VAD-filtered audio and returns only the final result.
            </p>
          )}

          <Toggle
            checked={config.funasr_use_itn}
            onChange={(checked) => updateConfig({ funasr_use_itn: checked })}
            label="Enable inverse text normalization"
          />
        </>
      )}

      <div className="flex items-center gap-3">
        <button
          type="button"
          onClick={handleTestStt}
          disabled={sttTestStatus === 'testing'}
          className="px-3 py-2 rounded-[10px] bg-bg-secondary border border-border text-[13px] text-text-primary hover:border-border-focus disabled:opacity-50"
        >
          {sttTestStatus === 'testing' ? 'Testing...' : 'Test STT connection'}
        </button>
        {sttTestStatus === 'success' && (
          <span className="text-[12px] text-success">Connection successful</span>
        )}
        {sttTestStatus === 'failed' && (
          <span className="text-[12px] text-error">Connection failed</span>
        )}
      </div>

      <FormField label="LLM Provider">
        <select
          value={config.llm_provider}
          onChange={(e) => updateConfig({ llm_provider: e.target.value as LlmProvider })}
          className="w-full px-3 py-2.5 bg-bg-secondary border border-border rounded-[10px] text-[13px] text-text-primary outline-none focus:border-border-focus transition-colors"
        >
          {LLM_PROVIDERS.map((p) => (
            <option key={p.value} value={p.value}>
              {p.label}
            </option>
          ))}
        </select>
      </FormField>

      {config.llm_provider === 'ollama' ? (
        <>
          <FormField label="Ollama Base URL">
            <input
              type="text"
              value={config.ollama_base_url}
              onChange={(e) => updateConfig({ ollama_base_url: e.target.value })}
              placeholder="http://127.0.0.1:11434"
              className="w-full px-3 py-2.5 bg-bg-secondary border border-border rounded-[10px] text-[13px] text-text-primary outline-none focus:border-border-focus transition-colors"
            />
          </FormField>

          <FormField label="Ollama Model">
            <input
              type="text"
              value={config.ollama_model}
              onChange={(e) => updateConfig({ ollama_model: e.target.value })}
              placeholder="gemma4:e4b"
              className="w-full px-3 py-2.5 bg-bg-secondary border border-border rounded-[10px] text-[13px] text-text-primary outline-none focus:border-border-focus transition-colors"
            />
          </FormField>
        </>
      ) : (
        <>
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
        </>
      )}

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
