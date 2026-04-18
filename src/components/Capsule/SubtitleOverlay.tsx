import { AnimatePresence, motion, useReducedMotion } from 'framer-motion'
import { useEffect, useRef, useState } from 'react'

interface TranscriptSegment {
  id: string
  text: string
  timestamp: number
}

interface SubtitleOverlayProps {
  finalTranscript: string
  partialTranscript: string
}

export function SubtitleOverlay({ finalTranscript, partialTranscript }: SubtitleOverlayProps) {
  const [segments, setSegments] = useState<TranscriptSegment[]>([])
  const prevTranscriptRef = useRef('')
  const reduced = useReducedMotion()

  // Detect new text and split into segments
  useEffect(() => {
    if (!finalTranscript) {
      setSegments([])
      prevTranscriptRef.current = ''
      return
    }

    const prev = prevTranscriptRef.current
    if (finalTranscript.length > prev.length) {
      const newText = finalTranscript.slice(prev.length).trim()

      if (newText) {
        const newSegments = splitIntoSegments(newText)

        setSegments((current) => {
          const updated = [...current, ...newSegments]
          // Keep only last 5 segments for performance
          return updated.slice(-5)
        })
      }
    }

    prevTranscriptRef.current = finalTranscript
  }, [finalTranscript])

  // Split text into displayable segments
  function splitIntoSegments(text: string): TranscriptSegment[] {
    // Split by sentence boundaries (. ! ?) or commas for long text
    const sentences = text.split(/(?<=[.!?])\s+/)
    const segments: TranscriptSegment[] = []

    sentences.forEach((sentence) => {
      const trimmed = sentence.trim()
      if (!trimmed) return

      // If sentence is too long (>80 chars), split by commas
      if (trimmed.length > 80) {
        const phrases = trimmed.split(/(?<=,)\s+/)
        phrases.forEach((phrase) => {
          if (phrase.trim()) {
            segments.push({
              id: `seg-${Date.now()}-${Math.random()}`,
              text: phrase.trim(),
              timestamp: Date.now(),
            })
          }
        })
      } else {
        segments.push({
          id: `seg-${Date.now()}-${Math.random()}`,
          text: trimmed,
          timestamp: Date.now(),
        })
      }
    })

    return segments
  }

  // Don't show overlay if no segments
  if (segments.length === 0 && !partialTranscript) {
    return null
  }

  return (
    <div className="absolute bottom-full left-0 right-0 mb-3 pointer-events-none">
      <div className="relative w-full max-h-[200px] overflow-hidden">
        {/* Gradient fade at top */}
        <div className="absolute top-0 left-0 right-0 h-12 bg-gradient-to-b from-black/80 to-transparent z-10 pointer-events-none" />

        {/* Gradient fade at bottom */}
        <div className="absolute bottom-0 left-0 right-0 h-12 bg-gradient-to-t from-black/80 to-transparent z-10 pointer-events-none" />

        {/* Scrolling segments container */}
        <div className="flex flex-col-reverse items-center justify-end min-h-[120px] px-4 py-3">
          <AnimatePresence mode="popLayout">
            {segments.slice(-3).map((segment, index) => {
              const isNewest = index === segments.slice(-3).length - 1
              return (
                <motion.div
                  key={segment.id}
                  layout
                  initial={reduced ? { opacity: 0 } : { opacity: 0, y: 40, scale: 0.9 }}
                  animate={
                    reduced
                      ? { opacity: isNewest ? 1 : 0.6 }
                      : {
                          opacity: isNewest ? 1 : 0.6,
                          y: 0,
                          scale: 1,
                        }
                  }
                  exit={reduced ? { opacity: 0 } : { opacity: 0, y: -40, scale: 0.9 }}
                  transition={{
                    layout: { type: 'spring', stiffness: 300, damping: 30 },
                    opacity: { duration: 0.4 },
                    y: { type: 'spring', stiffness: 200, damping: 25 },
                    scale: { duration: 0.3 },
                  }}
                  className="w-full text-center mb-2"
                >
                  <p className="text-[13px] leading-relaxed font-medium text-accent drop-shadow-[0_0_8px_rgba(201,168,76,0.9)] px-4 py-1.5 rounded-full bg-[#0a0a0a]/80 backdrop-blur-md border border-accent/50 shadow-[0_4px_16px_rgba(0,0,0,0.8)] inline-block max-w-full">
                    {segment.text}
                  </p>
                </motion.div>
              )
            })}

            {/* Show partial transcript as dimmed preview */}
            {partialTranscript && (
              <motion.div
                key="partial"
                layout
                initial={{ opacity: 0 }}
                animate={{ opacity: 0.4 }}
                exit={{ opacity: 0 }}
                className="w-full text-center mb-2"
              >
                <p className="text-[12px] leading-relaxed font-normal text-accent/60 drop-shadow-[0_0_6px_rgba(201,168,76,0.4)] px-4 py-1 rounded-full bg-[#0a0a0a]/60 backdrop-blur-sm border border-accent/30 inline-block max-w-full">
                  {partialTranscript}
                </p>
              </motion.div>
            )}
          </AnimatePresence>
        </div>
      </div>
    </div>
  )
}
