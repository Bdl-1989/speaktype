export const APP_NAME = 'OpenTypeless'
export const APP_VERSION = 'v0.1.0'
export const APP_REPO_URL = 'https://github.com/tover0314-w/opentypeless'
export const APP_LICENSE_URL = 'https://github.com/tover0314-w/opentypeless/blob/main/LICENSE'

export const STT_PROVIDER_LABEL =
  'Doubao Streaming ASR 2.0 / FunASR Local / FunASR Offline / SenseVoice Local / Whisper Local / FireRedASR2S Local / FireRedASR2S Streaming'
export const LLM_PROVIDER_LABEL = 'Doubao Ark / Ollama Local'

export const STT_PROVIDERS = [
  { value: 'doubao', label: 'Doubao Cloud' },
  { value: 'funasr_local', label: 'FunASR Local' },
  { value: 'funasr_offline_timestamp', label: 'FunASR Offline + Timestamp' },
  { value: 'sensevoice_local_timestamp', label: 'SenseVoice Local + Timestamp' },
  { value: 'whisper_local', label: 'Whisper Local' },
  { value: 'fireredasr2s_local_timestamp', label: 'FireRedASR2S Local + Timestamp' },
  { value: 'fireredasr2s_streaming', label: 'FireRedASR2S Streaming' },
] as const

export const LLM_PROVIDERS = [
  { value: 'doubao_ark', label: 'Doubao Ark' },
  { value: 'ollama', label: 'Ollama Local' },
] as const

export const FUNASR_MODES = [
  { value: '2pass', label: '2pass' },
  { value: 'online', label: 'Online' },
  { value: 'offline', label: 'Offline' },
] as const

export const LANGUAGES = [
  { value: 'multi', label: 'Auto Detect' },
  { value: 'zh', label: '中文 (Chinese)' },
  { value: 'en', label: 'English' },
  { value: 'ja', label: '日本語 (Japanese)' },
  { value: 'ko', label: '한국어 (Korean)' },
  { value: 'fr', label: 'Français (French)' },
  { value: 'de', label: 'Deutsch (German)' },
  { value: 'es', label: 'Español (Spanish)' },
  { value: 'pt', label: 'Português (Portuguese)' },
  { value: 'ru', label: 'Русский (Russian)' },
  { value: 'ar', label: 'العربية (Arabic)' },
  { value: 'hi', label: 'हिन्दी (Hindi)' },
  { value: 'th', label: 'ไทย (Thai)' },
  { value: 'vi', label: 'Tiếng Việt (Vietnamese)' },
  { value: 'it', label: 'Italiano (Italian)' },
  { value: 'nl', label: 'Nederlands (Dutch)' },
  { value: 'tr', label: 'Türkçe (Turkish)' },
  { value: 'pl', label: 'Polski (Polish)' },
  { value: 'uk', label: 'Українська (Ukrainian)' },
  { value: 'id', label: 'Bahasa Indonesia' },
  { value: 'ms', label: 'Bahasa Melayu (Malay)' },
] as const

export const TARGET_LANGUAGES = [
  { value: 'en', label: 'English' },
  { value: 'zh', label: '中文 (Chinese)' },
  { value: 'ja', label: '日本語 (Japanese)' },
  { value: 'ko', label: '한국어 (Korean)' },
  { value: 'fr', label: 'Français (French)' },
  { value: 'de', label: 'Deutsch (German)' },
  { value: 'es', label: 'Español (Spanish)' },
  { value: 'pt', label: 'Português (Portuguese)' },
  { value: 'ru', label: 'Русский (Russian)' },
  { value: 'ar', label: 'العربية (Arabic)' },
  { value: 'hi', label: 'हिन्दी (Hindi)' },
  { value: 'th', label: 'ไทย (Thai)' },
  { value: 'vi', label: 'Tiếng Việt (Vietnamese)' },
  { value: 'it', label: 'Italiano (Italian)' },
  { value: 'nl', label: 'Nederlands (Dutch)' },
  { value: 'tr', label: 'Türkçe (Turkish)' },
  { value: 'pl', label: 'Polski (Polish)' },
  { value: 'uk', label: 'Українська (Ukrainian)' },
  { value: 'id', label: 'Bahasa Indonesia' },
  { value: 'ms', label: 'Bahasa Melayu (Malay)' },
] as const
