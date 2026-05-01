import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest'
import { render, screen, fireEvent, cleanup } from '@testing-library/react'
import { LlmPane } from '../LlmPane'

// Mock i18n
vi.mock('react-i18next', () => ({
  useTranslation: () => ({
    t: (key: string, params?: any) => {
      const translations: Record<string, string> = {
        'settings.provider': 'Provider',
        'settings.apiKey': 'API Key',
        'settings.model': 'Model',
        'settings.baseUrl': 'Base URL',
        'settings.test': 'Test',
        'settings.enterApiKey': 'Enter API Key',
        'settings.connectionSuccess': 'Connection successful',
        'settings.connectionFailed': 'Connection failed',
        'settings.storedLocally': 'Stored locally',
        'settings.fetchModels': 'Fetch models',
        'settings.modelsAvailable': `${params?.count || 0} models available`,
        'settings.enableAiPolish': 'Enable AI Polish',
        'settings.translationMode': 'Translation Mode',
        'settings.selectedTextContext': 'Selected Text Context',
        'settings.selectedTextContextDesc': 'Include selected text as context',
        'settings.targetLanguage': 'Target Language',
        'settings.sttLanguage': 'Speech Language',
      }
      return translations[key] || key
    },
  }),
}))

vi.mock('../../../lib/tauri', () => ({
  testSttConnection: vi.fn().mockResolvedValue(true),
}))

const mockAppStore = {
  config: {
    stt_provider: 'doubao' as const,
    stt_app_id: '',
    stt_access_token: '',
    stt_language: 'multi',
    funasr_ws_url: 'ws://127.0.0.1:10096',
    funasr_mode: '2pass' as const,
    funasr_use_itn: true,
    funasr_chunk_size: [5, 10, 5] as [number, number, number],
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
    selected_text_enabled: false,
    target_lang: 'en',
    hotkey: 'Ctrl+/',
    hotkey_mode: 'hold' as const,
    theme: 'system' as const,
    auto_start: false,
    close_to_tray: true,
    start_minimized: false,
    max_recording_seconds: 30,
    ui_language: 'en',
    capsule_auto_hide: false,
  },
  updateConfig: vi.fn(),
}

vi.mock('../../../stores/appStore', () => ({
  useAppStore: (selector: any) => {
    if (typeof selector === 'function') {
      return selector(mockAppStore)
    }
    return mockAppStore
  },
}))

describe('LlmPane', () => {
  beforeEach(() => {
    mockAppStore.config = {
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
      selected_text_enabled: false,
      target_lang: 'en',
      hotkey: 'Ctrl+/',
      hotkey_mode: 'hold',
      theme: 'system',
      auto_start: false,
      close_to_tray: true,
      start_minimized: false,
      max_recording_seconds: 30,
      ui_language: 'en',
      capsule_auto_hide: false,
    }
  })

  afterEach(() => {
    cleanup()
    vi.clearAllMocks()
  })

  it('renders the simplified provider notice', () => {
    render(<LlmPane />)
    expect(screen.getByText('Stored locally')).toBeInTheDocument()
    expect(
      screen.getByText(
        'Doubao Streaming ASR 2.0 / FunASR Local / FunASR Offline / SenseVoice Local / Whisper Local / FireRedASR2S Local / FireRedASR2S Streaming + Doubao Ark / Ollama Local',
      ),
    ).toBeInTheDocument()
  })

  it('updates STT and Doubao LLM credentials', () => {
    render(<LlmPane />)

    fireEvent.change(screen.getByPlaceholderText('Enter Doubao App ID...'), {
      target: { value: 'app-123' },
    })
    fireEvent.change(screen.getByPlaceholderText('Enter Doubao Access Token...'), {
      target: { value: 'token-123' },
    })
    fireEvent.change(screen.getByPlaceholderText('Enter Ark API Key...'), {
      target: { value: 'ark-123' },
    })
    fireEvent.change(screen.getByPlaceholderText('Enter endpoint ID like ep-xxxx...'), {
      target: { value: 'ep-123' },
    })

    expect(mockAppStore.updateConfig).toHaveBeenCalledWith({ stt_app_id: 'app-123' })
    expect(mockAppStore.updateConfig).toHaveBeenCalledWith({ stt_access_token: 'token-123' })
    expect(mockAppStore.updateConfig).toHaveBeenCalledWith({ llm_api_key: 'ark-123' })
    expect(mockAppStore.updateConfig).toHaveBeenCalledWith({ llm_endpoint_id: 'ep-123' })
  })

  it('switches LLM provider', () => {
    render(<LlmPane />)

    fireEvent.change(screen.getAllByRole('combobox')[2], {
      target: { value: 'ollama' },
    })

    expect(mockAppStore.updateConfig).toHaveBeenCalledWith({ llm_provider: 'ollama' })
  })

  it('shows and updates Ollama fields when local provider is selected', () => {
    mockAppStore.config.llm_provider = 'ollama'
    render(<LlmPane />)

    fireEvent.change(screen.getByPlaceholderText('http://127.0.0.1:11434'), {
      target: { value: 'http://localhost:11434' },
    })
    fireEvent.change(screen.getByPlaceholderText('gemma4:e4b'), {
      target: { value: 'gemma4:26b' },
    })

    expect(screen.queryByPlaceholderText('Enter Ark API Key...')).not.toBeInTheDocument()
    expect(mockAppStore.updateConfig).toHaveBeenCalledWith({
      ollama_base_url: 'http://localhost:11434',
    })
    expect(mockAppStore.updateConfig).toHaveBeenCalledWith({ ollama_model: 'gemma4:26b' })
  })

  it('updates speech language', () => {
    render(<LlmPane />)
    fireEvent.change(screen.getAllByRole('combobox')[1], { target: { value: 'ja' } })
    expect(mockAppStore.updateConfig).toHaveBeenCalledWith({ stt_language: 'ja' })
  })

  it('shows FunASR fields when local provider is selected', () => {
    mockAppStore.config.stt_provider = 'funasr_local'
    render(<LlmPane />)
    expect(screen.getByPlaceholderText('ws://127.0.0.1:10096')).toBeInTheDocument()
    expect(screen.getByText('FunASR Mode')).toBeInTheDocument()
  })

  it('hides mode selector for offline timestamp provider', () => {
    mockAppStore.config.stt_provider = 'funasr_offline_timestamp'
    render(<LlmPane />)
    expect(screen.getByPlaceholderText('ws://127.0.0.1:10096')).toBeInTheDocument()
    expect(screen.queryByText('FunASR Mode')).not.toBeInTheDocument()
    expect(screen.getByText(/Offline timestamp mode buffers/)).toBeInTheDocument()
  })

  it('shows SenseVoice fields when timestamp provider is selected', () => {
    mockAppStore.config.stt_provider = 'sensevoice_local_timestamp'
    render(<LlmPane />)
    expect(screen.getByPlaceholderText('http://127.0.0.1:50000/api/v1/asr')).toBeInTheDocument()
    expect(screen.getByText('Speech Language')).toBeInTheDocument()
    expect(screen.queryByText('FunASR Mode')).not.toBeInTheDocument()
    expect(screen.getByText(/SenseVoice buffers VAD-filtered audio/)).toBeInTheDocument()
  })

  it('shows Whisper fields when local provider is selected', () => {
    mockAppStore.config.stt_provider = 'whisper_local'
    render(<LlmPane />)
    expect(
      screen.getByPlaceholderText('http://127.0.0.1:8001/v1/audio/transcriptions'),
    ).toBeInTheDocument()
    expect(screen.getByPlaceholderText('Systran/faster-whisper-large-v3-turbo')).toBeInTheDocument()
    expect(screen.getByText('Speech Language')).toBeInTheDocument()
    expect(screen.queryByText('FunASR Mode')).not.toBeInTheDocument()
    expect(screen.getByText(/Whisper buffers VAD-filtered audio/)).toBeInTheDocument()
  })

  it('shows FireRedASR2S fields when timestamp provider is selected', () => {
    mockAppStore.config.stt_provider = 'fireredasr2s_local_timestamp'
    render(<LlmPane />)
    expect(screen.getByPlaceholderText('http://127.0.0.1:50001/api/v1/asr')).toBeInTheDocument()
    expect(screen.getByText('FireRedASR2S Model')).toBeInTheDocument()
    expect(screen.getByText('Speech Language')).toBeInTheDocument()
    expect(screen.queryByText('FunASR Mode')).not.toBeInTheDocument()
    expect(screen.getByText(/FireRedASR2S buffers VAD-filtered audio/)).toBeInTheDocument()
  })

  it('shows FireRedASR2S streaming fields when streaming provider is selected', () => {
    mockAppStore.config.stt_provider = 'fireredasr2s_streaming'
    render(<LlmPane />)
    expect(screen.getByPlaceholderText('ws://127.0.0.1:50002/ws/asr')).toBeInTheDocument()
    expect(screen.getByText('FireRedASR2S Model')).toBeInTheDocument()
    expect(screen.queryByText('FunASR Mode')).not.toBeInTheDocument()
    expect(screen.getByText(/Stream VAD to split speech/)).toBeInTheDocument()
  })

  it('updates feature toggles', () => {
    render(<LlmPane />)
    const switches = screen.getAllByRole('switch')

    fireEvent.click(switches[0])
    fireEvent.click(switches[1])
    fireEvent.click(switches[2])

    expect(mockAppStore.updateConfig).toHaveBeenCalledWith({ polish_enabled: false })
    expect(mockAppStore.updateConfig).toHaveBeenCalledWith({ translate_enabled: true })
    expect(mockAppStore.updateConfig).toHaveBeenCalledWith({ selected_text_enabled: true })
  })

  it('shows target language selector when translation is enabled', () => {
    mockAppStore.config.translate_enabled = true
    render(<LlmPane />)
    expect(screen.getByText('Target Language')).toBeInTheDocument()
  })

  it('shows selected text hint when enabled', () => {
    mockAppStore.config.selected_text_enabled = true
    render(<LlmPane />)
    expect(screen.getByText('Include selected text as context')).toBeInTheDocument()
  })
})
