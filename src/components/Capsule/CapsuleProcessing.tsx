import { motion, useReducedMotion } from 'framer-motion'
import { Loader2, X } from 'lucide-react'
import { abortRecording } from '../../lib/tauri'
import { useAppStore } from '../../stores/appStore'
import { ScrollingText } from './ScrollingText'

export function CapsuleProcessing() {
  const partialTranscript = useAppStore((s) => s.partialTranscript)
  const finalTranscript = useAppStore((s) => s.finalTranscript)
  const reduced = useReducedMotion()

  const displayText = finalTranscript || partialTranscript || 'Transcribing...'

  const handleCancel = async (e: React.MouseEvent) => {
    e.stopPropagation()
    try {
      await abortRecording()
    } catch (err) {
      console.error('Failed to abort processing:', err)
    }
  }

  return (
    <motion.div className="relative z-10 flex items-center gap-2 h-9 px-3">
      {/* Shimmer sweep overlay */}
      <div className="capsule-shimmer" />
      <motion.div
        className="flex-shrink-0"
        animate={reduced ? undefined : { rotate: 360 }}
        transition={{ repeat: Infinity, duration: 1, ease: 'linear' }}
      >
        <Loader2 size={12} className="text-[#a68a3d] drop-shadow-sm" />
      </motion.div>
      {displayText ? (
        <ScrollingText text={displayText} className="text-[11px] text-neutral-200 leading-snug font-medium drop-shadow-sm" />
      ) : (
        <p className="text-[11px] text-neutral-200 leading-snug truncate flex-1 min-w-0 font-medium drop-shadow-sm">
          Transcribing...
          <motion.span
            className="inline-block w-[2px] h-[11px] bg-[#a68a3d]/80 ml-0.5 align-middle shadow-[0_0_4px_rgba(166,138,61,0.5)]"
            animate={reduced ? undefined : { opacity: [1, 0, 1] }}
            transition={{ repeat: Infinity, duration: 0.8 }}
          />
        </p>
      )}
      <button
        onClick={handleCancel}
        aria-label="Cancel processing"
        className="flex-shrink-0 p-1 rounded-full text-neutral-400 hover:text-[#a68a3d] hover:bg-[#a68a3d]/15 transition-colors bg-transparent border-none cursor-pointer"
      >
        <X size={12} />
      </button>
    </motion.div>
  )
}
