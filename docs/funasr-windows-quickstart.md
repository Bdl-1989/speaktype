# FunASR / Paraformer Windows Quickstart

This guide runs the FunASR runtime in Docker Desktop on Windows and exposes a local WebSocket endpoint for OpenTypeless.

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

docker run --name funasr-2pass `
  -p 10096:10095 `
  --privileged=true `
  -v "${models}:/workspace/models" `
  -it registry.cn-hangzhou.aliyuncs.com/funasr_repo/funasr:funasr-runtime-sdk-online-cpu-0.1.13
```

Inside the container:

```bash
cd FunASR/runtime

nohup bash run_server_2pass.sh \
  --download-model-dir /workspace/models \
  --vad-dir damo/speech_fsmn_vad_zh-cn-16k-common-onnx \
  --model-dir damo/speech_paraformer-large_asr_nat-zh-cn-16k-common-vocab8404-onnx \
  --online-model-dir damo/speech_paraformer-large_asr_nat-zh-cn-16k-common-vocab8404-online-onnx \
  --punc-dir damo/punc_ct-transformer_zh-cn-common-vad_realtime-vocab272727-onnx \
  --lm-dir damo/speech_ngram_lm_zh-cn-ai-wesp-fst \
  --itn-dir thuduj12/fst_itn_zh \
  --certfile 0 \
  > log.txt 2>&1 &
```

Check logs:

```bash
tail -f log.txt
```

## Test The Runtime

From PowerShell:

```powershell
docker exec -it funasr-2pass bash
cd FunASR/runtime/python/websocket
python3 funasr_wss_client.py --host "127.0.0.1" --port 10095 --mode 2pass
```

OpenTypeless should use:

```text
ws://127.0.0.1:10096
```

## OpenTypeless Settings

In Settings -> AI Polish:

- STT Provider: `FunASR Local`
- FunASR WebSocket URL: `ws://127.0.0.1:10096`
- FunASR Mode: `2pass`
- Enable inverse text normalization: on

Use `Test STT connection` before recording.
