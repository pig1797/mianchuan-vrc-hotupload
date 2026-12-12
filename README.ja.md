<p align="center">
  <a href="README.zh-CN.md"><img src="https://img.shields.io/badge/%F0%9F%87%A8%F0%9F%87%B3_%E7%AE%80%E4%BD%93%E4%B8%AD%E6%96%87-E53935?style=for-the-badge" alt="简体中文" /></a>
  <a href="README.md"><img src="https://img.shields.io/badge/%F0%9F%87%BA%F0%9F%87%B8_English-1E88E5?style=for-the-badge" alt="English" /></a>
  <a href="README.ja.md"><img src="https://img.shields.io/badge/%F0%9F%87%AF%F0%9F%87%B5_%E6%97%A5%E6%9C%AC%E8%AA%9E-8E24AA?style=for-the-badge" alt="日本語" /></a>
  <a href="README.ko.md"><img src="https://img.shields.io/badge/%F0%9F%87%B0%F0%9F%87%B7_%ED%95%9C%EA%B5%AD%EC%96%B4-00897B?style=for-the-badge" alt="한국어" /></a>
</p>

<p align="center">
  <a href="https://github.com/pig1797/mianchuan-vrc-hotupload/releases/latest/download/MianchuanUploader.exe">
    <img src="https://img.shields.io/badge/%E2%AC%87%EF%B8%8F_.EXE_%E3%82%92%E7%9B%B4%E6%8E%A5%E3%83%80%E3%82%A6%E3%83%B3%E3%83%AD%E3%83%BC%E3%83%89-Windows_x64_%E5%8D%98%E4%B8%80%E3%83%95%E3%82%A1%E3%82%A4%E3%83%AB-2ea44f?style=for-the-badge" alt="Direct Download EXE" />
  </a>
</p>

> 👆 **上の緑ボタンから `.exe` を直接ダウンロードして起動してください（右上の `Code → Download ZIP` はソースコードです）。**

# 眠川 VRC ホットアップローダー（v2.0 · Pure Rust 単一ファイル版）

**作者：** 眠川 (Mianchuan)  
**ライセンス：** GNU AGPL-3.0（`AGPL-3.0-only`）、詳細は [LICENSE](LICENSE) を参照してください。

Unity を使わずに VRChat の `.vrca` アバターや `.vrcw` ワールドを直接アップロードできる Windows デスクトップツールです。PC / Quest デュアルプラットフォーム対応、フォルダ一括スキャン、レジューム機能、構造化アップロードレシート、アバター一括ダウンロード（カバー画像・説明文付き）、および **日本語・英語・簡体字中国語・韓国語のリアルタイム言語切替** に対応しています。

## 二次開発とクレジット表記

GNU AGPL-3.0 に従う限り、フォーク・改変・再配布を歓迎します。元の著作権表示およびライセンス表記を保持し、派生プロジェクトの作者紹介・About ページまたは README に **`原作者：眠川 (Original Author: Mianchuan)`** を明記してください。

## v2.0 の主な特徴

- **Pure Rust + WebView2 単一実行ファイル（約 3 MB）**：7-Zip LZMA SDK を静的リンク（`/MT`）し、外部サードパーティ DLL 依存を完全に排除しました。
- **4 言語リアルタイム切替**：初回起動時にシステム言語を自動判別し、サイドバーから再起動なしで `中文 / EN / 日本語 / 한국어` をいつでも切り替えられます。
- **6 ページのワークスペース**：
  - `01 アバターアップロード`：リアルタイムサムネイルプレビュー、事前チェック、ネイティブ単一ストリーム LZMA 再パック、サーバーセキュリティ解析監視、失敗時自動ロールバック。
  - `02 ワールドアップロード`：PC / Quest 単一・両対応、プラットフォーム検出、Udon Code Signing 境界の厳守（VRCF 埋め込み署名または公式署名 `.txt` のみ透過、Udon バイトコード改変・署名偽造なし）。
  - `03 フォルダスキャン`：`.vrca` / `.vrcw` を再帰検索し、PC + Quest ワールド・カバー画像・説明文を自動ペアリング。
  - `04 キュー & レジューム`：アバター（紫）/ ワールド（琥珀）の明確な色分け＋サムネイル表示、3 段階進捗、インライン／メモ帳ログ表示、中断タスクのレジューム。
  - `05 アバターダウンロード`：リスト取得と同時に 6 スレッド並列で全カバー画像を先読み＆ローカルキャッシュ、行内サムネイル＋右側プレビューパネル、`.vrca` + カバー画像 + 説明文 `.txt` の一括保存。
  - `06 アップロード履歴`：SHA-256、UnityFS 差分サマリー、サーバー解析結果を JSON レシートとして保存。

## クイックスタート

動作環境：Windows 10/11 x64（Microsoft Edge WebView2 Runtime 同梱環境）。Unity・ライセンスキー・認証サーバーは不要です。VRChat 公式製品ではありません。

1. [Releases](https://github.com/pig1797/mianchuan-vrc-hotupload/releases/latest) から `MianchuanUploader-v2.0.1-windows-x64.exe` をダウンロードします。
2. ダブルクリックで起動し、左下から VRChat アカウントにログインします（TOTP / メール OTP 2FA 対応）。
3. アバターまたはワールドを選択し、名前とカバーを確認してアップロードを開始します。

ご自身が所有または使用許諾を得たアセットのみを扱ってください。

## ソースからのビルド

Windows x64 Rust（MSVC ツールチェーン）と Visual Studio C++ Build Tools が必要です：

```powershell
cargo test
cargo build --release
.\target\release\mianchuan-uploader.exe --self-test
```

## セキュリティとライセンス

ログインセッションは `%LOCALAPPDATA%\Mianchuan.VrcHotUpload` に Windows DPAPI で暗号化保存されます。本プロジェクトのライセンスは `AGPL-3.0-only` です。サードパーティ一覧は [THIRD-PARTY.md](THIRD-PARTY.md)、旧 C# 版はタグ [`v1-legacy-csharp`](https://github.com/pig1797/mianchuan-vrc-hotupload/tree/v1-legacy-csharp) を参照してください。
