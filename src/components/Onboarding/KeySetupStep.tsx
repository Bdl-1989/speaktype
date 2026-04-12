import { useAppStore } from '../../stores/appStore'
import { LANGUAGES, LLM_PROVIDER_LABEL, STT_PROVIDER_LABEL } from '../../lib/constants'

export function KeySetupStep() {
  const config = useAppStore((s) => s.config)
  const updateConfig = useAppStore((s) => s.updateConfig)

  return (
    <div className="space-y-5">
      <Field label="Doubao App ID" hint={`Used for ${STT_PROVIDER_LABEL}`}>
        <input
          type="text"
          value={config.stt_app_id}
          onChange={(e) => updateConfig({ stt_app_id: e.target.value })}
          placeholder="Enter Doubao App ID..."
          className="w-full px-3 py-2.5 bg-bg-secondary border border-border rounded-[10px] text-[13px] text-text-primary outline-none focus:border-border-focus transition-colors"
        />
      </Field>

      <Field label="Doubao Access Token">
        <input
          type="password"
          value={config.stt_access_token}
          onChange={(e) => updateConfig({ stt_access_token: e.target.value })}
          placeholder="Enter Doubao Access Token..."
          className="w-full px-3 py-2.5 bg-bg-secondary border border-border rounded-[10px] text-[13px] text-text-primary outline-none focus:border-border-focus transition-colors"
        />
      </Field>

      <Field label="Speech Language">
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
      </Field>

      <Field label="Ark API Key" hint={`Used for ${LLM_PROVIDER_LABEL}`}>
        <input
          type="password"
          value={config.llm_api_key}
          onChange={(e) => updateConfig({ llm_api_key: e.target.value })}
          placeholder="Enter Ark API Key..."
          className="w-full px-3 py-2.5 bg-bg-secondary border border-border rounded-[10px] text-[13px] text-text-primary outline-none focus:border-border-focus transition-colors"
        />
      </Field>

      <Field label="Doubao Endpoint ID">
        <input
          type="text"
          value={config.llm_endpoint_id}
          onChange={(e) => updateConfig({ llm_endpoint_id: e.target.value })}
          placeholder="Enter endpoint ID like ep-xxxx..."
          className="w-full px-3 py-2.5 bg-bg-secondary border border-border rounded-[10px] text-[13px] text-text-primary outline-none focus:border-border-focus transition-colors"
        />
      </Field>
    </div>
  )
}

function Field({
  label,
  hint,
  children,
}: {
  label: string
  hint?: string
  children: React.ReactNode
}) {
  return (
    <div>
      <label className="block text-[13px] font-medium text-text-secondary mb-2">{label}</label>
      {children}
      {hint ? <p className="text-[11px] text-text-tertiary mt-1.5">{hint}</p> : null}
    </div>
  )
}
