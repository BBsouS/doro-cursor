# Notice & Attribution

Required Notice: Copyright (c) 2026 BBsouS (https://github.com/BBsouS/doro-cursor)

---

## 1. 소프트웨어 엔진 저작권 및 비상업 라이선스 고지

**Copyright (c) 2026 BBsouS.** All rights reserved under the [PolyForm Noncommercial License 1.0.0](./LICENSE).

본 소프트웨어에 포함된 아래의 모든 소스코드 및 알고리즘은 `PolyForm Noncommercial License 1.0.0`에 따라 보호됩니다.

- 2.5D 프로시저럴 벡터 모핑 렌더러 (`src/doro_model.rs`, `src/math.rs`)
- 실시간 도트 양자화기 및 외곽선 합성기 (`src/outline.rs`)
- 물리·반응형 입력 상태머신 (`src/behavior.rs`)
- Win32 레이어드 오버레이, Raw Input 수신기, 커서 복구 워처 및 설정 모듈 (`src/overlay.rs`, `src/cursor_hide.rs`, `src/config.rs`, `src/main.rs`, `src/sheet.rs`, `build.rs`)

### 상업적 도용 및 스킨 교체 판매 금지

본 소프트웨어의 전체 또는 일부 모듈 추출, 리팩터링, **캐릭터 교체(스킨 갈이) 파생물**을 포함한 일체의 상업적 이용을 엄격히 금지합니다.

- 유료 판매, 유료 구독·후원자 전용 배포 (Patreon, BOOTH, Steam, Gumroad, 팬박스 등 일체의 수익화 플랫폼 포함)
- 상업 제품·광고·유료 번들·스트리밍 유료 상품 등에의 포함 또는 재배포
- 저작권 및 라이선스 고지(`LICENSE`, `NOTICE.md`, `Required Notice:`)를 제거하거나 훼손한 재배포

---

## 2. 비공식 팬 프로젝트 및 원작 IP 출처 고지

본 프로젝트는 **SHIFT UP 2차 창작 가이드라인**을 존중하며 아래 사항을 명확히 밝힙니다.

- 본 소프트웨어에 표현된 **'도로롱(Doro)'** 캐릭터는 **《승리의 여신: 니케》(GODDESS OF VICTORY: NIKKE, © SHIFT UP Corp.)**의 캐릭터 '도로시(Dorothy)'에서 파생된 커뮤니티 2차 창작 팬 캐릭터입니다.
- 본 프로젝트는 **시프트업(SHIFT UP Corp.)과 무관한 비공식·비영리 팬 제작물**이며, 어떠한 공식 제휴·후원·승인도 받지 않았습니다.
- 본 소프트웨어는 게임 내 공식 이미지, 스프라이트, 3D 모델, 음성, 폰트 등 어떠한 공식 리소스도 **단 1바이트도 추출하거나 포함하지 않았으며**, 100% 순수 수학적 벡터 코드로 직접 구현하였습니다.

---

## 3. 기획 영감 및 클린룸 독자 구현 고지

- 본 프로젝트의 반응형 커서 동반자 콘셉트는 웹 인터랙티브 프로젝트인 [**Cat cursor**](https://cat-cursor-xi.vercel.app/)에서 영감을 얻었습니다.
- 본 저장소의 모든 Rust 소스코드, 도로롱 2.5D 베지어 모핑 모델링, 실시간 도트 양자화기, 물리·타건 상태머신 및 Win32 오버레이 구현은 해당 프로젝트나 서드파티 이식본의 코드·모델링·리소스를 단 1바이트도 복제하거나 차용하지 않고 100% 백지 상태에서 독자 설계·작성된 클린룸 저작물입니다.

---

## English Summary

- **Software Copyright:** Copyright (c) 2026 BBsouS. Licensed strictly under the [PolyForm Noncommercial License 1.0.0](./LICENSE).
- **No Commercial Use or Reskinning for Profit:** Extracting any part of the 2.5D vector morphing renderer, real-time pixel quantizer, physics/input state machine, or Win32 overlay code—including derivative works with swapped characters or skins—for commercial sale, paywalled distribution (Patreon, BOOTH, Steam, etc.), or commercial bundling is strictly prohibited.
- **Unofficial Fan Work & IP Attribution:** The "Doro" character depicted here is a community-derived fan character inspired by Dorothy from *GODDESS OF VICTORY: NIKKE* (© SHIFT UP Corp.). This is an unofficial, non-commercial fan project unaffiliated with SHIFT UP Corp. Zero official game images, audio, or assets are extracted or bundled; all visuals are generated procedurally via pure mathematical vector code.
- **Inspiration & Clean-Room Implementation:** Inspired by the interactive cursor companion concept of [**Cat cursor**](https://cat-cursor-xi.vercel.app/). Zero source code, modeling, binaries, or assets were copied or ported; the entire Rust engine and Doro vector rig were designed and written 100% from scratch.
