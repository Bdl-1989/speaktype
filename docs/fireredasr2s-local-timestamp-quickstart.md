# FireRedASR2S Local Timestamp Windows Quickstart

This guide runs FireRedASR2S behind a small local HTTP wrapper for OpenTypeless
`FireRedASR2S Local + Timestamp`.

This provider is buffered: OpenTypeless records locally, applies VAD, sends one
WAV file after recording stops, then receives the final transcript and timestamp
fields.

## Prerequisites

- Windows 10/11
- Git
- Python 3.11
- PyTorch installed for your CPU/GPU environment
- FireRedASR2S model dependencies installed from the upstream repository

Do not use Python 3.13 for the current upstream requirements. Some FireRedASR2S
dependency sets pin older PyTorch builds such as `torch==2.1.0+cu118`, which do
not provide Python 3.13 wheels.

## Install FireRedASR2S

Run from a fresh PowerShell window. Avoid keeping Conda `base` active while
creating the venv, because it can make Python and package paths harder to
reason about.

```powershell
git clone https://github.com/FireRedTeam/FireRedASR2S.git
cd FireRedASR2S

py -3.11 -m venv .venv311
.\.venv311\Scripts\Activate.ps1
python -V
python -m pip install -U pip
python -m pip install -r requirements.txt
```

If `py -3.11` is not available, install Python 3.11 first:

```powershell
winget install Python.Python.3.11
```

If `requirements.txt` pins `kaldi_native_fbank==1.15` and pip cannot find it,
create a local requirements file with a currently published version:

```powershell
(Get-Content requirements.txt) -replace 'kaldi_native_fbank==1.15', 'kaldi_native_fbank==1.22.3' | Set-Content requirements.local.txt
python -m pip install -r requirements.local.txt
```

## Download Models

Recommended model path for OpenTypeless:

- `FireRedASR2-AED`, if you only need final transcription plus word/character timestamps
- ASR System, if you want sentence and word timestamp fields from the full pipeline

Start with AED first. It has the fewest dependencies:

```powershell
python -m pip install -U modelscope
modelscope download --model xukaituo/FireRedASR2-AED --local_dir .\pretrained_models\FireRedASR2-AED
```

Verify the AED model directory:

```powershell
Get-ChildItem .\pretrained_models\FireRedASR2-AED
```

It must contain at least:

```text
cmvn.ark
model.pth.tar
dict.txt
train_bpe1000.model
```

Only download the full ASR System dependencies if you select `ASR System` in
OpenTypeless:

```powershell
modelscope download --model xukaituo/FireRedVAD --local_dir .\pretrained_models\FireRedVAD
modelscope download --model xukaituo/FireRedLID --local_dir .\pretrained_models\FireRedLID
modelscope download --model xukaituo/FireRedPunc --local_dir .\pretrained_models\FireRedPunc
```

If you want to use `FireRedASR2S Streaming`, also download Stream VAD:

```powershell
modelscope download --model xukaituo/FireRedVAD --local_dir .\pretrained_models\FireRedVAD
```

The streaming wrapper expects:

```text
pretrained_models\FireRedVAD\Stream-VAD
pretrained_models\FireRedASR2-AED
```

## Add The OpenTypeless API

Create `opentypeless_api.py` in the cloned `FireRedASR2S` directory.

The import and inference calls below are intentionally isolated in
`load_model()` and `transcribe()`, because FireRedASR2S upstream code may change
its Python entrypoints. Keep the HTTP contract stable even if you adjust the
model-loading code.

```python
# opentypeless_api.py
import os
import tempfile
from fastapi import FastAPI, File, Form, UploadFile

app = FastAPI()
_models = {}


def load_model(model_name: str):
    # TODO: Replace this with the model-loading code from the FireRedASR2S README.
    # Cache by model_name so repeated dictations do not reload weights.
    if model_name not in _models:
        raise RuntimeError(
            "Wire FireRedASR2S model loading here. Expected model_name: "
            f"{model_name!r}"
        )
    return _models[model_name]


def transcribe(audio_path: str, language: str, model_name: str, return_timestamp: bool):
    model = load_model(model_name)

    # TODO: Replace this with FireRedASR2S inference.
    # Return one of these shapes:
    # {"text": "...", "sentences": [...], "words": [...]}
    # {"result": {"text": "...", "sentences": [...], "words": [...]}}
    return model.transcribe(
        audio_path,
        language=language,
        return_timestamp=return_timestamp,
    )


@app.get("/health")
async def health():
    return {"ok": True}


@app.post("/api/v1/asr")
async def asr(
    file: UploadFile = File(...),
    language: str = Form("auto"),
    model: str = Form("aed"),
    return_timestamp: bool = Form(True),
):
    suffix = os.path.splitext(file.filename or "audio.wav")[1] or ".wav"
    with tempfile.NamedTemporaryFile(delete=False, suffix=suffix) as f:
        f.write(await file.read())
        audio_path = f.name

    try:
        result = transcribe(
            audio_path=audio_path,
            language=language,
            model_name=model,
            return_timestamp=return_timestamp,
        )

        if isinstance(result, str):
            return {"text": result}
        return result
    finally:
        try:
            os.remove(audio_path)
        except OSError:
            pass
```

Install the HTTP wrapper dependencies:

```powershell
python -m pip install fastapi "uvicorn[standard]" python-multipart
```

## Start The Server

Run from PowerShell in the `FireRedASR2S` directory:

```powershell
.\.venv311\Scripts\Activate.ps1
uvicorn opentypeless_api:app --host 0.0.0.0 --port 50001
```

The wrapper defaults to CPU. If CUDA is available, enable GPU before starting
uvicorn:

```powershell
python -c "import torch; print(torch.__version__); print(torch.cuda.is_available()); print(torch.cuda.get_device_name(0) if torch.cuda.is_available() else 'no cuda')"

$env:FIREREDASR2S_USE_GPU = "true"
uvicorn opentypeless_api:app --host 0.0.0.0 --port 50001
```

Restart uvicorn after changing `FIREREDASR2S_USE_GPU`. A model that has already
been loaded in the server process will not move between CPU and GPU
automatically.

Smoke test:

```powershell
curl.exe http://127.0.0.1:50001/health
```

Transcribe a WAV file:

```powershell
curl.exe http://127.0.0.1:50001/api/v1/asr `
  -F "file=@D:\test.wav" `
  -F "language=auto" `
  -F "model=aed" `
  -F "return_timestamp=true"
```

## OpenTypeless Settings

In Settings -> AI Polish:

- STT Provider: `FireRedASR2S Local + Timestamp`
- FireRedASR2S API URL: `http://127.0.0.1:50001/api/v1/asr`
- FireRedASR2S Model: `AED` or `ASR System`
- Speech Language: `Auto Detect` for mixed Chinese/English, or force a language

Use `Test STT connection` before recording.

## Streaming Provider

`FireRedASR2S Streaming` is not true token-by-token ASR streaming. FireRedASR2-AED
still transcribes complete segments. The streaming provider uses FireRedStreamVAD
to split live PCM into speech segments, runs AED when each segment ends, then
returns a final transcript for that segment.

Use the streaming provider when you care about stop latency. The wrapper should
not wait for `{ "type": "end" }` before running ASR on the whole recording. It
should run Stream VAD on incoming PCM chunks and return one `final` event each
time VAD detects a speech end. When recording stops, it only flushes the last
unfinished segment.

The WebSocket wrapper contract is:

- Path: `ws://127.0.0.1:50002/ws/asr`
- First client message is JSON:

```json
{
  "sample_rate": 16000,
  "model": "aed",
  "return_timestamp": true
}
```

- Subsequent client messages are binary 16kHz 16-bit mono PCM chunks.
- Client ends the stream with:

```json
{ "type": "end" }
```

The wrapper should return events:

```json
{ "type": "speech_start" }
```

```json
{
  "type": "final",
  "text": "你好",
  "words": [{ "text": "你", "start_ms": 0, "end_ms": 300 }]
}
```

```json
{ "type": "error", "message": "..." }
```

In OpenTypeless settings:

- STT Provider: `FireRedASR2S Streaming`
- FireRedASR2S WebSocket URL: `ws://127.0.0.1:50002/ws/asr`
- FireRedASR2S Model: `AED`

Keep using `$env:FIREREDASR2S_USE_GPU = "true"` before starting the wrapper if
CUDA is available.

Start the streaming wrapper on port `50002`:

```powershell
.\.venv310\Scripts\Activate.ps1
$env:FIREREDASR2S_USE_GPU = "true"
uvicorn opentypeless_api:app --host 0.0.0.0 --port 50002
```

Optional latency/quality knobs:

```powershell
# Fastest default. Increase to 3 only if accuracy is not acceptable.
$env:FIREREDASR2S_BEAM_SIZE = "1"

# Optional. Try only after GPU mode is stable; disable if you see CUDA/NaN errors.
$env:FIREREDASR2S_USE_HALF = "true"

# Defaults to 200ms silence before a segment is flushed.
$env:FIREREDASR2S_VAD_MIN_SILENCE_FRAME = "20"

# Override model paths if you do not start uvicorn from the repo root.
$env:FIREREDASR2S_AED_MODEL_DIR = "D:\Projects\ARCHIVE\FireRedASR2S\pretrained_models\FireRedASR2-AED"
$env:FIREREDASR2S_STREAM_VAD_MODEL_DIR = "D:\Projects\ARCHIVE\FireRedASR2S\pretrained_models\FireRedVAD\Stream-VAD"
```

Expected streaming logs look like this:

```text
[OpenTypeless] streaming vad speech_end frame=...
[OpenTypeless] streaming segment idx=1, reason=vad_speech_end, samples=..., vad_ms=..., asr_ms=..., segment_ms=..., total_ms=..., device=gpu, beam_size=1, use_half=False
```

If you only see one `streaming segment` log after stopping recording, the VAD did
not cut the audio during recording. Check that `pretrained_models\FireRedVAD\Stream-VAD`
exists and that the wrapper file contains the `/ws/asr` implementation using
`FireRedStreamVad.detect_chunk()`.

If uvicorn logs this:

```text
WebSocket /ws/asr" 403
connection rejected (403 Forbidden)
```

the server is running, but the FastAPI app did not accept the WebSocket route.
Usually this means `opentypeless_api.py` only has `POST /api/v1/asr` and is
missing:

```python
@app.websocket("/ws/asr")
async def ws_asr(websocket: WebSocket):
    await websocket.accept()
```

A buffered `/ws/asr` endpoint that only runs AED after `{ "type": "end" }` proves
the WebSocket contract, but it is not the optimized streaming path. For lower
stop latency, use the segmented Stream VAD implementation described above.

## Expected Runtime Behavior

OpenTypeless sends `multipart/form-data`:

- `file`: `opentypeless-session.wav`
- `language`: `auto`, `zh`, `en`, etc.
- `model`: `aed` or `asr_system`
- `return_timestamp`: `true`

The API should return:

```json
{
  "text": "你好",
  "sentences": [{ "text": "你好", "start_ms": 0, "end_ms": 800 }],
  "words": [{ "text": "你", "start_ms": 0, "end_ms": 300 }]
}
```

This shape is also accepted:

```json
{
  "result": {
    "text": "你好",
    "sentences": [{ "text": "你好", "start_ms": 0, "end_ms": 800 }],
    "words": [{ "text": "你", "start_ms": 0, "end_ms": 300 }]
  }
}
```

If `text` is missing, OpenTypeless joins `sentences[].text`.

Timestamp fields are printed in Rust/Tauri logs only. Look for:

```text
FireRedASR2S timestamp fields
```

## Troubleshooting

If OpenTypeless cannot connect:

- Confirm the server is running.
- Open `http://127.0.0.1:50001/health` in a browser.
- Confirm OpenTypeless uses `http://127.0.0.1:50001/api/v1/asr`.
- `GET /api/v1/asr` returning `405 Method Not Allowed` is acceptable; the real
  ASR endpoint is POST-only.

If transcription fails:

- Confirm the wrapper can transcribe `D:\test.wav` with `curl.exe`.
- Confirm `load_model()` and `transcribe()` use the current FireRedASR2S README
  entrypoints.
- Keep model weights cached in memory; reloading the model per request will make
  dictation feel very slow.

If short utterances take several seconds:

- Confirm the server was started with `$env:FIREREDASR2S_USE_GPU = "true"` when
  CUDA is available.
- Confirm `torch.cuda.is_available()` prints `True`.
- Ignore the first request when measuring latency; it may include model loading
  and CUDA warmup.
- Use `AED` first. `ASR System` also runs VAD/LID/Punc modules and can be slower.

If the server logs show `AssertionError` while loading `cmvn.ark`:

- Confirm `.\pretrained_models\FireRedASR2-AED\cmvn.ark` exists.
- Confirm the server was started from the `FireRedASR2S` repository root.
- If your model is stored elsewhere, set `FIREREDASR2S_AED_MODEL_DIR` before
  starting uvicorn.

```powershell
$env:FIREREDASR2S_AED_MODEL_DIR = "D:\path\to\FireRedASR2-AED"
uvicorn opentypeless_api:app --host 0.0.0.0 --port 50001
```

If `pip install -r requirements.txt` cannot find `torch==...+cu118`:

- Check `python -V`. If it is Python 3.13, recreate the venv with Python 3.11.
- Start from a fresh PowerShell window so Conda `base` is not also active.
- Re-run `py -3.11 -m venv .venv311`, then install requirements inside that venv.

If timestamp is missing:

- Confirm `return_timestamp=true` reaches the FireRedASR2S inference call.
- Prefer `FireRedASR2-AED` or ASR System paths that expose timestamp output.
- Check the wrapper logs for raw FireRedASR2S response fields.
