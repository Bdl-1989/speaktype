# SpeakType

SpeakType 是一个基于 `Tauri`、`Rust`、`React` 和 `TypeScript` 的轻量级桌面语音输入工具。

当前这个精简版本只专注一条主链路：

`录音 → 转写 → 润色 → 输入`

现在它是一个 **BYOK（自备密钥）** 应用：

- 语音识别固定使用 `豆包流式语音识别 2.0`
- 文本润色固定使用 `豆包方舟`
- 需要你自己提供 `Doubao App ID`、`Doubao Access Token` 和 `Gemini` Key
- 不再包含账号、订阅、云代理、场景包等能力

## 当前功能

- 全局热键语音输入
- 浮动胶囊状态 UI
- AI 清洗与润色
- 可选翻译模式
- 选中文本改写模式
- 自定义词典
- 本地历史记录
- 通过键盘模拟把文本输入到任意桌面应用

## 技术栈

- 前端：`React` + `TypeScript` + `Zustand`
- 桌面壳：`Tauri v2`
- 后端：`Rust`
- 音频采集：Rust 音频处理链路
- STT：`豆包流式语音识别 2.0`
- LLM 润色：通过 OpenAI 兼容接口调用 `豆包方舟`
- 本地存储：`tauri-plugin-store` + `SQLite`

## 开始使用

### 前置要求

- `Node.js` 20+
- `Rust` stable
- 当前平台对应的 Tauri 依赖

### 安装依赖

```bash
npm install
```

### 开发运行

```bash
npm run tauri dev
```

### 构建

```bash
npm run tauri build
```

## 初始配置

### 推荐本地部署

如果你先想把本地语音识别跑起来，优先看 FireRedASR2S：

- [FireRedASR2S 本地 + 时间戳 Quickstart](docs/fireredasr2s-local-timestamp-quickstart.md)

其他本地 quickstart：

- [SenseVoice 本地 + 时间戳 Quickstart](docs/sensevoice-local-timestamp-quickstart.md)
- [Whisper 本地 Quickstart](docs/whisper-local-quickstart.md)
- [FunASR 离线 + 时间戳 Quickstart](docs/funasr-offline-timestamp-quickstart.md)
- [FunASR Windows Quickstart](docs/funasr-windows-quickstart.md)

完整接入总览见：

- [模型接入教程](docs/model-integration-guides.md)

首次启动时，应用会要求填写：

- `豆包 App ID`
- `豆包 Access Token`
- `Ark API Key`
- `豆包 Endpoint ID`

当前保留的核心设置只有：

- 热键
- 语音语言
- 是否启用润色
- 翻译目标语言
- 选中文本模式
- 词典术语

## 工作流程

1. 按下或按住热键
2. 开始说话
3. 音频流式发送给 `豆包流式语音识别 2.0` 做转写
4. 文本交给 `豆包方舟` 做清洗和润色
5. 最终结果直接输入到当前活动应用
6. 同时保存一条本地历史记录

## 项目结构

```text
src/              React 前端
src-tauri/src/    Rust 后端
```

后端关键模块：

- `src-tauri/src/pipeline.rs`
- `src-tauri/src/stt/`
- `src-tauri/src/llm/`
- `src-tauri/src/storage/mod.rs`

## 说明

- SpeakType 面向本地优先的语音输入工作流
- API Key 和 provider 配置会保存在本机
- 键盘模拟输出适合在任意桌面应用中使用

## 模型接入教程（完整拷贝）

- `docs/model-integration-guides.md`
- `docs/integration-cloud-voice-model.md`
- `docs/integration-llm-for-ai-correction.md`

## 许可证

MIT
