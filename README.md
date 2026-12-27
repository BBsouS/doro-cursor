# DoroCursor v4.2.0

![Platform: Windows x64](https://img.shields.io/badge/platform-Windows%20x64-0078D6?style=flat-square)
![Language: Rust](https://img.shields.io/badge/built%20with-Rust-orange?style=flat-square)
![UI: EN / KO Auto](https://img.shields.io/badge/tray%20UI-EN%20%2F%20KO%20Auto-8a63d2?style=flat-square)
![License: PolyForm Noncommercial 1.0.0](https://img.shields.io/badge/license-PolyForm%20Noncommercial%201.0.0-ff69b4?style=flat-square)
![Zero Hooks](https://img.shields.io/badge/global%20hooks-0%20(Anticheat%20Safe)-2ea44f?style=flat-square)

**[English Guide](#english-guide) · [한국어 안내](#한국어-안내)**

A standalone, zero-asset, 360-degree 2.5D procedural Doro desktop cursor overlay for Windows written in pure Rust (`~895KB` single `.exe`).  
외부 이미지·폰트·DLL 없이 100% 순수 Rust 수학 벡터 코드로 실시간 렌더링되는 Windows용 순정 도로롱 데스크톱 커서 오버레이(`~895KB`)입니다.

![DoroCursor v4.2.0 Preview Sheet](./assets/preview.png)

---

## English Guide

> [!IMPORTANT]
> **Unofficial Non-Commercial Fan Project & License Notice**  
> This is an unofficial, non-commercial fan project depicting the community-created character **Doro**, inspired by Dorothy from ***GODDESS OF VICTORY: NIKKE*** (**© SHIFT UP Corp.**). Zero official game assets are included. The entire software engine is licensed under the **[PolyForm Noncommercial License 1.0.0](./LICENSE)** — commercial use and paid character-reskin distributions are strictly prohibited. See [NOTICE.md](./NOTICE.md) for full details.

### Download & Quick Start

1. Download the single `doro-cursor.exe` file from the [**Releases page**](https://github.com/BBsouS/doro-cursor/releases/latest).
2. Double-click `doro-cursor.exe` (no installer required) — Doro immediately appears and follows your cursor.
3. **Right-click the Doro icon in the Windows system tray** (bottom-right taskbar) to adjust size, pixel style, outline, bounce, typing animation, cursor hiding, fullscreen auto-pause, startup launch, or tray language (`Language (언어)`).
4. **Automatic English / Korean UI:** DoroCursor automatically detects your Windows UI language (`ko-KR` displays Korean; English, Japanese, and all other locales default to English) and lets you switch anytime via `Language (언어)` -> `Auto (System Default)` / `한국어` / `English`.

### Features

- **Pure 360° 2.5D Procedural Vector Engine**
  - **0** external images, sprite sheets, fonts, or config files — one lightweight `~895KB` executable (`doro-cursor.exe`)
  - Real-time 8-angle Catmull-Rom vector morphing, 2.5D projection, 2x supersampling, and zero-allocation frame buffer reuse
- **Automatic Bilingual Tray UI (`EN` / `KO`)**
  - Detects Windows system UI language automatically via standard `kernel32.dll` (`GetUserDefaultUILanguage`) with zero extra DLLs
  - Instant manual override in the tray menu (`Language (언어)`), saved to `HKCU\Software\DoroCursor` with live tray tooltip updates
- **Interactive Mouse & Keyboard Reactions**
  - **Left-Click:** Front-paw boop punch + snappy mini bounce
  - **Right-Click:** Two-paw cheer hop
  - **Scroll Wheel:** 360° 3D spin jump (supports chained scrolling)
  - **Left-Drag:** Picked up by the scruff with dangling pendulum physics
  - **Fast Horizontal Shake:** Spinning-eye dizzy tumble
  - **10+ Seconds Idle:** Curls up into `Zzz` sleep mode (startles awake when you move the cursor)
  - **Typing Motion (Bongo Doro):** Pops out a mini keyboard and taps along while you type
- **Real-Time 3-Tier Pixel Style**
  - `Off — Smooth Figure (Default)` / `Soft Pixel (High-Density)` / `Classic Pixel (48px Retro)`
- **System Tray Customization**
  - **8 Size Presets:** `0.50x` (`Tiny Mini`) to `2.20x` (`Giant 4K`), with automatic Per-Monitor DPI V2 scaling
  - **3 Outline Styles:** `White Sticker (Default)` / `Ink Line Only` / `Soft Pink Sticker`
  - **3 Walk Bounce Levels:** `Off (Steady Trot)` / `Subtle (Default)` / `Bouncy (Mochi)`
  - **3 Follow Speeds:** `Relaxed` / `Normal` / `Hyper Doro`
  - **Motion Test Submenu:** Preview every animation directly from the tray menu
- **Gamer-Friendly Design**
  - **Auto-Pause in Fullscreen:** Automatically hides the overlay and restores the system cursor when a fullscreen game or video is foreground
  - **3-Tier System Cursor Mode:** `Show System Cursor` / `Hide Arrow/Hand Only (Keep Text/Resize)` / `Hide All System Cursors`
  - **Crash-Safe Cursor Restore Watcher:** Even if terminated forcefully while hiding cursors, the `--watch` companion guard restores OS cursors immediately
  - **Global Pause Hotkey:** `Ctrl + Alt + Shift + D`

### Anticheat & Privacy Safety

DoroCursor is engineered from the ground up to avoid game anticheat false positives and privacy concerns.

| Category | Design & Implementation |
| :--- | :--- |
| **Network Calls** | **0** — Zero sockets, HTTP clients, telemetry, or update checks; no Windows network DLLs are linked. |
| **Global Hooks** | **0** — Never calls `SetWindowsHookEx`, `WH_MOUSE_LL`, or `WH_KEYBOARD_LL`. Mouse reactions use read-only Win32 Raw Input (`RIDEV_INPUTSINK`) only. |
| **Keyboard Keycode Capture** | **0 bits** — No keyboard hook and no keyboard Raw Input. Typing activity is inferred solely from the `GetLastInputInfo` timestamp difference while the mouse is stationary. |
| **External Config Files** | **0** — No INI/JSON files are written; settings live strictly under `HKCU\Software\DoroCursor` (plus `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` only if startup launch is enabled). |
| **Dynamic Libraries** | Links only 7 standard Windows OS system DLLs alongside a static CRT (`+crt-static`). |

### Windows SmartScreen Note

Because this is a free, non-commercial indie open-source release without a paid EV code-signing certificate, Windows Defender SmartScreen may display *"Windows protected your PC"* on first launch.

1. Click **`More info`** in the SmartScreen prompt.
2. Click **`Run anyway`** to start DoroCursor.
3. Prefer building your own binary? You can inspect the entire Rust source and compile it directly in two commands below.

### Build from Source

Build natively on Windows 10/11 with standard Rust stable (`x86_64-pc-windows-msvc` + Visual Studio Build Tools *Desktop development with C++*):

```powershell
# Run unit tests
cargo test --locked

# Build standalone release executable (target\release\doro-cursor.exe)
cargo build --release --locked

# Optional: regenerate the 7-tile dark/light verification preview sheet
.\target\release\doro-cursor.exe --dump-sheet .\assets\preview.png
```

### License & Credits

- **Software License:** [PolyForm Noncommercial License 1.0.0](./LICENSE) (Copyright © 2026 BBsouS). Commercial use and paid or paywalled character-reskin distributions are strictly prohibited.
- **Full Legal Notice & IP Attribution:** See [NOTICE.md](./NOTICE.md).
- **Original IP:** Unofficial, non-commercial fan work inspired by *GODDESS OF VICTORY: NIKKE* (**© SHIFT UP Corp.**). Unaffiliated with SHIFT UP Corp.; zero official game assets are extracted or bundled.
- **Inspiration:** The interactive desktop cursor pet concept was inspired by [**Cat cursor**](https://cat-cursor-xi.vercel.app/). DoroCursor shares zero code, models, or assets with that project — every line of its Rust 2.5D vector morphing rig, pixel quantizer, physics state machine, and Win32 overlay is a 100% clean-room implementation written from scratch.

---

## 한국어 안내

> [!IMPORTANT]
> **비공식·비영리 팬 프로젝트 및 비상업 라이선스 안내**  
> 본 프로젝트는 **《승리의 여신: 니케》(GODDESS OF VICTORY: NIKKE, © SHIFT UP Corp.)**의 캐릭터 '도로시'에서 파생된 커뮤니티 2차 창작 캐릭터 '도로롱(Doro)'을 구현한 비공식·비영리 팬 제작물입니다. 게임 공식 리소스를 단 1바이트도 포함하지 않으며, 소프트웨어 엔진 전체는 **[PolyForm Noncommercial License 1.0.0](./LICENSE)**에 따라 상업적 이용 및 캐릭터 스킨 교체 판매가 엄격히 금지됩니다. 자세한 내용은 [NOTICE.md](./NOTICE.md)를 확인하세요.

### 다운로드 및 바로 실행

1. [**Releases 페이지**](https://github.com/BBsouS/doro-cursor/releases/latest)에서 최신 `doro-cursor.exe` 파일 하나만 내려받습니다.
2. 별도의 설치 과정 없이 `doro-cursor.exe`를 더블클릭하면 즉시 화면에 도로롱이 나타나 커서를 따라다닙니다.
3. 작업 표시줄 우측 하단 **시스템 트레이의 도로롱 아이콘을 우클릭**하면 크기, 도트 감성, 외곽선, 탄성, 커서 숨김, 타자 반응, 자동 실행, 언어를 자유롭게 바꿀 수 있습니다.
4. **자동 한·영 다국어 UI:** Windows 시스템 UI 언어를 자동 감지하여 한국어 Windows에서는 한국어로, 해외 로케일에서는 영어로 자동 표시되며 `언어 (Language)` 서브메뉴에서 언제든 수동 전환할 수 있습니다.

### 주요 기능

- **360도 2.5D 프로시저럴 렌더링**
  - 외부 이미지·스프라이트 시트·설정 파일 **0개**, 단일 `~895KB` 실행 파일(`doro-cursor.exe`)
  - 8방향 Catmull-Rom 벡터 모핑과 2.5D 투영, 2x 슈퍼샘플링 및 무할당(Zero-Allocation) 프레임 버퍼 재사용
- **자동 한·영 다국어 UI 및 트레이 언어 스위처**
  - 추가 DLL 없이 Windows 표준 `kernel32.dll`(`GetUserDefaultUILanguage`)로 시스템 언어를 자동 판별
  - 트레이 `언어 (Language)` 메뉴에서 `자동 (시스템 언어)` / `한국어` / `English` 즉시 전환 및 호버 툴팁 실시간 갱신
- **반응형 모션 (마우스·키보드 인터랙션)**
  - **좌클릭**: 앞발 콕 찌르기 펀치 + 경쾌한 미니 바운스
  - **우클릭**: 양앞발 점프 환호 인사
  - **마우스 휠**: 빙그르르 360도 3D 회전 점프 (연속 스크롤 체이닝 지원)
  - **좌클릭 드래그**: 목덜미를 잡혀 대롱대롱 매달려 발버둥치는 진자 물리
  - **마우스 빠른 좌우 흔들기**: 눈이 빙글빙글 도는 어지럼증 쓰러지기
  - **10초 이상 정지**: 스스로 웅크려 `Zzz` 수면 모드 진입 (커서 이동 시 깜짝 기상)
  - **타자 반응 (봉고 도로롱)**: 키보드 입력 시 미니 키보드를 띄우고 양앞발로 타닥타닥 타이핑
- **실시간 3단계 도트 스타일**
  - `끄기 — 부드러운 피규어 (기본)` / `살짝 도트 감성 (고밀도 픽셀)` / `클래식 도트 (48px 레트로)`
- **세밀한 커스터마이징 (시스템 트레이 우클릭 메뉴)**
  - **8단계 크기**: `0.50x` (초소형 미니) ~ `2.20x` (초대형 4K), 모니터별 Per-Monitor DPI V2 자동 대응
  - **3단계 외곽선**: `흰색 스티커` / `검은 펜선만` / `연분홍 스티커`
  - **3단계 이동 탄성**: `끄기` / `담백하게` / `뚱실하게`
  - **3단계 추적 속도**: `느긋하게` / `보통` / `광속 도로롱`
  - **모션 테스트**: 모든 리액션을 트레이 메뉴에서 즉시 미리보기
- **게이머 친화 설계**
  - **전체 화면 자동 일시정지**: 전체 화면 게임이나 영상 재생 감지 시 자동으로 오버레이를 숨기고 시스템 커서를 복구
  - **3단계 Windows 커서 표시**: `기본 커서 함께 표시` / `화살표·손가락만 숨김 (텍스트·크기조절 유지)` / `모든 Windows 커서 숨김`
  - **강제 종료 안전 복구 워처**: 커서 숨김 중 비정상 종료되더라도 `--watch` 감시 프로세스가 즉시 OS 기본 커서를 원복
  - **전역 일시정지 단축키**: `Ctrl + Alt + Shift + D`

### 보안 및 안티치트 안전성 투명 공개

DoroCursor는 게임 안티치트 오탐과 개인정보 우려를 원천 차단하도록 설계되었습니다.

| 항목 | 설계 원칙 및 구현 방식 |
| :--- | :--- |
| **네트워크 통신** | **0건** — 소켓·HTTP·텔레메트리·업데이트 체크 코드가 전혀 존재하지 않으며 Windows 네트워크 DLL을 링크하지 않습니다. |
| **전역 후킹 (Global Hooks)** | **0건** — `SetWindowsHookEx`, `WH_MOUSE_LL`, `WH_KEYBOARD_LL`을 일절 사용하지 않습니다. 마우스 반응은 읽기 전용 Win32 Raw Input(`RIDEV_INPUTSINK`)으로만 수신합니다. |
| **키보드 키코드 수집** | **0 bit** — 키보드 후킹이나 키보드 Raw Input을 등록하지 않습니다. `GetLastInputInfo`의 마지막 입력 타임스탬프와 마우스 정지 구간의 차집합만으로 타자 활동 여부만 추론합니다. |
| **외부 설정 파일** | **0개** — 별도의 INI/JSON 파일을 생성하지 않으며 `HKCU\Software\DoroCursor` 레지스트리만 사용합니다. (자동 실행 활성화 시 `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` 등록) |
| **동적 라이브러리** | Windows 표준 OS 시스템 DLL 7종만 정적 CRT(`+crt-static`)와 함께 링크합니다. |

#### Windows SmartScreen 첫 실행 안내

개인 비영리 오픈소스 배포본에는 고가의 EV 코드 서명 인증서가 포함되어 있지 않아, 첫 실행 시 Windows Defender SmartScreen에서 *"Windows의 PC 보호"* 경고가 표시될 수 있습니다.

1. 경고 창에서 **`추가 정보`**를 클릭합니다.
2. 하단에 나타나는 **`실행`** 버튼을 클릭하면 정상 실행됩니다.
3. 불안하시다면 아래 빌드 가이드에 따라 공개된 소스코드에서 직접 컴파일하여 사용하실 수 있습니다.

### 직접 빌드하는 법

Windows 10/11 표준 Rust MSVC 환경(Visual Studio Build Tools `Desktop development with C++` + Rust stable)에서 바로 빌드할 수 있습니다.

```powershell
# 단위 테스트 실행
cargo test --locked

# 릴리즈 단일 실행 파일 빌드 (target\release\doro-cursor.exe)
cargo build --release --locked

# 선택 사항: 7타일 다크/라이트 검증 프리뷰 시트 직접 생성
.\target\release\doro-cursor.exe --dump-sheet .\assets\preview.png
```

### 라이선스 및 저작권

- **소프트웨어 라이선스**: [PolyForm Noncommercial License 1.0.0](./LICENSE) (Copyright © 2026 BBsouS)
- **상세 고지 및 원작 IP 출처**: [NOTICE.md](./NOTICE.md)
- 본 소프트웨어의 코드·렌더러·알고리즘을 이용한 일체의 상업적 이용 및 **캐릭터 교체(스킨 갈이) 유료 판매·후원 전용 배포**를 금지합니다.
- 원작 IP: *GODDESS OF VICTORY: NIKKE* (© SHIFT UP Corp.) — 본 프로젝트는 비공식·비영리 팬 제작물입니다.
- **기획 영감 (Inspiration)**: 마우스 포인터를 따라다니며 클릭·흔들기·수면에 반응하는 커서 펫 콘셉트는 웹 인터랙티브 프로젝트인 [**Cat cursor**](https://cat-cursor-xi.vercel.app/)에서 영감을 얻었으며, 본 프로젝트의 모든 Rust 렌더링·물리·도트 양자화·Win32 오버레이 코드와 도로롱 2.5D 벡터 모델링은 해당 프로젝트의 코드나 모델링을 복제하지 않고 100% 백지 상태에서 독자 설계·구현한 클린룸 저작물입니다.
