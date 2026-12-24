# PMBOK Manager

**PMBOK Manager**는 사내 폐쇄망 및 오프라인 환경에서도 동일하게 동작하도록 설계된 **Rust + Tauri v2 기반 초경량 프로젝트 관리 데스크톱 툴킷**입니다.

기존 Electron 기반 앱(`76.3 MB` / `node_modules/` 포함 수백 MB)을 **Tauri v2 + Rust**로 마이그레이션하여 **약 `4.79 MB` 단일 네이티브 실행 파일**로 경량화했으며, OS 내장 Edge WebView2와 내장 `axum` 로컬 서버를 통해 실행 시 `%TEMP%` 압축 해제 없이 빠르게 동작합니다.

---

## 주요 특징

- **100% 오프라인 동작**: 외부 CDN, 웹 폰트, 외부 아이콘 팩을 전혀 참조하지 않습니다. 모든 HTML, JS 라이브러리(`tailwind-cdn.js`, `sortable.min.js`, `mermaid.min.js`), 인라인 SVG 아이콘이 실행 파일 내부에 내재화되어 있습니다.
- **초경량·보안 친화적 배포**: 번들 Chromium/Node.js DLL 없이 약 `4.79 MB` 단일 Windows `.exe`로 배포되어 사내 보안 프로그램(EDR/백신)의 반복 검사 부하를 최소화합니다.
- **데이터 무결성 및 영속성**:
  - 정적 에셋(실행 파일 내 임베딩)과 사용자 데이터(`DATA_DIR`, 실행 파일 위치 또는 메뉴로 지정한 폴더)를 분리 관리합니다.
  - 브라우저 `localStorage` 자동 임시 저장 + `[서버에 저장]` 수동 JSON 영구 저장(2-Tier) 및 앱별 `localStorage` 키 격리를 적용했습니다.
  - `http://tauri.localhost` origin + `%APPDATA%\PMBOK_Manager_Profile` 고정 프로필을 유지하고, `initialization_script`가 `/api/*`, `/save_*`, `*.json` 요청만 내장 Rust `axum` 서버(`127.0.0.1:0`)로 프록시합니다.
- **다중 환경 호환**: 12개 단일 `.html` 파일은 프레임워크/빌드 의존성 없이 Tauri v2 데스크톱 앱과 일반 웹 서버 환경 모두에서 동일하게 동작합니다.

---

## 포함 모듈 (12개 페이지)

| 페이지 | 설명 | 저장 JSON (`DATA_DIR`) |
| :--- | :--- | :--- |
| `index.html` | 애플리케이션 런처 (드래그 정렬 지원) | `index.json` |
| `gantt.html` | WBS 트리 기반 Mermaid 간트 차트 (의존성 화살표, 상태 관리, 이미지 내보내기) | `default.json` |
| `gantt_simple.html` | 타임라인 드래그 패닝 기반 심플 간트 차트 | `default_gantt_simple.json` |
| `flow.html` | 주간 업무 플로우 보드 | `default_flow.json` |
| `flow_etc.html` | 보조/기타 업무 플로우 보드 | `default_flow_etc.json` |
| `calender.html` | 월간 캘린더 및 스티키 메모 | `default_calender.json`, `calender_sticky.json` |
| `wcalender.html` | 주간/월간 확장 캘린더 | `default_wcalender.json` |
| `glist.html` | 그룹형 리스트 통합 편집기 (Rich Text, 이미지 첨부, PDF 출력) | `default_glist.json` |
| `list.html` | 탭 기반 리스트 편집기 (Rich Text, 이미지 첨부) | `default_list.json` |
| `memo.html` | 멀티 그룹 메모 허브 (이미지 라이트박스, 단독 HTML 내보내기) | `default_memo.json` |
| `v_v.html` | V&V 신뢰성 시험 현황 추적 및 리포트 | `default_vv.json` |
| `weekly_scrum.html` | 주간 스크럼 로그 관리 및 HTML 리포트 병합 | `default_wscrum.json` |

---

## `gantt.html` 주요 고도화 기능 (2026-12-24)

1. **일간 / 주간 / 월간 보기 스케일링 (`VIEW_MODE_CONFIG`)**
   - 보기 모드에 따라 가로 시간 폭과 세로 막대 높이·간격을 함께 조절해 주간/월간 모드에서 더 많은 ITEM을 한 화면에 표시합니다.
   - 일간(`day`): `25px/일`, 막대 `30px` / 간격 `4px` (행 피치 `34px`)
   - 주간(`week`): `10px/일`, 막대 `22px` / 간격 `3px` (행 피치 `25px`)
   - 월간(`month`): `3.8px/일`, 막대 `16px` / 간격 `2px` (행 피치 `18px`)
2. **Working Day 기준 `ITEM` 시작일 자동 지정**
   - `TASK` 하위에 새 `ITEM`을 추가하면 기존 하위 `ITEM` 중 가장 늦은 완료일 다음 **Working Day(토/일 제외)**를 시작일로 자동 설정합니다.
   - 로컬 자정 날짜 파싱(`parseLocalDate`)을 사용해 UTC/KST 시간대 오차를 방지합니다.
3. **상위 요약 바 유지 기능 (Expanded Summary Header Bar)**
   - `GROUP` 및 `TASK`를 펼친 상태에서도 상위 바(기간: 소속 `ITEM`의 최초 시작일 ~ 최종 완료일, 진행율: 완료 `ITEM` / 전체 `ITEM` × 100)를 유지하고, 바로 아래에 하위 노드를 렌더링합니다.
   - 바 클릭으로 접기/펼치기가 가능하며, 좁은 주간/월간 바에서는 라벨을 우측 바깥에 표시합니다.
4. **계층별 색상 분리 원칙**
   - `GROUP`(**Amber** 고정)과 `TASK`(**Indigo** 고정) 바는 진행 상태와 연동하지 않고 기간·진행율 표시용 고정 색상을 사용합니다.
   - **최종 `ITEM` 바**에만 진행 상태 색상(`시작 전`, `진행 중`, `지연`, `지연진행`, `완료`)이 적용됩니다.
5. **오프라인 시스템 폰트 보강**
   - Windows 오프라인 한글 렌더링 일관성을 위해 `gantt.html` 및 Mermaid 설정에 `'Malgun Gothic'` 시스템 폰트 스택을 명시했습니다.

---

## 디렉터리 구조

```text
PMBOK_PC_Work/
├── *.html                    # 12개 오프라인 단일 HTML 모듈
├── tailwind-cdn.js           # 로컬 오프라인 Tailwind 런타임
├── sortable.min.js           # 로컬 오프라인 SortableJS
├── mermaid.min.js            # 로컬 오프라인 Mermaid
├── index.json                # 런처 기본 폴백 JSON
├── scripts/
│   └── build-desktop.mjs     # 무의존성 Tauri v2 + Rust 빌드/패키징 스크립트
├── src-tauri/
│   ├── Cargo.toml / Cargo.lock
│   ├── build.rs
│   ├── tauri.conf.json
│   ├── capabilities/default.json
│   ├── icons/                # 앱 아이콘 (ico / png)
│   └── src/
│       ├── main.rs           # Windows GUI 엔트리포인트
│       ├── lib.rs            # Tauri v2 셸, 네이티브 메뉴, fetch 프록시, WebView2 최적화
│       ├── api.rs            # Rust Axum REST API 서버 & 경로 순회 차단 & 단위 테스트
│       ├── state.rs          # 동적 DATA_DIR / API URL / 줌 상태 관리
│       └── folder_dialog.rs  # Win32 폴더 선택기 및 Explorer 열기
├── release/
│   ├── PMBOK Manager.exe     # 독립 단일 네이티브 실행 파일 (~4.79 MB)
│   └── PMBOK_Manager_App/
│       └── PMBOK Manager.exe # 사용자 *.json 보존형 폴더 배포
├── .agents/
│   ├── rules/html.md         # HTML/UX 개발 규칙
│   └── skills/
│       ├── git-pull/SKILL.md # git-pull 워크플로우
│       └── git-push/SKILL.md # git-push 워크플로우
├── package.json              # 무의존성 npm 스크립트 래퍼
├── master_prompt.md          # 아키텍처 원칙 및 고도화 이력 가이드
└── README.md
```

---

## 실행, 빌드 및 테스트

### 바로 실행
- `release/PMBOK Manager.exe` 또는 `release/PMBOK_Manager_App/PMBOK Manager.exe`를 실행합니다.
- 상단 네이티브 메뉴:
  - **Navigation**: `Home` 및 11개 기능 모듈 즉시 이동
  - **Data**: `Open Data Folder`, `Change Data Folder...`, `Reset to Default Folder`
  - **View**: `Reload` (`F5`), `Toggle DevTools` (`F12`), `Actual Size` (`Ctrl+0`), `Zoom In` (`Ctrl+=`), `Zoom Out` (`Ctrl+-`), `Toggle Full Screen` (`F11`)

### 빌드 및 테스트 명령
```bash
# 전체 Release 빌드 (release/PMBOK Manager.exe + release/PMBOK_Manager_App/)
npm run build

# 폴더형 실행 파일만 갱신 (기존 *.json 유지)
npm run build:folder

# Rust 백엔드 단위/통합 테스트
npm run test:rust

# 임시 dist/ 및 src-tauri/target/ 빌드 캐시 정리
npm run clean
```

> **빌드 환경**: Rust (`cargo` / `rustc` MSVC 툴체인), Node.js(내장 모듈만 사용, `npm install` 불필요), Visual Studio 2022 C++ Build Tools (`scripts/build-desktop.mjs`가 `vcvars64.bat`을 자동 탐색합니다).

---

## 데이터 파일 및 Git 동기화

- 런타임 사용자 데이터(`default*.json`, `calender_sticky.json`)는 `.gitignore`로 Git 추적에서 제외되어 저장소에 커밋·푸시되지 않습니다.
- 워크스페이스 스킬을 통해 Antigravity 채팅에서 다음 명령어를 사용할 수 있습니다:
  - `git-pull`: `https://github.com/seungwan76/PMBOK_PC.git` (`origin main`) 최신 변경 동기화
  - `git-push`: 변경 사항 검증, 커밋 및 `origin main` 반영

상세한 설계 원칙과 변경 이력은 [master_prompt.md](./master_prompt.md)를 참고하세요.
