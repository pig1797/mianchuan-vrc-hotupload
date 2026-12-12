<p align="center">
  <a href="README.zh-CN.md"><img src="https://img.shields.io/badge/%F0%9F%87%A8%F0%9F%87%B3_%E7%AE%80%E4%BD%93%E4%B8%AD%E6%96%87-E53935?style=for-the-badge" alt="简体中文" /></a>
  <a href="README.md"><img src="https://img.shields.io/badge/%F0%9F%87%BA%F0%9F%87%B8_English-1E88E5?style=for-the-badge" alt="English" /></a>
  <a href="README.ja.md"><img src="https://img.shields.io/badge/%F0%9F%87%AF%F0%9F%87%B5_%E6%97%A5%E6%9C%AC%E8%AA%9E-8E24AA?style=for-the-badge" alt="日本語" /></a>
  <a href="README.ko.md"><img src="https://img.shields.io/badge/%F0%9F%87%B0%F0%9F%87%B7_%ED%95%9C%EA%B5%AD%EC%96%B4-00897B?style=for-the-badge" alt="한국어" /></a>
</p>

<p align="center">
  <a href="https://github.com/pig1797/mianchuan-vrc-hotupload/releases/latest/download/MianchuanUploader.exe">
    <img src="https://img.shields.io/badge/%E2%AC%87%EF%B8%8F_%E7%82%B9%E6%AD%A4%E7%9B%B4%E6%8E%A5%E4%B8%8B%E8%BD%BD_.EXE-Windows_x64_%E5%8D%95%E6%96%87%E4%BB%B6-2ea44f?style=for-the-badge" alt="点此直接下载 EXE" />
  </a>
</p>

> 👆 **点上方绿色大按钮直接下载 `.exe` 双击即用（不要点右上角绿色 `Code → Download ZIP`，那个是源码！）** · [查看历史版本](https://github.com/pig1797/mianchuan-vrc-hotupload/releases)

# VRC 热上传（v2.0 · Pure Rust 单文件版）

作者：眠川

许可证：GNU AGPL-3.0（`AGPL-3.0-only`），完整条款见 [LICENSE](LICENSE)。

Windows 桌面工具，支持 VRCA 模型上传、VRCW 世界上传、PC / Quest 双端世界配对、文件夹扫描、断点续传、结构化上传回执、我的模型批量下载（含封面与简介），以及**内置中 / 英 / 日 / 韩四语实时自由切换**。

## 二次开发与署名

欢迎在遵守 AGPL-3.0 许可证的前提下进行二次开发、修改和再分发。请保留本项目原有的作者署名与许可声明，并在衍生项目的作者介绍、关于页面或 README 中清晰注明：**原作者：眠川**。

你可以同时署上自己的名字，并说明所做的修改；请勿将原项目冒充为完全独立原创，也不要让衍生版本看起来像是由原作者发布或背书。本说明用于明确署名与来源，不改变 AGPL-3.0 许可证授予的权利及规定的义务；第三方组件的署名与许可仍须保留。

## v2.0 架构亮点

- **纯 Rust + WebView2 单文件静态编译（约 3 MB）**：静态链接 7-Zip LZMA SDK（`/MT`），零第三方 DLL 依赖，不再需要 `.NET Framework`、`AssetsTools.NET.dll`、`class.tpk`、`xz.exe` 或旧版 `librsync.net.dll`。
- **内置四国语言免重启切换**：首次启动按系统语言自动匹配，侧边栏支持随时一键切换 `中文 / EN / 日本語 / 한국어`。
- **完整六页面工作台**：
  - `01 模型上传`：实时封面预览（默认内置中性山景图）、快速预检、锁定单流原生 LZMA 重打包、服务器安全分析与失败自动回滚。
  - `02 世界上传`：PC / Quest 单端或双端上传、实时封面预览、平台探测、遵循 Udon Code Signing 边界（仅透传 VRCF 内嵌签名或用户提供的官方签名 `.txt`，不修改 Udon 程序字节、不伪造签名）。
  - `03 文件夹扫描`：递归扫描 `.vrca` / `.vrcw`，自动配对同目录 PC + Quest 世界、封面与简介文件并一键载入表单。
  - `04 上传队列 & 断点续传`：模型（紫）/ 世界（琥珀）醒目区分 + 封面缩略图、三阶段实时进度条、内嵌/记事本日志查看、中断任务断点恢复。
  - `05 我的模型下载`：拉取列表后自动 6 线程后台并发预载全部封面并本地缓存、行内缩略图 + 右侧封面/简介预览面板、支持批量同时导出 `.vrca` + 封面图片 + `简介.txt`。
  - `06 上传回执与历史`：记录源文件与成品包 SHA-256、UnityFS 差异摘要与分层服务端状态。
- **无头 CLI 模式**：支持 `--self-test`、`--preflight`、`--hotswap-avatar`、`--hotswap-world`、`--probe-world`、`--rsync-sig`、`--world-sign`。

## 快速开始

运行环境：Windows 10/11 x64（系统自带 Microsoft Edge WebView2 Runtime），以及可访问 VRChat API 和文件服务的网络。无需安装 Unity，无需卡密或自建授权服务器。本项目不是 VRChat 官方产品。

1. 前往 [Releases](https://github.com/pig1797/mianchuan-vrc-hotupload/releases/latest) 下载最新的单文件可执行程序 `MianchuanUploader-v2.0.1-windows-x64.exe`。
2. 双击运行，在左下角登录 VRChat 账号（支持 TOTP / Email OTP 二次验证）。
3. 在「模型上传」或「世界上传」选择资源包、确认名称与封面预览后点击开始上传，在「上传队列」查看实时进度与日志。

只处理你拥有或已获授权使用的资源。最终上传权限、大小限制和安全分析结果由 VRChat 决定；本工具不保证所有输入包均能通过。

## 从源码构建

需要 Windows x64 Rust（MSVC 工具链）与 Visual Studio C++ 生成工具：

```powershell
cargo test
cargo build --release
.\target\release\mianchuan-uploader.exe --self-test
```

编译产物位于 `target\release\mianchuan-uploader.exe`（通过 `.cargo/config.toml` 自动启用 `+crt-static` 静态链接）。

## 隐私与许可

账号会话独立存储在当前用户的 `%LOCALAPPDATA%\Mianchuan.VrcHotUpload`，使用 Windows 当前用户的 DPAPI 保护。请勿分享该目录；公开日志前也应检查账号信息和本地路径。

本项目维护的代码采用 GNU Affero General Public License 第 3 版（`AGPL-3.0-only`）。第三方依赖保留各自的许可证和版权声明，见 [THIRD-PARTY.md](THIRD-PARTY.md)。旧版 C# 实现保留在 Git 历史提交与 [`v1-legacy-csharp`](https://github.com/pig1797/mianchuan-vrc-hotupload/tree/v1-legacy-csharp) 标签中。
