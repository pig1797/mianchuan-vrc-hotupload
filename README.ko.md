<p align="center">
  <a href="README.zh-CN.md"><img src="assets/badges/lang-zh.svg" alt="简体中文" height="32" /></a>&nbsp;
  <a href="README.md"><img src="assets/badges/lang-en.svg" alt="English" height="32" /></a>&nbsp;
  <a href="README.ja.md"><img src="assets/badges/lang-ja.svg" alt="日本語" height="32" /></a>&nbsp;
  <a href="README.ko.md"><img src="assets/badges/lang-ko-active.svg" alt="한국어" height="32" /></a>
</p>

<p align="center">
  <a href="https://github.com/pig1797/mianchuan-vrc-hotupload/releases/latest/download/MianchuanUploader.exe"><img src="assets/badges/download-exe-ko.svg" alt="Download .EXE" height="48" /></a>
</p>

> [!TIP]
> 위 버튼을 눌러 .exe 를 바로 다운로드해 실행하세요 (우측 상단 초록색 Code → Download ZIP 은 소스 코드입니다) · [전체 릴리스](https://github.com/pig1797/mianchuan-vrc-hotupload/releases)
# 몐촨 VRC 핫 업로더 (v2.0 · Pure Rust 단일 파일 에디션)

**제작자:** 몐촨 (Mianchuan / 眠川)  
**라이선스:** GNU AGPL-3.0 (`AGPL-3.0-only`) — 전체 조항은 [LICENSE](LICENSE) 참고.

Unity 없이 VRChat `.vrca` 아바타와 `.vrcw` 월드를 직접 업로드하는 Windows 데스크톱 도구입니다. PC / Quest 듀얼 플랫폼 월드 페어링, 폴더 스캔, 이어올리기 체크포인트, 구조화된 업로드 영수증, 아바타 일괄 다운로드(커버 이미지·설명 포함), 그리고 **한국어 / 영어 / 중국어 / 일본어 실시간 언어 전환**을 지원합니다.

## 2차 개발 및 출처 표기

GNU AGPL-3.0 조건을 준수하는 범위에서 포크, 수정 및 재배포를 환영합니다. 기존 저작권 및 라이선스 고지를 유지하고, 파생 프로젝트의 소개·정보 페이지 또는 README에 **`원작자: 眠川 (Original Author: Mianchuan)`** 을 명확히 표기해 주세요.

## v2.0 주요 특징

- **Pure Rust + WebView2 단일 실행 파일 (약 3 MB)**: 7-Zip LZMA SDK를 정적 링크(`/MT`)하여 외부 서드파티 DLL 의존성을 완전히 제거했습니다.
- **4개 국어 실시간 전환**: 최초 실행 시 시스템 언어를 자동 감지하며, 사이드바에서 재시작 없이 `中文 / EN / 日本語 / 한국어` 를 즉시 전환할 수 있습니다.
- **6페이지 워크스페이스**:
  - `01 아바타 업로드`: 실시간 커버 미리보기(기본 중립 배경 포함), 빠른 사전 검사, 네이티브 단일 스트림 LZMA 리팩, 서버 보안 분석 확인 및 실패 시 자동 롤백.
  - `02 월드 업로드`: PC / Quest 단일·듀얼 업로드, 플랫폼 감지, Udon Code Signing 경계 준수(내장 VRCF 서명 또는 사용자가 제공한 공식 `.txt` 서명만 전달하며 Udon 바이트코드를 변조하거나 서명을 위조하지 않음).
  - `03 폴더 스캔`: `.vrca` / `.vrcw` 재귀 스캔 및 PC + Quest 월드·커버·설명 자동 매칭.
  - `04 대기열 & 이어올리기`: 아바타(보라) / 월드(주황) 색상 구분 및 썸네일 카드, 3단계 실시간 진행률, 인라인/메모장 로그 보기, 중단 작업 이어올리기.
  - `05 아바타 다운로드`: 목록 로드 즉시 6스레드 백그라운드 병렬 커버 프리페치 및 로컬 디스크 캐시, 행 썸네일 + 우측 미리보기 패널, `.vrca` + 커버 이미지 + 설명 `.txt` 일괄 저장.
  - `06 업로드 영수증`: SHA-256, UnityFS 변경 요약 및 서버 분석 상태를 JSON으로 기록.

## 빠른 시작

요구 사양: Windows 10/11 x64 (Microsoft Edge WebView2 Runtime 기본 포함). Unity, 라이선스 키, 외부 인증 서버가 필요 없으며 VRChat 공식 제품이 아닙니다.

1. [Releases](https://github.com/pig1797/mianchuan-vrc-hotupload/releases/latest)에서 `MianchuanUploader-v2.0.1-windows-x64.exe`를 다운로드합니다.
2. 실행 후 좌측 하단에서 VRChat 계정으로 로그인합니다(TOTP / 이메일 OTP 2FA 지원).
3. 아바타 또는 월드를 선택하고 이름과 커버 미리보기를 확인한 뒤 업로드를 시작합니다.

본인이 소유하거나 사용 권한을 보유한 리소스만 처리하세요.

## 소스에서 빌드

Windows x64 Rust(MSVC 툴체인)와 Visual Studio C++ Build Tools가 필요합니다:

```powershell
cargo test
cargo build --release
.\target\release\mianchuan-uploader.exe --self-test
```

## 보안 및 라이선스

로그인 세션은 `%LOCALAPPDATA%\Mianchuan.VrcHotUpload`에 Windows DPAPI로 암호화 저장됩니다. 본 프로젝트는 `AGPL-3.0-only` 라이선스를 따르며, 서드파티 고지는 [THIRD-PARTY.md](THIRD-PARTY.md), 구 C# 버전은 [`v1-legacy-csharp`](https://github.com/pig1797/mianchuan-vrc-hotupload/tree/v1-legacy-csharp) 태그에 보관되어 있습니다.
