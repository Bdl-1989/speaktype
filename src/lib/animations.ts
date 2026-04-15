import type { Transition, Variants } from 'framer-motion'

// Spring config — smooth, no visible bounce
export const spring = {
  snappy: { type: 'spring', stiffness: 400, damping: 35 } as Transition,
  smooth: { type: 'spring', stiffness: 300, damping: 30 } as Transition,
  gentle: { type: 'spring', stiffness: 200, damping: 26 } as Transition,
  bouncy: { type: 'spring', stiffness: 400, damping: 28 } as Transition,
  // Jelly springs — smooth with minimal overshoot
  jelly: { type: 'spring', stiffness: 300, damping: 24 } as Transition,
  jellyGentle: { type: 'spring', stiffness: 200, damping: 22 } as Transition,
  jellyBouncy: { type: 'spring', stiffness: 350, damping: 22 } as Transition,
}

// Shared animation presets
export const slideRight: Variants = {
  initial: { opacity: 0, x: 12 },
  animate: { opacity: 1, x: 0 },
  exit: { opacity: 0, x: -12 },
}
