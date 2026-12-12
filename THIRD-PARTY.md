# 第三方组件与许可证说明

眠川署名适用于本项目维护部分（`AGPL-3.0-only`，见根目录 [LICENSE](LICENSE)）；第三方组件保留各自作者与许可证。

## 内嵌原生 C 组件

| 组件 | 用途 | 许可证与来源 |
| --- | --- | --- |
| 7-Zip LZMA SDK (`native/lzma-sdk/C/`) | 单流原生 LZMA 编码与解码 | Public Domain；说明见 [native/LZMA-SDK-NOTICE.txt](native/LZMA-SDK-NOTICE.txt)，上游 https://www.7-zip.org/sdk.html |

## Rust Crates 依赖

所有 Rust 依赖均通过 [Cargo.toml](Cargo.toml) 与 [Cargo.lock](Cargo.lock) 声明，采用 MIT / Apache-2.0 / BSD / Zlib 等开源许可证（核心包括 `tao`、`wry`、`reqwest`、`serde`、`serde_json`、`lz4_flex`、`xz2`、`md4`、`md-5`、`sha2`、`blake2`、`png`、`base64`、`rfd`、`chrono`、`uuid`、`windows-sys`）。

## 相对 v1.x 的第三方依赖变更

v2.0.0 纯 Rust 重写版已彻底移除 v1.x 中的全部外部预编译第三方二进制依赖（`AssetsTools.NET.dll`、`class.tpk`、`netstandard.dll`、`xz.exe`、`liblzma.dll`、`librsync.net.dll`、`Blake2Sharp.dll`），所有核心解析、压缩、校验与签名逻辑均由本仓库源码与上述可重现依赖编译生成。
