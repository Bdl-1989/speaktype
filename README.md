# SpeakType

SpeakType is a lightweight desktop voice input app built with `Tauri`, `Rust`, `React`, and `TypeScript`.

This simplified build focuses on one job:

`record → transcribe → rewrite → type`

It is now a **BYOK** app:

- Speech recognition uses `Doubao Streaming ASR 2.0`
- Text rewrite uses `Doubao Ark`
- You provide your own `Doubao App ID`, `Doubao Access Token`, and `Gemini` key
- No account, no subscription, no cloud proxy, no scene packs

## What It Does

- Global hotkey voice input
- Floating capsule UI
- AI cleanup and rewrite
- Optional translation mode
- Selected-text rewrite mode
- Custom dictionary
- Local history
- Works in any desktop app via keyboard output

## Tech Stack

- Frontend: `React` + `TypeScript` + `Zustand`
- Desktop shell: `Tauri v2`
- Backend: `Rust`
- Audio capture: Rust audio pipeline
- STT: `Doubao Streaming ASR 2.0`
- LLM rewrite: `Doubao Ark` via OpenAI-compatible API
- Storage: `tauri-plugin-store` + `SQLite`

## Getting Started

### Prerequisites

- `Node.js` 20+
- `Rust` stable
- Tauri prerequisites for your platform

### Install

```bash
npm install
```

### Run in development

```bash
npm run tauri dev
```

### Build

```bash
npm run tauri build
```

## Setup

### Recommended local deployment

If you want a local speech-to-text setup first, start with FireRedASR2S:

- [FireRedASR2S Local + Timestamp Quickstart](docs/fireredasr2s-local-timestamp-quickstart.md)

Other local quickstarts:

- [SenseVoice Local + Timestamp Quickstart](docs/sensevoice-local-timestamp-quickstart.md)
- [Whisper Local Quickstart](docs/whisper-local-quickstart.md)
- [FunASR Offline + Timestamp Quickstart](docs/funasr-offline-timestamp-quickstart.md)
- [FunASR Windows Quickstart](docs/funasr-windows-quickstart.md)

For the full integration overview, see:

- [Model Integration Guides](docs/model-integration-guides.md)

On first launch, the app asks for:

- `Doubao App ID` for speech recognition
- `Doubao Access Token` for speech recognition
- `Ark API Key` for text rewrite
- `Doubao Endpoint ID` for text rewrite

After that, the main settings are:

- Hotkey
- Speech language
- Rewrite on/off
- Translation target language
- Selected-text mode
- Dictionary terms

## How It Works

1. Press or hold the hotkey
2. Speak naturally
3. Audio is streamed to `Doubao Streaming ASR 2.0`
4. Text is cleaned up by `Doubao Ark`
5. The result is typed into the active app
6. A local history entry is saved

## Project Structure

```text
src/              React frontend
src-tauri/src/    Rust backend
```

Key backend modules:

- `src-tauri/src/pipeline.rs`
- `src-tauri/src/stt/`
- `src-tauri/src/llm/`
- `src-tauri/src/storage/mod.rs`

## Notes

- SpeakType is designed for local-first voice input workflows
- API keys and provider settings are stored locally on your device
- Keyboard output is optimized for use in any desktop app

## License

MIT
