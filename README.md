<p align="center">
  <a href="README.zh-CN.md"><img src="assets/badges/lang-zh.svg" alt="简体中文" height="32" /></a>&nbsp;
  <a href="README.md"><img src="assets/badges/lang-en-active.svg" alt="English" height="32" /></a>&nbsp;
  <a href="README.ja.md"><img src="assets/badges/lang-ja.svg" alt="日本語" height="32" /></a>&nbsp;
  <a href="README.ko.md"><img src="assets/badges/lang-ko.svg" alt="한국어" height="32" /></a>
</p>

<p align="center">
  <a href="https://github.com/pig1797/mianchuan-vrc-hotupload/releases/latest/download/MianchuanUploader.exe"><img src="assets/badges/download-exe-en.svg" alt="Download .EXE" height="48" /></a>
</p>

> [!TIP]
> - **中文：** 直接点上方蓝色按钮下载 **.exe** 双击即用（**不要点**右上角绿色 **Code → Download ZIP** 下载源码）· [中文说明](README.zh-CN.md)
> - **EN:** Click the blue button above to download **.exe** directly (do **not** click green **Code → Download ZIP**).
> - **日本語：** 上の青いボタンから **.exe** を直接ダウンロードしてください（右上の **Code → Download ZIP** ではありません）· [日本語](README.ja.md)
> - **한국어：** 위 파란색 버튼을 눌러 **.exe** 를 바로 다운로드하세요 (**Code → Download ZIP** 아님) · [한국어](README.ko.md)

# Mianchuan VRC Hot Uploader (v2.0 · Pure Rust Single-File Edition)

**Author:** Mianchuan (眠川)  
**License:** GNU AGPL-3.0 (`AGPL-3.0-only`) — see [LICENSE](LICENSE).

A standalone Windows desktop tool for uploading VRChat `.vrca` avatars and `.vrcw` worlds without Unity, featuring PC / Quest dual-platform world pairing, folder scanning, resumable checkpoints, structured upload receipts, batch avatar downloading (with covers and descriptions), and **built-in live switching between English, Simplified Chinese, Japanese, and Korean**.

## Derivatives & Attribution

Forking, modifying, and redistributing under the terms of GNU AGPL-3.0 are welcome. Please keep the original author attribution and license notices, and clearly state **`Original Author: Mianchuan (原作者：眠川)`** in your project's author bio, About page, or README.

You may also list your own name and describe your changes; do not present a derivative as an independent original work or imply official endorsement by the original author. This notice clarifies attribution only and does not alter the rights or obligations of AGPL-3.0; third-party notices must also be preserved.

## Highlights (v2.0)

- **Single-File Pure Rust + WebView2 (~3 MB)**: Statically links the 7-Zip LZMA SDK (`/MT`) with zero external third-party DLLs (no `.NET Framework`, `AssetsTools.NET.dll`, `class.tpk`, `xz.exe`, or legacy `librsync.net.dll`).
- **4-Language Live UI**: Auto-detects system language on startup and lets you switch between `中文 / EN / 日本語 / 한국어` instantly without restarting.
- **6-Page Desktop Workspace**:
  - `01 Avatar Upload`: Live cover preview (with built-in neutral default cover), quick preflight, locked single-stream native LZMA repack, server security analysis polling, and automatic rollback on failure/cancel.
  - `02 World Upload`: PC / Quest single or dual-platform upload, live cover preview, platform probing, strict Udon Code Signing boundary (only passes through embedded VRCF signatures or user-provided official `.txt` signatures; never modifies Udon bytecode or forges signatures).
  - `03 Folder Scan`: Recursively scans `.vrca` / `.vrcw`, automatically pairs PC + Quest worlds, covers, and description files.
  - `04 Queue & Resume`: Distinct visual cards for Avatars (violet) vs Worlds (amber) with cover thumbnails, 3-stage live progress, inline & Notepad log viewer, and resumable checkpoints for failed/interrupted jobs.
  - `05 Avatar Download`: Automatically prefetches all remote covers in the background with 6 concurrent workers + local disk cache, inline row thumbnails + right-hand cover/description preview panel, and optional batch export of `.vrca` + cover image + description `.txt`.
  - `06 Upload Receipts`: Records source/output SHA-256, UnityFS diff summary, and layered server status.
- **Headless CLI**: Supports `--self-test`, `--preflight`, `--hotswap-avatar`, `--hotswap-world`, `--probe-world`, `--rsync-sig`, and `--world-sign`.

## Quick Start

Requirements: Windows 10/11 x64 (with Microsoft Edge WebView2 Runtime) and network access to VRChat API/file services. No Unity, no license key, and no external activation server required. Not an official VRChat product.

1. Download the single-file executable `MianchuanUploader-v2.0.1-windows-x64.exe` from [Releases](https://github.com/pig1797/mianchuan-vrc-hotupload/releases/latest).
2. Double-click to launch and sign in to VRChat in the bottom-left panel (supports TOTP / Email OTP 2FA).
3. Pick your `.vrca` or `.vrcw`, confirm name and cover preview, and start uploading.

Only process assets you own or are authorized to use. Final upload permissions, size limits, and security analysis results are determined by VRChat.

## Build from Source

Requires Windows x64 Rust (MSVC toolchain) and Visual Studio C++ Build Tools:

```powershell
cargo test
cargo build --release
.\target\release\mianchuan-uploader.exe --self-test
```

The output binary is generated at `target\release\mianchuan-uploader.exe` (statically linked via `.cargo/config.toml`).

## Security & Privacy

Account sessions are stored per Windows user under `%LOCALAPPDATA%\Mianchuan.VrcHotUpload` and encrypted with Windows DPAPI. Do not share that directory, and review logs before sharing them publicly.

## License

Maintained code in this repository is licensed under **GNU AGPL-3.0 (`AGPL-3.0-only`)**. Third-party components retain their respective licenses; see [THIRD-PARTY.md](THIRD-PARTY.md). The legacy C# implementation is archived at tag [`v1-legacy-csharp`](https://github.com/pig1797/mianchuan-vrc-hotupload/tree/v1-legacy-csharp).

<details>
<summary>Multilingual Summary (简体中文 / 繁體中文 / 日本語 / 한국어)</summary>

- **English**: VRChat VRCA / VRCW hotswap upload & Unity-free AssetBundle uploader / UnityFS repack tool for Windows x64 (upload avatars and PC/Quest worlds without Unity, single-file Rust app).
- **简体中文**：眠川 VRChat 热上传工具（VRCA 模型 / VRCW 世界免 Unity 上传器，AssetBundle / UnityFS 重打包，支持 PC / Quest 双端、文件夹扫描、断点续传、模型与封面/简介批量下载，Rust 单文件，内置中英日韩切换）。
- **繁體中文**：眠川 VRChat 熱插拔工具（VRCA 模型 / VRCW 世界免 Unity 上傳器，支援 PC / Quest 雙端、資料夾掃描、斷點續傳與模型批量下載）。
- **日本語**：Unity 不要（Unity なし）で VRChat アバター（.vrca）・ワールド（.vrcw）のアセットバンドルを直接アップロード・再アップロード・VRCA 再パックできる単一ファイル Rust ホットスワップ / ホットアップロード アバター アップロード ツール（PC / Quest 両対応、日本語 UI 内蔵）。
- **한국어**：Unity 없이（유니티 없이）VRChat 아바타(.vrca) 및 월드(.vrcw) 에셋번들 업로드·재업로드·VRCA 리팩을 지원하는 단일 파일 Rust 핫스왑 / 핫 업로드 아바타 업로드 도구 (PC / Quest 지원, 한국어 UI 내장).

</details>
