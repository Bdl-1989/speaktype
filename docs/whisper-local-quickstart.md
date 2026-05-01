# Whisper Local Windows Quickstart

This guide runs a local Whisper-compatible transcription service for
OpenTypeless `Whisper Local`.

The recommended model is `Systran/faster-whisper-large-v3-turbo`, because it is
usually stronger than SenseVoice for English and mixed Chinese/English
dictation.

## Prerequisites

- Docker Desktop for Windows
- Linux containers enabled in Docker Desktop
- NVIDIA Container Toolkit if you want GPU acceleration

## Pull The Image

Run from PowerShell:

```powershell
docker pull ghcr.io/speaches-ai/speaches:latest-cuda
```

## Start The Server

Run from PowerShell:

```powershell
docker run --name whisper-speaches `
  --gpus all `
  -p 8001:8000 `
  -v whisper-hf-cache:/home/ubuntu/.cache/huggingface/hub `
  ghcr.io/speaches-ai/speaches:latest-cuda
```

If GPU Docker is not available, use the CPU image if provided by your Speaches
version, or run the CUDA image without `--gpus all` only for a quick smoke test.
CPU large-v3-turbo can be slow.

## Test The API

List models:

```powershell
curl.exe http://127.0.0.1:8001/v1/models
```

Transcribe a WAV file:

```powershell
curl.exe http://127.0.0.1:8001/v1/audio/transcriptions `
  -F "file=@D:\test.wav" `
  -F "model=Systran/faster-whisper-large-v3-turbo" `
  -F "response_format=json"
```

For mixed Chinese/English, start with auto language detection by omitting
`language`. If you want to force English:

```powershell
curl.exe http://127.0.0.1:8001/v1/audio/transcriptions `
  -F "file=@D:\test.wav" `
  -F "model=Systran/faster-whisper-large-v3-turbo" `
  -F "language=en" `
  -F "response_format=json"
```

## OpenTypeless Settings

In Settings -> AI Polish:

- STT Provider: `Whisper Local`
- Whisper API URL: `http://127.0.0.1:8001/v1/audio/transcriptions`
- Whisper Model: `Systran/faster-whisper-large-v3-turbo`
- Speech Language: `Auto Detect` for mixed Chinese/English; `English` for pure English

Use `Test STT connection` before recording.

## Expected Runtime Behavior

OpenTypeless sends `multipart/form-data`:

- `file`: `opentypeless-session.wav`
- `model`: `Systran/faster-whisper-large-v3-turbo`
- `response_format`: `json`
- `language`: omitted when Speech Language is `Auto Detect`

The API should return:

```json
{
  "text": "hello world"
}
```

There are no streaming partials. Whisper Local uses the same buffered pipeline
as SenseVoice and FunASR offline.

## Troubleshooting

If OpenTypeless cannot connect:

- Confirm the container is running.
- Open `http://127.0.0.1:8001/v1/models`.
- Confirm OpenTypeless uses `http://127.0.0.1:8001/v1/audio/transcriptions`.

If the first request is slow:

- The server may be downloading `large-v3-turbo`.
- Keep the `whisper-hf-cache` volume so later starts reuse the model.

If English or mixed-language quality is poor:

- Use `Auto Detect` for mixed Chinese/English.
- Use `English` only for pure English.
- Compare against SenseVoice and FunASR with the same microphone input and VAD settings.
