# CCopy

<p align="center">
  <a href="../../README.md">简体中文</a> |
  <a href="../../README.en.md">English</a> |
  <a href="./README.zh-TW.md">繁體中文</a> |
  <a href="./README.ja.md">日本語</a> |
  <b>한국어</b> |
  <a href="./README.es.md">Español</a> |
  <a href="./README.fr.md">Français</a> |
  <a href="./README.de.md">Deutsch</a> |
  <a href="./README.ru.md">Русский</a>
</p>

Rust + Slint로 만든 빠르고 가벼운 데스크톱 클립보드 기록 관리자입니다.

- 웹사이트: https://cgodx.github.io/CCopy/
- GitHub: https://github.com/CGodX/CCopy
- Gitee: https://gitee.com/ccgod/CCopy

## 핵심 기능

- 📝 **텍스트 기록** — 복사한 텍스트를 자동으로 저장
- 🖼️ **이미지 미리보기** — 스크린샷 및 이미지 파일 비동기 썸네일 미리보기
- 📁 **파일 기록** — 복사한 파일 경로와 유형 태그 표시
- 🔍 **빠른 검색** — 키워드 검색 시 메모 일치 항목을 최상단에 표시
- 🏷️ **카테고리 필터** — 전체 / 메모됨 / 텍스트 / 이미지 / 파일로 빠른 필터링
- ⌨️ **키보드 중심 탐색** — 마우스 없이 모든 조작 가능
- 📦 **SQLite 영구 저장** — 재시작 후에도 기록 유지
- ⚙️ **설정 패널** — 자동 시작, 전역 단축키, 표시 언어, 자동 정리, 동기화 설정
- 📌 **메모 보호** — `F2`로 메모를 추가한 항목은 자동 정리에서 영구 보호
- ☁️ **WebDAV 동기화** — LWW 충돌 병합 및 ETag 캐시 기반 다중 기기 동기화
- 🌐 **다국어 지원** — 9개 언어 내장, 시스템 언어 자동 감지 및 즉시 전환

## WebDAV 동기화 규칙

| 유형 | 메모만=켜짐 + 이미지=켜짐 | 메모만=켜짐 + 이미지=꺼짐 | 메모만=꺼짐 + 이미지=켜짐 | 메모만=꺼짐 + 이미지=꺼짐 |
|---|---|---|---|---|
| 텍스트 / 파일 | 메모 필요 | 메모 필요 | 전체 동기화 | 전체 동기화 |
| 이미지 | 메모 필요 | 동기화 안 함 | 전체 동기화 | 동기화 안 함 |

## 스크린샷

<img src="../../assets/main.png" alt="CCopy 메인 화면" width="500" />

<img src="../../assets/settings.png" alt="CCopy 설정 및 통계" width="575" />

## 단축키

| 단축키 | 동작 |
|---|---|
| `Alt + V` | 기록 패널 호출 (설정에서 변경 가능) |
| `↑` / `↓` | 목록 위/아래 이동 |
| `Alt + ←` / `Alt + →` | 카테고리 전환 |
| `Enter` | 선택한 항목 붙여넣기 |
| `F2` | 메모 편집 |
| `Del` | 항목 삭제 |
| `Esc` | 패널 닫기 |

## 빌드 및 실행

```bash
cargo run
cargo build --release
```
