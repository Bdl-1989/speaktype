import { AnimatePresence, motion } from 'framer-motion'
import { useAppStore } from '../../stores/appStore'
import { saveOnboardingCompleted, updateConfig as saveConfig } from '../../lib/tauri'
import { OnboardingLayout } from './OnboardingLayout'
import { WelcomeStep } from './WelcomeStep'
import { DoneStep } from './DoneStep'
import { slideRight } from '../../lib/animations'
import { KeySetupStep } from './KeySetupStep'

const TOTAL_STEPS = 3

export function Onboarding() {
  const step = useAppStore((s) => s.onboardingStep)
  const setStep = useAppStore((s) => s.setOnboardingStep)
  const setOnboardingCompleted = useAppStore((s) => s.setOnboardingCompleted)
  const config = useAppStore((s) => s.config)

  const titles = [
    {
      title: 'Welcome to OpenTypeless',
      subtitle: 'A lightweight voice-to-text tool for any desktop app',
    },
    {
      title: 'Add Your API Keys',
      subtitle: 'Enter your own speech and AI keys to start using the app',
    },
    { title: 'Setup Complete', subtitle: undefined },
  ]

  const canNext =
    step === 0 ||
    step === 2 ||
    (config.stt_app_id.trim().length > 0 &&
      config.stt_access_token.trim().length > 0 &&
      config.llm_endpoint_id.trim().length > 0 &&
      config.llm_api_key.trim().length > 0)

  const handleNext = async () => {
    if (step < TOTAL_STEPS - 1) {
      await saveConfig(config).catch(() => {})
      setStep(step + 1)
      return
    }

    await saveConfig(config)
    await saveOnboardingCompleted()
    setOnboardingCompleted(true)
  }

  const handleBack = async () => {
    if (step <= 0) return
    await saveConfig(config).catch(() => {})
    setStep(step - 1)
  }

  const handleSkip = async () => {
    await saveConfig(config).catch(() => {})
    await saveOnboardingCompleted()
    setOnboardingCompleted(true)
  }

  return (
    <OnboardingLayout
      step={step}
      totalSteps={TOTAL_STEPS}
      title={titles[step].title}
      subtitle={titles[step].subtitle}
      canNext={canNext}
      canBack={step > 0}
      nextLabel={step === TOTAL_STEPS - 1 ? 'Get Started' : 'Next'}
      onNext={handleNext}
      onBack={handleBack}
      onSkip={step < TOTAL_STEPS - 1 ? handleSkip : undefined}
    >
      <AnimatePresence mode="wait">
        <motion.div
          key={step}
          variants={slideRight}
          initial="initial"
          animate="animate"
          exit="exit"
          transition={{ duration: 0.2 }}
        >
          {step === 0 && <WelcomeStep />}
          {step === 1 && <KeySetupStep />}
          {step === 2 && <DoneStep />}
        </motion.div>
      </AnimatePresence>
    </OnboardingLayout>
  )
}
