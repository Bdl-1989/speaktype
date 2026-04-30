# FunASR Offline Timestamp Windows Quickstart

This guide runs the FunASR runtime in Docker Desktop on Windows for OpenTypeless
`FunASR Offline + Timestamp` provider.

Use this provider when you want timestamp fields from FunASR and can accept that
STT only returns after recording stops. It does not provide streaming partial
transcripts.

## Prerequisites

- Docker Desktop for Windows
- Linux containers enabled in Docker Desktop
- CPU runtime first; GPU deployment can be added later

## Start The Container

Run from PowerShell:

```powershell
docker pull registry.cn-hangzhou.aliyuncs.com/funasr_repo/funasr:funasr-runtime-sdk-online-cpu-0.1.13

$models = "$PWD\funasr-runtime-resources\models"
New-Item -ItemType Directory -Force $models | Out-Null

docker run --name funasr-offline `
  -p 10096:10095 `
  --privileged=true `
  -v "${models}:/workspace/models" `
  -it registry.cn-hangzhou.aliyuncs.com/funasr_repo/funasr:funasr-runtime-sdk-online-cpu-0.1.13
```

If another FunASR container already uses host port `10096`, either stop it:

```powershell
docker stop funasr-2pass
docker rm funasr-2pass
```

Or use a different host port:

```powershell
docker run --name funasr-offline `
  -p 10097:10095 `
  --privileged=true `
  -v "${models}:/workspace/models" `
  -it registry.cn-hangzhou.aliyuncs.com/funasr_repo/funasr:funasr-runtime-sdk-online-cpu-0.1.13
```

Then set OpenTypeless URL to `ws://127.0.0.1:10097`.

## Start The Offline Timestamp Server

Inside the container, run bash commands:

```bash
cd /workspace/FunASR/runtime

nohup bash run_server.sh \
  --download-model-dir /workspace/models \
  --vad-dir damo/speech_fsmn_vad_zh-cn-16k-common-onnx \
  --model-dir damo/speech_paraformer-large-vad-punc_asr_nat-zh-cn-16k-common-vocab8404-onnx \
  --punc-dir damo/punc_ct-transformer_cn-en-common-vocab471067-large-onnx \
  --lm-dir damo/speech_ngram_lm_zh-cn-ai-wesp-fst \
  --itn-dir thuduj12/fst_itn_zh \
  --certfile 0 \
  > log.txt 2>&1 &
```

Important:

- Use `run_server.sh` for offline mode.
- Do not use `run_server_2pass.sh` for this timestamp provider.
- Use `--certfile 0`, so the endpoint is `ws://`, not `wss://`.
- The timestamp-capable model is `speech_paraformer-large-vad-punc...`.

Check logs:

```bash
tail -f log.txt
```

The server is ready when logs show it is listening on container port `10095`.

## OpenTypeless Settings

In Settings -> AI Polish:

- STT Provider: `FunASR Offline + Timestamp`
- FunASR WebSocket URL: `ws://127.0.0.1:10096`
- Enable inverse text normalization: on

If you mapped host port `10097`, use:

```text
ws://127.0.0.1:10097
```

Use `Test STT connection` before recording.

## Expected Runtime Behavior

OpenTypeless sends this init message:

```json
{
  "mode": "offline",
  "wav_name": "opentypeless-session",
  "is_speaking": true,
  "wav_format": "pcm",
  "audio_fs": 16000,
  "itn": true
}
```

After recording stops, OpenTypeless sends the buffered 16 kHz mono PCM audio,
then sends:

```json
{
  "is_speaking": false
}
```

There should be no `stt:partial` events. The final transcript arrives after the
offline server finishes processing.

Timestamp fields are only printed in Rust/Tauri logs for now. Look for:

```text
FunASR timestamp fields
```

The provider currently recognizes these timestamp field names:

- `timestamp`
- `timestamps`
- `time_stamp`
- `time_stamps`
- `stamp_sents`
- `stamp_words`
- `sentence_info`

## Troubleshooting

If OpenTypeless cannot connect:

- Confirm the container log says the server is listening on `10095`.
- Confirm Docker maps host `10096` to container `10095`.
- Confirm OpenTypeless uses `ws://127.0.0.1:10096`.
- Confirm you started the server with `--certfile 0`.

If you do not see timestamp logs:

- Confirm you are using `FunASR Offline + Timestamp`, not `FunASR Local`.
- Confirm the server was started with `run_server.sh`.
- Confirm `--model-dir` is the `speech_paraformer-large-vad-punc...` model.
- Check `log.txt` for model download or initialization errors.
