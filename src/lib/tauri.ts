import { invoke } from '@tauri-apps/api/core'
import type { AppConfig, HistoryEntry, DictionaryEntry } from '../stores/appStore'

// Pipeline commands
export async function startRecording(): Promise<void> {
  return invoke('start_recording')
}

export async function stopRecording(): Promise<void> {
  return invoke('stop_recording')
}

export async function abortRecording(): Promise<void> {
  return invoke('abort_recording')
}

// Config commands
export async function getConfig(): Promise<AppConfig> {
  return invoke('get_config')
}

export async function updateConfig(config: AppConfig): Promise<void> {
  return invoke('update_config', { config })
}

export async function testSttConnection(config: AppConfig): Promise<boolean> {
  return invoke('test_stt_connection', {
    appId: config.stt_app_id,
    accessToken: config.stt_access_token,
    provider: config.stt_provider,
    funasrWsUrl: config.funasr_ws_url,
    funasrMode: config.funasr_mode,
    funasrUseItn: config.funasr_use_itn,
    funasrChunkSize: config.funasr_chunk_size,
    sensevoiceApiUrl: config.sensevoice_api_url,
    whisperApiUrl: config.whisper_api_url,
    fireredasr2sApiUrl: config.fireredasr2s_api_url,
    fireredasr2sStreamingWsUrl: config.fireredasr2s_streaming_ws_url,
  })
}

export async function benchSttConnection(config: AppConfig): Promise<number> {
  return invoke('bench_stt_connection', {
    appId: config.stt_app_id,
    accessToken: config.stt_access_token,
    provider: config.stt_provider,
    funasrWsUrl: config.funasr_ws_url,
    funasrMode: config.funasr_mode,
    funasrUseItn: config.funasr_use_itn,
    funasrChunkSize: config.funasr_chunk_size,
    sensevoiceApiUrl: config.sensevoice_api_url,
    whisperApiUrl: config.whisper_api_url,
    fireredasr2sApiUrl: config.fireredasr2s_api_url,
    fireredasr2sStreamingWsUrl: config.fireredasr2s_streaming_ws_url,
  })
}

// Hotkey
export async function updateHotkey(hotkey: string): Promise<void> {
  return invoke('update_hotkey', { hotkey })
}

export async function pauseHotkey(): Promise<void> {
  return invoke('pause_hotkey')
}

export async function resumeHotkey(): Promise<void> {
  return invoke('resume_hotkey')
}

// History
export async function getHistory(limit: number, offset: number): Promise<HistoryEntry[]> {
  return invoke('get_history', { limit, offset })
}

export async function clearHistory(): Promise<void> {
  return invoke('clear_history')
}

// Dictionary
export async function getDictionary(): Promise<DictionaryEntry[]> {
  return invoke('get_dictionary')
}

export async function addDictionaryEntry(
  word: string,
): Promise<void> {
  return invoke('add_dictionary_entry', { word })
}

export async function removeDictionaryEntry(id: number): Promise<void> {
  return invoke('remove_dictionary_entry', { id })
}

// Auto-start
export async function setAutoStart(enabled: boolean): Promise<void> {
  return invoke('set_auto_start', { enabled })
}

// Onboarding persistence via tauri-plugin-store
export async function loadOnboardingCompleted(): Promise<boolean> {
  try {
    const { load } = await import('@tauri-apps/plugin-store')
    const store = await load('settings.json')
    const val = await store.get<boolean>('onboarding_completed')
    return val === true
  } catch {
    return false
  }
}

export async function saveOnboardingCompleted(): Promise<void> {
  try {
    const { load } = await import('@tauri-apps/plugin-store')
    const store = await load('settings.json')
    await store.set('onboarding_completed', true)
  } catch (e) {
    console.error('Failed to persist onboarding state:', e)
  }
}
