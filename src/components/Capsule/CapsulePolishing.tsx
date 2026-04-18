import { motion, useReducedMotion } from 'framer-motion'
import { X } from 'lucide-react'
import { abortRecording } from '../../lib/tauri'
import { useAppStore } from '../../stores/appStore'
import { ScrollingText } from './ScrollingText'

export function CapsulePolishing() {
  const partialTranscript = useAppStore((s) => s.partialTranscript)
  const finalTranscript = useAppStore((s) => s.finalTranscript)
  const reduced = useReducedMotion()

  const displayText = finalTranscript || partialTranscript || 'Thinking...'

  const handleCancel = async (e: React.MouseEvent) => {
    e.stopPropagation()
    try {
      await abortRecording()
    } catch (err) {
      console.error('Failed to abort polishing:', err)
    }
  }

  return (
    <motion.div className="relative z-10 flex items-center gap-2 h-9 px-3">
      {/* Dot pulse animation */}
      <div className="flex items-center gap-[3px] flex-shrink-0 mr-1">
        {[0, 1, 2].map((i) => (
          <motion.span
            key={i}
            className="block w-[4px] h-[4px] rounded-full bg-[#a68a3d] shadow-[0_0_4px_rgba(166,138,61,0.5)]"
            animate={reduced ? undefined : { opacity: [0.3, 1, 0.3], scale: [0.8, 1.1, 0.8] }}
            transition={{
              repeat: Infinity,
              duration: 1,
              delay: i * 0.2,
              ease: 'easeInOut',
            }}
          />
        ))}
      </div>
      {displayText ? (
        <ScrollingText text={displayText} className="text-[11px] text-neutral-200 leading-snug font-medium drop-shadow-sm" />
      ) : (
        <p className="text-[11px] text-neutral-200 leading-snug truncate flex-1 min-w-0 font-medium drop-shadow-sm">Thinking...</p>
      )}
      <button
        onClick={handleCancel}
        aria-label="Cancel polishing"
        className="flex-shrink-0 p-1 rounded-full text-neutral-400 hover:text-[#a68a3d] hover:bg-[#a68a3d]/15 transition-colors bg-transparent border-none cursor-pointer"
      >
        <X size={12} />
      </button>
      {/* Bottom progress bar */}
      <div className="capsule-progress-bar" />
    </motion.div>
  )
}
