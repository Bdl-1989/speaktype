import { Mic, Settings, History, Sparkles, BookOpen } from 'lucide-react'
import { motion } from 'framer-motion'
import { useTranslation } from 'react-i18next'
import { spring } from '../../lib/animations'
import { useAppStore } from '../../stores/appStore'
import { useRoute } from '../../lib/router'
import { LLM_PROVIDER_LABEL, STT_PROVIDER_LABEL } from '../../lib/constants'

export function HomePage() {
  const config = useAppStore((s) => s.config)
  const history = useAppStore((s) => s.history)
  const dictionary = useAppStore((s) => s.dictionary)
  const { navigate } = useRoute()
  const { t } = useTranslation()

  const now = new Date()
  const today = `${now.getFullYear()}-${String(now.getMonth() + 1).padStart(2, '0')}-${String(now.getDate()).padStart(2, '0')}`
  const todayCount = history.filter((h) => h.created_at.startsWith(today)).length
  const latest = history[0]

  return (
    <div className="p-6 space-y-6">
      <div className="rounded-[18px] p-5 jelly-card">
        <div className="flex items-center gap-3 mb-2">
          <div
            className="w-9 h-9 rounded-[10px] flex items-center justify-center"
            style={{
              background: 'linear-gradient(145deg, rgba(42,187,167,0.15), rgba(42,187,167,0.08))',
            }}
          >
            <Mic size={18} className="text-text-secondary" />
          </div>
          <h2 className="text-[17px] font-semibold">{t('home.welcome')}</h2>
        </div>
        <p className="text-[13px] text-text-secondary leading-relaxed">
          {t('home.description', { hotkey: config.hotkey })}
        </p>
      </div>

      <div className="grid grid-cols-3 gap-3">
        <StatCard label={t('home.totalRecordings')} value={history.length} />
        <StatCard label={t('home.today')} value={todayCount} />
        <StatCard label={t('settings.dictionary')} value={dictionary.length} />
      </div>

      <div className="rounded-[18px] p-5 jelly-card">
        <h3 className="text-[13px] font-medium mb-3">{t('home.currentConfig')}</h3>
        <div className="space-y-2 text-[13px]">
          <Row label={t('home.sttProvider')} value={STT_PROVIDER_LABEL} />
          <Row label={t('home.llmProvider')} value={LLM_PROVIDER_LABEL} />
          <Row
            label={t('home.aiPolish')}
            value={config.polish_enabled ? t('home.enabled') : t('home.disabled')}
          />
          <Row
            label={t('settings.selectedTextContext')}
            value={config.selected_text_enabled ? t('home.enabled') : t('home.disabled')}
          />
        </div>
      </div>

      {latest && (
        <div className="rounded-[18px] p-5 jelly-card">
          <div className="flex items-center gap-2 mb-3">
            <Sparkles size={16} className="text-text-secondary" />
            <h3 className="text-[13px] font-medium">{t('history.title')}</h3>
          </div>
          <p className="text-[13px] text-text-primary leading-relaxed">{latest.polished_text}</p>
          <p className="text-[11px] text-text-tertiary mt-2">
            {latest.created_at.split('T')[1]?.slice(0, 5) || ''} · {latest.app_name}
          </p>
        </div>
      )}

      <div className="grid grid-cols-3 gap-3">
        <QuickAction
          icon={Settings}
          label={t('nav.settings')}
          onClick={() => navigate('settings')}
        />
        <QuickAction
          icon={History}
          label={t('nav.history')}
          onClick={() => navigate('history')}
        />
        <QuickAction
          icon={BookOpen}
          label={t('settings.dictionary')}
          onClick={() => navigate('settings')}
        />
      </div>
    </div>
  )
}

function StatCard({ label, value }: { label: string; value: number }) {
  return (
    <div className="rounded-[18px] p-4 jelly-card">
      <p className="text-[11px] text-text-tertiary uppercase tracking-wider mb-1">{label}</p>
      <p className="text-[22px] font-semibold">{value}</p>
    </div>
  )
}

function Row({ label, value }: { label: string; value: string }) {
  return (
    <div className="flex justify-between gap-3">
      <span className="text-text-secondary">{label}</span>
      <span className="text-text-primary font-medium text-right">{value}</span>
    </div>
  )
}

function QuickAction({
  icon: Icon,
  label,
  onClick,
}: {
  icon: typeof Mic
  label: string
  onClick: () => void
}) {
  return (
    <motion.button
      onClick={onClick}
      whileHover={{ scale: 1.04 }}
      whileTap={{ scaleX: 1.06, scaleY: 0.94 }}
      transition={spring.jellyGentle}
      className="flex items-center gap-2.5 rounded-[14px] p-4 cursor-pointer text-left jelly-btn"
    >
      <Icon size={16} className="text-text-secondary" />
      <span className="text-[13px] font-medium">{label}</span>
    </motion.button>
  )
}
