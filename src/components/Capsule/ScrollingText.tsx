import { useEffect, useRef, useState } from 'react'
import { motion } from 'framer-motion'

interface ScrollingTextProps {
  text: string
  className?: string
}

export function ScrollingText({ text, className = '' }: ScrollingTextProps) {
  const containerRef = useRef<HTMLDivElement>(null)
  const textRef = useRef<HTMLDivElement>(null)
  const [scrollOffset, setScrollOffset] = useState(0)

  useEffect(() => {
    const updateScroll = () => {
      if (!containerRef.current || !textRef.current) return

      // Force layout recalc
      const containerWidth = containerRef.current.getBoundingClientRect().width
      const textWidth = textRef.current.getBoundingClientRect().width

      if (textWidth > containerWidth) {
        const offset = textWidth - containerWidth
        setScrollOffset(-offset)
      } else {
        setScrollOffset(0)
      }
    }

    // Initial measurement after render
    const timer = setTimeout(updateScroll, 0)

    // Watch for container resize
    const resizeObserver = new ResizeObserver(updateScroll)
    if (containerRef.current) {
      resizeObserver.observe(containerRef.current)
    }

    return () => {
      clearTimeout(timer)
      resizeObserver.disconnect()
    }
  }, [text])

  return (
    <div ref={containerRef} className={`overflow-hidden flex-1 min-w-0 ${className}`}>
      <motion.div
        ref={textRef}
        className="whitespace-nowrap inline-block"
        animate={{ x: scrollOffset }}
        transition={{ type: 'tween', duration: 0.3, ease: 'easeOut' }}
      >
        {text}
      </motion.div>
    </div>
  )
}
