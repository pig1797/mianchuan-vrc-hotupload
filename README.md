<p align="center">
  <a href="README.zh-CN.md"><img src="https://img.shields.io/badge/%F0%9F%87%A8%F0%9F%87%B3_%E7%AE%80%E4%BD%93%E4%B8%AD%E6%96%87-E53935?style=for-the-badge" alt="简体中文" /></a>
  <a href="README.md"><img src="https://img.shields.io/badge/%F0%9F%87%BA%F0%9F%87%B8_English-1E88E5?style=for-the-badge" alt="English" /></a>
  <a href="README.ja.md"><img src="https://img.shields.io/badge/%F0%9F%87%AF%F0%9F%87%B5_%E6%97%A5%E6%9C%AC%E8%AA%9E-8E24AA?style=for-the-badge" alt="日本語" /></a>
  <a href="README.ko.md"><img src="https://img.shields.io/badge/%F0%9F%87%B0%F0%9F%87%B7_%ED%95%9C%EA%B5%AD%EC%96%B4-00897B?style=for-the-badge" alt="한국어" /></a>
</p>

<p align="center">
  <a href="https://github.com/pig1797/mianchuan-vrc-hotupload/releases/latest/download/MianchuanUploader.exe">
    <img src="https://img.shields.io/badge/%E2%AC%87%EF%B8%8F_Download_.EXE_(%E7%82%B9%E6%AD%A4%E7%9B%B4%E6%8E%A5%E4%B8%8B%E8%BD%BD)-Windows_x64_%E5%8D%95%E6%96%87%E4%BB%B6-2ea44f?style=for-the-badge" alt="Direct Download EXE" />
  </a>
</p>

> 🇨🇳 **不会用 GitHub？直接点上方绿色大按钮下载 `.exe` 双击即用（不要点右上角绿色 `Code → Download ZIP` 下载源码！）** · [点此看中文说明](README.zh-CN.md)  
> 🇺🇸 **Click the green button above to download the `.exe` directly (do NOT use `Code → Download ZIP`).**  
> 🇯🇵 **上の緑ボタンから `.exe` を直接ダウンロードしてください（右上の `Code` ではありません）。** · [日本語ガイド](README.ja.md)  
> 🇰🇷 **위 초록색 버튼을 눌러 `.exe` 를 바로 다운로드하세요 (`Code → Download ZIP` 아님).** · [한국어 안내](README.ko.md)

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
