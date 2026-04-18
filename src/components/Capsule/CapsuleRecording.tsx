import { motion, useReducedMotion } from 'framer-motion'
import { X } from 'lucide-react'
import { abortRecording } from '../../lib/tauri'
import { Waveform } from './Waveform'
import { DurationTimer } from './DurationTimer'
import { useAppStore } from '../../stores/appStore'
import { SubtitleOverlay } from './SubtitleOverlay'
import { ScrollingText } from './ScrollingText'

export function CapsuleRecording() {
  const partialTranscript = useAppStore((s) => s.partialTranscript)
  const finalTranscript = useAppStore((s) => s.finalTranscript)
  const reduced = useReducedMotion()

  const displayText = finalTranscript || partialTranscript

  const handleCancel = async (e: React.MouseEvent) => {
    e.stopPropagation()
    try {
      await abortRecording()
    } catch (err) {
      console.error('Failed to abort recording:', err)
    }
  }

  return (
    <>
      {/* Subtitle overlay above capsule */}
      <SubtitleOverlay finalTranscript={finalTranscript} partialTranscript={partialTranscript} />

      {/* Original capsule content */}
      <motion.div className="relative z-10 flex items-center gap-2 h-9 px-3">
        {/* Gold pulse dot — gentle opacity loop */}
        <motion.div
          className="w-2 h-2 rounded-full bg-[#a68a3d] flex-shrink-0 shadow-[0_0_6px_rgba(166,138,61,0.4)]"
          animate={reduced ? undefined : { opacity: [1, 0.4, 1], scale: [1, 1.1, 1] }}
          transition={{ repeat: Infinity, duration: 1.5, ease: 'easeInOut' }}
        />
        {displayText ? (
          <ScrollingText text={displayText} className="text-[11px] text-neutral-200 leading-snug font-medium drop-shadow-sm" />
        ) : (
          <>
            <Waveform />
            <div className="flex-1" />
          </>
        )}
        <DurationTimer />
        <button
          onClick={handleCancel}
          aria-label="Cancel recording"
          className="flex-shrink-0 p-1 rounded-full text-neutral-400 hover:text-[#a68a3d] hover:bg-[#a68a3d]/15 transition-colors bg-transparent border-none cursor-pointer"
        >
          <X size={12} />
        </button>
      </motion.div>
    </>
  )
}
