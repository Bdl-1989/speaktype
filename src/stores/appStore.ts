import { create } from 'zustand'

export type PipelineState = 'idle' | 'recording' | 'transcribing' | 'polishing' | 'outputting'

export type HotkeyMode = 'hold' | 'toggle'
export type Theme = 'light' | 'dark' | 'system'
export type LlmProvider = 'doubao_ark' | 'ollama'
export type SttProvider =
  | 'doubao'
  | 'funasr_local'
  | 'funasr_offline_timestamp'
  | 'sensevoice_local_timestamp'
  | 'whisper_local'
  | 'fireredasr2s_local_timestamp'
  | 'fireredasr2s_streaming'
export type FunasrMode = 'online' | 'offline' | '2pass'

export interface HistoryEntry {
  id: number
  created_at: string
  app_name: string
  app_type: string
  raw_text: string
  polished_text: string
  language: string | null
  duration_ms: number | null
}

export interface DictionaryEntry {
  id: number
  word: string
}

export interface AppConfig {
  stt_provider: SttProvider
  stt_app_id: string
  stt_access_token: string
  stt_language: string
  funasr_ws_url: string
  funasr_mode: FunasrMode
  funasr_use_itn: boolean
  funasr_chunk_size: [number, number, number]
  sensevoice_api_url: string
  sensevoice_use_itn: boolean
  sensevoice_output_timestamp: boolean
  whisper_api_url: string
  whisper_model: string
  fireredasr2s_api_url: string
  fireredasr2s_model: string
  fireredasr2s_return_timestamp: boolean
  fireredasr2s_streaming_ws_url: string
  fireredasr2s_streaming_model: string
  llm_provider: LlmProvider
  llm_api_key: string
  llm_endpoint_id: string
  ollama_base_url: string
  ollama_model: string
  polish_enabled: boolean
  translate_enabled: boolean
  target_lang: string
  hotkey: string
  hotkey_mode: HotkeyMode
  selected_text_enabled: boolean
  theme: Theme
  auto_start: boolean
  close_to_tray: boolean
  start_minimized: boolean
  max_recording_seconds: number
  ui_language: string
  capsule_auto_hide: boolean
}

interface AppState {
  // Pipeline
  pipelineState: PipelineState
  setPipelineState: (state: PipelineState) => void

  // Recording
  audioVolume: number
  setAudioVolume: (v: number) => void
  partialTranscript: string
  setPartialTranscript: (t: string) => void
  finalTranscript: string
  setFinalTranscript: (t: string) => void
  polishedText: string
  setPolishedText: (t: string) => void
  appendPolishedChunk: (chunk: string) => void
  recordingDuration: number
  setRecordingDuration: (d: number) => void
  targetApp: string
  setTargetApp: (app: string) => void

  // Config
  config: AppConfig
  setConfig: (config: AppConfig) => void
  updateConfig: (partial: Partial<AppConfig>) => void

  // History
  history: HistoryEntry[]
  setHistory: (h: HistoryEntry[]) => void

  // Dictionary
  dictionary: DictionaryEntry[]
  setDictionary: (d: DictionaryEntry[]) => void

  // Onboarding
  onboardingCompleted: boolean
  setOnboardingCompleted: (done: boolean) => void
  onboardingStep: number
  setOnboardingStep: (step: number) => void

  // Capsule
  capsuleExpanded: boolean
  setCapsuleExpanded: (expanded: boolean) => void

  // Pipeline error
  pipelineError: string | null
  setPipelineError: (error: string | null) => void

  // Context menu
  contextMenuOpen: boolean
  setContextMenuOpen: (open: boolean) => void
  contextMenuReady: boolean
  setContextMenuReady: (ready: boolean) => void

  // Reset recording state
  resetRecording: () => void

  // Config snapshot for dirty detection
  savedConfig: AppConfig | null
  setSavedConfig: (config: AppConfig) => void
  resetConfig: () => void
}

const isMac =
  typeof navigator !== 'undefined' && navigator.platform.toUpperCase().indexOf('MAC') >= 0

const defaultConfig: AppConfig = {
  stt_provider: 'doubao',
  stt_app_id: '',
  stt_access_token: '',
  stt_language: 'multi',
  funasr_ws_url: 'ws://127.0.0.1:10096',
  funasr_mode: '2pass',
  funasr_use_itn: true,
  funasr_chunk_size: [5, 10, 5],
  sensevoice_api_url: 'http://127.0.0.1:50000/api/v1/asr',
  sensevoice_use_itn: true,
  sensevoice_output_timestamp: true,
  whisper_api_url: 'http://127.0.0.1:8001/v1/audio/transcriptions',
  whisper_model: 'Systran/faster-whisper-large-v3-turbo',
  fireredasr2s_api_url: 'http://127.0.0.1:50001/api/v1/asr',
  fireredasr2s_model: 'aed',
  fireredasr2s_return_timestamp: true,
  fireredasr2s_streaming_ws_url: 'ws://127.0.0.1:50002/ws/asr',
  fireredasr2s_streaming_model: 'aed',
  llm_provider: 'doubao_ark',
  llm_api_key: '',
  llm_endpoint_id: '',
  ollama_base_url: 'http://127.0.0.1:11434',
  ollama_model: 'gemma4:e4b',
  polish_enabled: true,
  translate_enabled: false,
  target_lang: 'en',
  hotkey: isMac ? 'Alt+/' : 'Ctrl+/',
  hotkey_mode: 'hold',
  selected_text_enabled: false,
  theme: 'system',
  auto_start: false,
  close_to_tray: true,
  start_minimized: false,
  max_recording_seconds: 30,
  ui_language: 'en',
  capsule_auto_hide: false,
}

export const useAppStore = create<AppState>((set) => ({
  pipelineState: 'idle',
  setPipelineState: (pipelineState) => set({ pipelineState }),

  audioVolume: 0,
  setAudioVolume: (audioVolume) => set({ audioVolume }),
  partialTranscript: '',
  setPartialTranscript: (partialTranscript) => set({ partialTranscript }),
  finalTranscript: '',
  setFinalTranscript: (finalTranscript) => set({ finalTranscript }),
  polishedText: '',
  setPolishedText: (polishedText) => set({ polishedText }),
  appendPolishedChunk: (chunk) => set((s) => ({ polishedText: s.polishedText + chunk })),
  recordingDuration: 0,
  setRecordingDuration: (recordingDuration) => set({ recordingDuration }),
  targetApp: '',
  setTargetApp: (targetApp) => set({ targetApp }),

  config: defaultConfig,
  setConfig: (config) => set({ config }),
  updateConfig: (partial) => set((s) => ({ config: { ...s.config, ...partial } })),

  history: [],
  setHistory: (history) => set({ history }),

  dictionary: [],
  setDictionary: (dictionary) => set({ dictionary }),

  onboardingCompleted: false,
  setOnboardingCompleted: (onboardingCompleted) => set({ onboardingCompleted }),
  onboardingStep: 0,
  setOnboardingStep: (onboardingStep) => set({ onboardingStep }),

  capsuleExpanded: false,
  setCapsuleExpanded: (capsuleExpanded) => set({ capsuleExpanded }),

  pipelineError: null,
  setPipelineError: (pipelineError) => set({ pipelineError }),

  contextMenuOpen: false,
  setContextMenuOpen: (contextMenuOpen) => set({ contextMenuOpen }),
  contextMenuReady: false,
  setContextMenuReady: (contextMenuReady) => set({ contextMenuReady }),

  resetRecording: () =>
    set({
      audioVolume: 0,
      partialTranscript: '',
      finalTranscript: '',
      polishedText: '',
      recordingDuration: 0,
    }),

  savedConfig: null,
  setSavedConfig: (savedConfig) => set({ savedConfig }),
  resetConfig: () => set((s) => (s.savedConfig ? { config: { ...s.savedConfig } } : {})),
}))
