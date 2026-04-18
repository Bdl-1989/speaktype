import { useEffect, useRef, useState } from 'react'
import { motion } from 'framer-motion'

interface ScrollingTextProps {
  text: string
  className?: string
}

export function ScrollingText({ text, className = '' }: ScrollingTextProps) {
  const containerRef = useRef<HTMLDivElement>(null)
  const textRef = useRef<HTMLDivElement>(null)
  const [scrollProps, setScrollProps] = useState<any>({ x: 0 })
  const [isOverflowing, setIsOverflowing] = useState(false)

  useEffect(() => {
    let marqueeTimeout: ReturnType<typeof setTimeout>

    const updateScroll = () => {
      if (!containerRef.current || !textRef.current) return

      const containerWidth = containerRef.current.getBoundingClientRect().width
      const textWidth = textRef.current.getBoundingClientRect().width

      if (textWidth > containerWidth) {
        setIsOverflowing(true)
        const offset = textWidth - containerWidth
        
        // 1. Immediately scroll to the end to show the newest text
        setScrollProps({
          x: -offset,
          transition: { type: 'tween', duration: 0.3, ease: 'easeOut' }
        })

        // 2. If text doesn't change for 2 seconds, start marquee to let user read everything
        marqueeTimeout = setTimeout(() => {
          const scrollDuration = Math.max(2, offset / 25) // approx 25px per second
          setScrollProps({
            x: [-offset, 0, 0, -offset, -offset],
            transition: {
              repeat: Infinity,
              duration: scrollDuration * 2 + 4, // 2s pause at each end
              ease: 'linear',
              times: [
                0, 
                scrollDuration / (scrollDuration * 2 + 4), 
                (scrollDuration + 2) / (scrollDuration * 2 + 4), 
                (scrollDuration * 2 + 2) / (scrollDuration * 2 + 4), 
                1
              ]
            }
          })
        }, 2000)

      } else {
        setIsOverflowing(false)
        setScrollProps({ x: 0, transition: { type: 'tween', duration: 0.3, ease: 'easeOut' } })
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
      clearTimeout(marqueeTimeout)
      resizeObserver.disconnect()
    }
  }, [text])

  return (
    <div
      ref={containerRef}
      className={`overflow-hidden flex-1 min-w-0 ${className}`}
      style={{
        maskImage: isOverflowing
          ? 'linear-gradient(to right, transparent 0, black 12px, black 100%)'
          : 'none',
        WebkitMaskImage: isOverflowing
          ? 'linear-gradient(to right, transparent 0, black 12px, black 100%)'
          : 'none',
      }}
    >
      <motion.div
        ref={textRef}
        className="whitespace-nowrap inline-block px-[2px]"
        animate={scrollProps}
      >
        {text}
      </motion.div>
    </div>
  )
}
