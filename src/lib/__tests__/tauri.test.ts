import { describe, it, expect, vi, beforeEach } from 'vitest'
import { testSttConnection } from '../tauri'
import type { AppConfig } from '../../stores/appStore'

const invokeMock = vi.hoisted(() => vi.fn())

vi.mock('@tauri-apps/api/core', () => ({
  invoke: invokeMock,
}))

const baseConfig: AppConfig = {
  stt_provider: 'fireredasr2s_local_timestamp',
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
  llm_api_key: '',
  llm_endpoint_id: '',
  polish_enabled: true,
  translate_enabled: false,
  target_lang: 'en',
  hotkey: 'Ctrl+/',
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

describe('tauri STT commands', () => {
  beforeEach(() => {
    invokeMock.mockReset()
    invokeMock.mockResolvedValue(true)
  })

  it('passes FireRedASR2S API URL to STT connection test', async () => {
    await testSttConnection(baseConfig)

    expect(invokeMock).toHaveBeenCalledWith(
      'test_stt_connection',
      expect.objectContaining({
        provider: 'fireredasr2s_local_timestamp',
        fireredasr2sApiUrl: 'http://127.0.0.1:50001/api/v1/asr',
      }),
    )
  })

  it('passes FireRedASR2S streaming WebSocket URL to STT connection test', async () => {
    await testSttConnection({
      ...baseConfig,
      stt_provider: 'fireredasr2s_streaming',
    })

    expect(invokeMock).toHaveBeenCalledWith(
      'test_stt_connection',
      expect.objectContaining({
        provider: 'fireredasr2s_streaming',
        fireredasr2sStreamingWsUrl: 'ws://127.0.0.1:50002/ws/asr',
      }),
    )
  })
})
