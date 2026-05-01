# SenseVoice Local Timestamp Windows Quickstart

This guide runs SenseVoice in a local Docker container for OpenTypeless
`SenseVoice Local + Timestamp`.

This provider is buffered: OpenTypeless records locally, applies VAD, sends one
WAV file after recording stops, then receives the final transcript and timestamp
fields.

## Prerequisites

- Docker Desktop for Windows
- Linux containers enabled in Docker Desktop
- Git

## Build The Container

Run from PowerShell:

```powershell
git clone https://github.com/FunAudioLLM/SenseVoice.git
cd SenseVoice

docker build -t sensevoice-opentypeless .
```

## Add The OpenTypeless API

The official SenseVoice API does not expose `output_timestamp` in the HTTP
request. Add a small patched API file in the cloned SenseVoice directory:

```python
# opentypeless_api.py
import os
import tempfile
from fastapi import FastAPI, File, Form, UploadFile
from funasr import AutoModel

app = FastAPI()

model_dir = os.environ.get("SENSEVOICE_MODEL", "iic/SenseVoiceSmall")
m = AutoModel(
    model=model_dir,
    trust_remote_code=True,
    device=os.environ.get("SENSEVOICE_DEVICE", "cuda:0"),
)



@app.get("/health")
async def health():
    return {"ok": True}


@app.post("/api/v1/asr")
async def asr(
    file: UploadFile = File(...),
    lang: str = Form("auto"),
    use_itn: bool = Form(True),
    output_timestamp: bool = Form(True),
):
    suffix = os.path.splitext(file.filename or "audio.wav")[1] or ".wav"
    with tempfile.NamedTemporaryFile(delete=False, suffix=suffix) as f:
        f.write(await file.read())
        audio_path = f.name

    try:
        result = m.generate(
            input=audio_path,
            cache={},
            language=lang,
            use_itn=use_itn,
            batch_size_s=60,
            output_timestamp=output_timestamp,
        )

        first = result[0] if result else {}
        return {
            "text": first.get("text", ""),
            "raw_text": first.get("raw_text", ""),
            "clean_text": first.get("clean_text", first.get("text", "")),
            "timestamp": first.get("timestamp"),
        }
    finally:
        try:
            os.remove(audio_path)
        except OSError:
            pass
```

Do not set `merge_vad=True` when `output_timestamp=True`. In current FunASR /
SenseVoice builds, VAD merge can treat timestamp strings as timestamp arrays and
raise:

```text
TypeError: can only concatenate str (not "int") to str
```

## Start The Server

Run from PowerShell in the SenseVoice directory:

```powershell
docker run --name sensevoice-local `
  -p 50000:50000 `
  -v "${PWD}\opentypeless_api.py:/app/opentypeless_api.py" `
  -e SENSEVOICE_DEVICE=cpu `
  -it sensevoice-opentypeless `
  uvicorn opentypeless_api:app --host 0.0.0.0 --port 50000
```

For GPU, change `SENSEVOICE_DEVICE` to `cuda:0` and run Docker with the NVIDIA
runtime configured for your machine.

## OpenTypeless Settings

In Settings -> AI Polish:

- STT Provider: `SenseVoice Local + Timestamp`
- SenseVoice API URL: `http://127.0.0.1:50000/api/v1/asr`
- Speech Language: `Auto Detect`, `zh`, `en`, `ja`, or `ko`
- Enable inverse text normalization: on

Use `Test STT connection` before recording.

## Expected Runtime Behavior

OpenTypeless sends `multipart/form-data`:

- `file`: `opentypeless-session.wav`
- `lang`: `auto`, `zh`, `en`, `ja`, or `ko`
- `use_itn`: `true` / `false`
- `output_timestamp`: `true`

The API should return:

```json
{
  "text": "你好",
  "raw_text": "",
  "clean_text": "你好",
  "timestamp": [[0, 200]]
}
```

Timestamp fields are printed in Rust/Tauri logs only. Look for:

```text
SenseVoice timestamp fields
```

## Troubleshooting

If OpenTypeless cannot connect:

- Confirm the container is running.
- Open `http://127.0.0.1:50000/health` in a browser.
- Confirm OpenTypeless uses `http://127.0.0.1:50000/api/v1/asr`.
- `GET /api/v1/asr` returning `405 Method Not Allowed` is acceptable; the real
  ASR endpoint is POST-only.

If timestamp is missing:

- Confirm you are running `opentypeless_api.py`, not the stock `api.py`.
- Confirm `output_timestamp` is passed to `m.generate`.
- Confirm `merge_vad=False` when `output_timestamp=True`.
- Check the container logs for SenseVoice model warnings.
