import { useState, useMemo } from 'react'
import { AnimatePresence, motion } from 'framer-motion'
import { useTranslation } from 'react-i18next'
import { Search, Copy, Trash2 } from 'lucide-react'
import { spring } from '../../lib/animations'
import { useAppStore } from '../../stores/appStore'
import { clearHistory } from '../../lib/tauri'
import { toast } from '../Toast'

export function History() {
  const history = useAppStore((s) => s.history)
  const setHistory = useAppStore((s) => s.setHistory)
  const { t } = useTranslation()
  const [search, setSearch] = useState('')
  const [copiedId, setCopiedId] = useState<number | null>(null)

  const filtered = useMemo(
    () =>
      search
        ? history.filter(
            (h) =>
              h.polished_text.includes(search) ||
              h.raw_text.includes(search) ||
              h.app_name.includes(search),
          )
        : history,
    [history, search],
  )

  const handleCopy = (id: number, text: string) => {
    navigator.clipboard
      .writeText(text)
      .then(() => {
        setCopiedId(id)
        setTimeout(() => setCopiedId(null), 1500)
      })
      .catch(() => {
        toast.error(t('history.failedToCopy'))
      })
  }

  const handleClear = async () => {
    if (!window.confirm(t('history.clearConfirm'))) return
    try {
      await clearHistory()
      setHistory([])
    } catch (e) {
      console.error('Failed to clear history:', e)
      toast.error(t('history.failedToClear'))
    }
  }

  // Group by date
  const grouped = useMemo(() => {
    const map = new Map<string, typeof filtered>()
    for (const entry of filtered) {
      const date = entry.created_at.split('T')[0] || entry.created_at.split(' ')[0]
      const today = new Date().toISOString().split('T')[0]
      const yesterday = new Date(Date.now() - 86400000).toISOString().split('T')[0]
      const label =
        date === today ? t('history.today') : date === yesterday ? t('history.yesterday') : date
      if (!map.has(label)) map.set(label, [])
      map.get(label)!.push(entry)
    }
    return map
  }, [filtered, t])

  return (
    <div className="w-full h-full bg-bg-primary text-text-primary flex flex-col relative overflow-hidden">
      {/* Ambient gold glow background */}
      <div className="absolute inset-0 pointer-events-none opacity-[0.03]">
        <div className="absolute top-0 right-1/4 w-96 h-96 bg-accent rounded-full blur-[120px]" />
        <div className="absolute bottom-1/3 left-1/4 w-80 h-80 bg-accent rounded-full blur-[100px]" />
      </div>

      {/* Header with gold accent line */}
      <div className="relative px-5 pt-4 pb-3 border-b border-border">
        <div className="flex items-center gap-2.5">
          <div className="w-1 h-5 bg-gradient-to-b from-accent to-accent/40 rounded-full" />
          <h2 className="text-[15px] font-semibold tracking-tight bg-gradient-to-r from-text-primary to-text-secondary bg-clip-text text-transparent">
            {t('history.title')}
          </h2>
        </div>
        {/* Subtle gold shimmer line */}
        <div className="absolute bottom-0 left-0 right-0 h-[1px] bg-gradient-to-r from-transparent via-accent/20 to-transparent" />
      </div>

      {/* Search with enhanced gold focus */}
      <div className="relative px-5 py-4">
        <div className="relative group">
          <Search
            size={14}
            className="absolute left-3.5 top-1/2 -translate-y-1/2 text-text-tertiary group-focus-within:text-accent transition-colors duration-300"
          />
          <input
            value={search}
            onChange={(e) => setSearch(e.target.value)}
            placeholder={t('history.searchPlaceholder')}
            className="w-full pl-9 pr-4 py-3 bg-bg-secondary/60 backdrop-blur-sm border border-border rounded-[16px] text-[13px] text-text-primary placeholder:text-text-tertiary outline-none focus:bg-bg-secondary focus:border-accent/40 focus:shadow-[0_0_0_3px_rgba(201,168,76,0.08)] transition-all duration-300"
            style={{ transform: 'none' }}
          />
          {/* Gold glow on focus */}
          <div className="absolute inset-0 rounded-[16px] opacity-0 group-focus-within:opacity-100 transition-opacity duration-300 pointer-events-none">
            <div className="absolute inset-0 rounded-[16px] bg-gradient-to-r from-accent/5 via-accent/10 to-accent/5 blur-xl" />
          </div>
        </div>
      </div>

      {/* List with enhanced cards */}
      <div className="flex-1 overflow-y-auto px-5 pb-4 relative">
        {filtered.length === 0 ? (
          <div className="flex items-center justify-center h-full">
            <div className="text-center">
              <div className="w-16 h-16 mx-auto mb-4 rounded-full bg-gradient-to-br from-accent/10 to-accent/5 flex items-center justify-center">
                <Search size={24} className="text-accent/40" />
              </div>
              <p className="text-text-tertiary text-[13px] leading-relaxed">
                {search ? (
                  t('history.noResults')
                ) : (
                  <>
                    {t('history.noHistory')}
                    <br />
                    <span className="text-[12px] text-text-tertiary/60">{t('history.noHistoryHint')}</span>
                  </>
                )}
              </p>
            </div>
          </div>
        ) : (
          <AnimatePresence>
            {Array.from(grouped.entries()).map(([label, entries]) => (
              <div key={label} className="mb-6">
                {/* Date header with gold accent */}
                <div className="flex items-center gap-2 mb-3 px-1">
                  <div className="flex-1 h-[1px] bg-gradient-to-r from-transparent via-border to-border" />
                  <h3 className="text-[11px] font-semibold text-accent uppercase tracking-[0.08em] px-2">
                    {label}
                  </h3>
                  <div className="flex-1 h-[1px] bg-gradient-to-r from-border via-border to-transparent" />
                </div>

                <div className="space-y-5">
                  {entries.map((entry, idx) => (
                    <motion.div
                      key={entry.id}
                      initial={{ opacity: 0, y: 30, scale: 0.9, rotateX: -15 }}
                      animate={{ opacity: 1, y: 0, scale: 1, rotateX: 0 }}
                      transition={{
                        delay: idx * 0.08,
                        duration: 0.6,
                        type: 'spring',
                        stiffness: 200,
                        damping: 18
                      }}
                      whileHover={{ scale: 1.03, y: -6, rotateX: 2 }}
                      style={{ perspective: '1000px', transformStyle: 'preserve-3d' }}
                      className="group relative"
                    >
                      {/* Mega outer glow - triple layer */}
                      <div className="absolute -inset-4 rounded-[26px] bg-gradient-to-br from-accent via-[#e0bc5a] to-accent opacity-60 group-hover:opacity-100 transition-all duration-700 blur-3xl animate-pulse" style={{ animationDuration: '3s' }} />
                      <div className="absolute -inset-3 rounded-[26px] bg-gradient-to-tr from-accent/60 via-transparent to-accent/60 opacity-40 group-hover:opacity-80 transition-all duration-700 blur-2xl" />
                      <div className="absolute -inset-2 rounded-[26px] bg-accent/50 opacity-50 group-hover:opacity-90 transition-all duration-500 blur-xl" />

                      {/* Main card with 3D effect */}
                      <div className="relative rounded-[26px] overflow-hidden shadow-[0_20px_60px_rgba(0,0,0,0.9),0_0_40px_rgba(201,168,76,0.3),inset_0_1px_0_rgba(201,168,76,0.3)] group-hover:shadow-[0_30px_80px_rgba(0,0,0,1),0_0_60px_rgba(201,168,76,0.6),inset_0_1px_0_rgba(201,168,76,0.5)] transition-all duration-700">

                        {/* Animated gradient base */}
                        <div className="absolute inset-0 bg-gradient-to-br from-[#2a2010] via-[#0f0f0f] to-[#000000] group-hover:from-[#332815] group-hover:via-[#141414] transition-all duration-700" />

                        {/* Multiple animated gold overlays */}
                        <div className="absolute inset-0 opacity-25 group-hover:opacity-45 transition-opacity duration-700">
                          <div className="absolute inset-0 bg-[radial-gradient(circle_at_10%_10%,rgba(201,168,76,0.6),transparent_35%)] animate-pulse" style={{ animationDuration: '4s' }} />
                          <div className="absolute inset-0 bg-[radial-gradient(circle_at_90%_90%,rgba(224,188,90,0.5),transparent_35%)] animate-pulse" style={{ animationDuration: '5s', animationDelay: '1s' }} />
                          <div className="absolute inset-0 bg-[radial-gradient(circle_at_50%_50%,rgba(201,168,76,0.3),transparent_50%)] animate-pulse" style={{ animationDuration: '6s', animationDelay: '2s' }} />
                        </div>

                        {/* Diagonal gold stripes pattern */}
                        <div className="absolute inset-0 opacity-[0.03] group-hover:opacity-[0.06] transition-opacity duration-700" style={{ backgroundImage: 'repeating-linear-gradient(45deg, transparent, transparent 20px, rgba(201,168,76,0.4) 20px, rgba(201,168,76,0.4) 21px)' }} />

                        {/* Multiple shimmer sweeps */}
                        <div className="absolute inset-0">
                          <div className="absolute inset-0 bg-gradient-to-r from-transparent via-accent/50 to-transparent -translate-x-full group-hover:translate-x-full transition-transform duration-1200 ease-out" />
                          <div className="absolute inset-0 bg-gradient-to-l from-transparent via-[#e0bc5a]/40 to-transparent translate-x-full group-hover:-translate-x-full transition-transform duration-1400 ease-out delay-200" />
                        </div>

                        {/* Quad border system with glow */}
                        <div className="absolute inset-0 rounded-[26px] border-[4px] border-accent/60 group-hover:border-accent transition-all duration-500 shadow-[inset_0_0_20px_rgba(201,168,76,0.2)] group-hover:shadow-[inset_0_0_30px_rgba(201,168,76,0.4)]" />
                        <div className="absolute inset-[4px] rounded-[22px] border-2 border-accent/40 group-hover:border-accent/70 transition-all duration-500" />
                        <div className="absolute inset-[7px] rounded-[19px] border border-accent/25 group-hover:border-accent/50 transition-all duration-500" />

                        {/* Top and bottom gold bars with animation */}
                        <div className="absolute top-0 left-0 right-0 h-[2px] bg-gradient-to-r from-transparent via-accent to-transparent opacity-90 group-hover:opacity-100 transition-opacity duration-500 shadow-[0_0_10px_rgba(201,168,76,0.8)]" />
                        <div className="absolute bottom-0 left-0 right-0 h-[2px] bg-gradient-to-r from-transparent via-[#e0bc5a] to-transparent opacity-90 group-hover:opacity-100 transition-opacity duration-500 shadow-[0_0_10px_rgba(224,188,90,0.8)]" />

                        {/* Massive corner decorations with animation */}
                        <div className="absolute top-0 left-0 w-32 h-32 opacity-85 group-hover:opacity-100 transition-all duration-700 group-hover:scale-110">
                          <div className="absolute top-0 left-0 w-full h-full bg-gradient-to-br from-accent/60 via-accent/25 to-transparent rounded-br-[50px]" />
                          <div className="absolute top-0 left-0 w-12 h-[4px] bg-gradient-to-r from-accent via-[#e0bc5a] to-accent/40 shadow-[0_0_12px_rgba(201,168,76,1),0_0_24px_rgba(201,168,76,0.5)]" />
                          <div className="absolute top-0 left-0 w-[4px] h-12 bg-gradient-to-b from-accent via-[#e0bc5a] to-accent/40 shadow-[0_0_12px_rgba(201,168,76,1),0_0_24px_rgba(201,168,76,0.5)]" />
                          {/* Corner sparkles */}
                          <div className="absolute top-2 left-2 w-2 h-2 rounded-full bg-[#e0bc5a] shadow-[0_0_10px_rgba(224,188,90,1)] animate-pulse" style={{ animationDuration: '2s' }} />
                          <div className="absolute top-6 left-6 w-1.5 h-1.5 rounded-full bg-accent shadow-[0_0_8px_rgba(201,168,76,1)] animate-pulse" style={{ animationDuration: '2.5s', animationDelay: '0.5s' }} />
                        </div>

                        <div className="absolute bottom-0 right-0 w-36 h-36 opacity-85 group-hover:opacity-100 transition-all duration-700 delay-100 group-hover:scale-110">
                          <div className="absolute bottom-0 right-0 w-full h-full bg-gradient-to-tl from-accent/60 via-accent/25 to-transparent rounded-tl-[50px]" />
                          <div className="absolute bottom-0 right-0 w-12 h-[4px] bg-gradient-to-l from-accent via-[#e0bc5a] to-accent/40 shadow-[0_0_12px_rgba(201,168,76,1),0_0_24px_rgba(201,168,76,0.5)]" />
                          <div className="absolute bottom-0 right-0 w-[4px] h-12 bg-gradient-to-t from-accent via-[#e0bc5a] to-accent/40 shadow-[0_0_12px_rgba(201,168,76,1),0_0_24px_rgba(201,168,76,0.5)]" />
                          {/* Corner sparkles */}
                          <div className="absolute bottom-2 right-2 w-2 h-2 rounded-full bg-[#e0bc5a] shadow-[0_0_10px_rgba(224,188,90,1)] animate-pulse" style={{ animationDuration: '2s', animationDelay: '1s' }} />
                          <div className="absolute bottom-6 right-6 w-1.5 h-1.5 rounded-full bg-accent shadow-[0_0_8px_rgba(201,168,76,1)] animate-pulse" style={{ animationDuration: '2.5s', animationDelay: '1.5s' }} />
                        </div>

                        {/* Content */}
                        <div className="relative px-7 py-6 flex items-start gap-5">

                          {/* Mega pulsing gold orb */}
                          <div className="flex-shrink-0 mt-2.5">
                            <div className="relative w-4 h-4">
                              <div className="absolute inset-0 rounded-full bg-gradient-to-br from-[#e0bc5a] to-accent shadow-[0_0_20px_rgba(201,168,76,1),0_0_40px_rgba(201,168,76,0.7),0_0_60px_rgba(201,168,76,0.4)]" />
                              <div className="absolute -inset-2 rounded-full bg-accent/50 animate-ping" style={{ animationDuration: '2s' }} />
                              <div className="absolute -inset-1 rounded-full bg-accent/30 animate-ping" style={{ animationDuration: '2s', animationDelay: '0.5s' }} />
                              <div className="absolute inset-[3px] rounded-full bg-[#f0d070] shadow-[inset_0_1px_2px_rgba(255,255,255,0.5)]" />
                            </div>
                          </div>

                          <div className="flex-1 min-w-0 break-words">
                            {/* Enhanced text with gold glow */}
                            <p className="text-[14.5px] text-text-primary leading-[1.85] break-words whitespace-pre-wrap font-normal tracking-[-0.01em] selection:bg-accent/50 selection:text-[#0a0a0a] drop-shadow-[0_1px_2px_rgba(0,0,0,0.5)]">
                              {entry.polished_text}
                            </p>

                            {/* Ultra luxe metadata bar */}
                            <div className="flex items-center gap-3.5 mt-5 pt-4 border-t-2 border-accent/40 group-hover:border-accent/60 transition-colors duration-500">
                              <div className="relative flex items-center gap-2.5 px-4 py-2 rounded-full bg-gradient-to-r from-accent/30 via-accent/20 to-accent/30 border-[3px] border-accent/60 shadow-[0_0_20px_rgba(201,168,76,0.4),inset_0_1px_3px_rgba(201,168,76,0.3)] group-hover:shadow-[0_0_30px_rgba(201,168,76,0.6),inset_0_1px_3px_rgba(201,168,76,0.5)] transition-all duration-500">
                                <div className="absolute inset-0 rounded-full bg-gradient-to-r from-transparent via-accent/20 to-transparent animate-pulse" style={{ animationDuration: '3s' }} />
                                <div className="relative w-2 h-2 rounded-full bg-gradient-to-br from-[#e0bc5a] to-accent shadow-[0_0_10px_rgba(201,168,76,1),0_0_20px_rgba(201,168,76,0.6)]" />
                                <span className="relative text-[12px] text-accent font-black tracking-wider uppercase drop-shadow-[0_1px_2px_rgba(0,0,0,0.8)]">
                                  {entry.created_at.split('T')[1]?.slice(0, 5) || ''}
                                </span>
                              </div>
                              <span className="text-[13px] text-accent/50 font-black">◆</span>
                              <span className="text-[13px] text-text-secondary font-semibold tracking-wide drop-shadow-[0_1px_2px_rgba(0,0,0,0.5)]">
                                {entry.app_name}
                              </span>
                            </div>
                          </div>

                          {/* Epic copy button */}
                          <motion.button
                            onClick={() => handleCopy(entry.id, entry.polished_text)}
                            whileHover={{ scale: 1.2, rotate: 10 }}
                            whileTap={{ scale: 0.85, rotate: -10 }}
                            transition={{ type: 'spring', stiffness: 500, damping: 15 }}
                            className="relative opacity-0 group-hover:opacity-100 p-3 rounded-[12px] cursor-pointer flex-shrink-0 transition-all duration-300 overflow-hidden"
                            aria-label={`Copy text: ${entry.polished_text.slice(0, 30)}`}
                          >
                            {/* Button layers */}
                            <div className="absolute inset-0 bg-gradient-to-br from-accent/30 to-accent/20 rounded-[12px]" />
                            <div className="absolute inset-0 border-[3px] border-accent/70 rounded-[12px] shadow-[0_0_20px_rgba(201,168,76,0.5),inset_0_1px_3px_rgba(201,168,76,0.3)]" />
                            <div className="absolute inset-0 bg-gradient-to-br from-transparent via-accent/20 to-transparent opacity-0 hover:opacity-100 transition-opacity duration-300 rounded-[12px]" />

                            {/* Animated sparkles */}
                            <div className="absolute top-1 right-1 w-1.5 h-1.5 rounded-full bg-[#e0bc5a] shadow-[0_0_8px_rgba(224,188,90,1)] animate-pulse" style={{ animationDuration: '1.5s' }} />
                            <div className="absolute bottom-1 left-1 w-1 h-1 rounded-full bg-accent shadow-[0_0_6px_rgba(201,168,76,1)] animate-pulse" style={{ animationDuration: '2s', animationDelay: '0.5s' }} />

                            <Copy size={16} strokeWidth={3} className="relative z-10 text-accent drop-shadow-[0_0_4px_rgba(201,168,76,0.8)]" />
                          </motion.button>

                          {/* Epic copied confirmation */}
                          {copiedId === entry.id && (
                            <motion.div
                              initial={{ opacity: 0, scale: 0.5, rotate: -20 }}
                              animate={{ opacity: 1, scale: 1, rotate: 0 }}
                              exit={{ opacity: 0, scale: 0.5, rotate: 20 }}
                              transition={{ type: 'spring', stiffness: 500, damping: 20 }}
                              className="absolute top-5 right-5 px-4 py-2 rounded-full bg-gradient-to-r from-accent via-[#e0bc5a] to-accent border-[3px] border-[#f0d070] shadow-[0_0_30px_rgba(201,168,76,1),0_8px_20px_rgba(0,0,0,0.6)]"
                            >
                              <div className="absolute inset-0 rounded-full bg-gradient-to-r from-transparent via-white/30 to-transparent animate-pulse" style={{ animationDuration: '1s' }} />
                              <span className="relative text-[12px] text-[#0a0a0a] font-black uppercase tracking-wider drop-shadow-[0_1px_1px_rgba(255,255,255,0.5)]">
                                {t('history.copied')}
                              </span>
                            </motion.div>
                          )}
                        </div>

                        {/* Bottom depth shadow */}
                        <div className="absolute bottom-0 left-0 right-0 h-12 bg-gradient-to-t from-black/30 to-transparent opacity-60 group-hover:opacity-80 transition-opacity duration-500 pointer-events-none" />
                      </div>

                      {/* 3D reflection below card */}
                      <div className="absolute -bottom-2 left-8 right-8 h-3 bg-gradient-to-b from-accent/15 to-transparent opacity-0 group-hover:opacity-100 transition-opacity duration-700 blur-lg" />
                    </motion.div>
                  ))}
                </div>
              </div>
            ))}
          </AnimatePresence>
        )}
      </div>

      {/* Clear button with luxe gold styling */}
      {history.length > 0 && (
        <div className="relative px-5 py-4 border-t border-border bg-bg-primary/80 backdrop-blur-sm">
          {/* Top gold shimmer */}
          <div className="absolute top-0 left-0 right-0 h-[1px] bg-gradient-to-r from-transparent via-accent/20 to-transparent" />

          <motion.button
            onClick={handleClear}
            whileHover={{ scale: 1.02 }}
            whileTap={{ scale: 0.98 }}
            transition={{ type: 'spring', stiffness: 400, damping: 17 }}
            className="group relative flex items-center justify-center gap-2 w-full py-2.5 text-[12px] font-medium text-text-tertiary rounded-[12px] cursor-pointer transition-all duration-300 overflow-hidden border border-border/40 hover:border-error/30 hover:text-error bg-bg-secondary/40 hover:bg-error/5"
          >
            {/* Animated background on hover */}
            <div className="absolute inset-0 bg-gradient-to-r from-error/0 via-error/5 to-error/0 opacity-0 group-hover:opacity-100 transition-opacity duration-300" />

            <Trash2 size={13} className="relative z-10 transition-transform duration-300 group-hover:scale-110" />
            <span className="relative z-10">{t('history.clearAll')}</span>
          </motion.button>
        </div>
      )}
    </div>
  )
}
