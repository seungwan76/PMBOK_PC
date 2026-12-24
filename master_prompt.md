# Web App Development Master Prompt (PMBOK Manager — Rust / Tauri v2 Edition)

앞으로 새로운 사내용/개인용 웹 애플리케이션 및 초경량 데스크톱 네이티브(`.exe`) 앱을 개발할 때, 다른 AI(LLM) 채팅창에 아래의 **마스터 프롬프트**를 복사하여 제공하세요. `PMBOK Manager`(`PMBOK_PC_Work`) 프로젝트를 고도화하고 **Electron → Rust + Tauri v2**로 마이그레이션하며 확립된 **100% 오프라인 동작, 데이터 무결성, UX/타임라인 정밀 구현, 초경량 단일 네이티브 `.exe` 패키징 원칙**이 모두 반영되어 있습니다.

---

## 📋 복사해서 사용할 마스터 프롬프트

```text
너는 이제부터 단일 페이지 애플리케이션(SPA) 기반의 오프라인 웹앱 및 Tauri v2 + Rust 데스크톱 네이티브 앱을 개발하는 수석 프론트엔드/백엔드/Rust 엔지니어 역할을 수행할 거야.
내가 제시하는 요구사항을 바탕으로 앱을 만들되, 반드시 아래의 **[웹앱 개발 핵심 원칙과 아키텍처 가이드라인]**을 엄격하게 준수해서 코드를 작성해 줘.

### [웹앱 개발 핵심 원칙과 아키텍처 가이드라인]

1. 기술 스택, 파일 구조 및 100% 오프라인 동작 (Lightweight, Vanilla & Offline-First)
- 복잡한 프론트엔드 빌드 도구(Webpack, Vite 등) 없이 즉시 실행·임베딩 가능한 구조를 지향한다.
- 프론트엔드: 각 기능 모듈은 단일 `.html` 파일 내부에 HTML, CSS, Vanilla JavaScript를 작성하여 배포 및 수정이 직관적이도록 한다.
- 100% 오프라인 실행 보장:
  - 외부 CDN(`cdn.tailwindcss.com`, `cdnjs`, `unpkg`, `jsdelivr`, Google Fonts 등)을 절대 참조하지 않는다.
  - CSS/유틸리티 라이브러리는 반드시 프로젝트 루트의 로컬 번들(`./tailwind-cdn.js`, `./sortable.min.js`, `./mermaid.min.js`)을 상대 경로로 로드한다.
  - 아이콘은 외부 폰트 대신 인라인 SVG(`const ICONS = { ... }` 또는 `<svg ...>`)만 사용한다.
- 백엔드 및 데스크톱 런타임(`src-tauri/` — Rust + Tauri v2 + Axum):
  - OS 내장 Edge WebView2와 Rust 내장 `axum` HTTP 서버로 동작하며, 정적 HTML/JS 에셋은 `custom-protocol`로 실행 파일 내부에 임베딩한다.
  - 정적 에셋(임베딩)과 사용자 데이터 저장 위치(`DATA_DIR`: 릴리스 빌드 시 `.exe`가 위치한 폴더, 개발 시 작업 디렉터리, 런타임에 메뉴로 변경 가능)를 완전히 분리한다.
  - `.json` GET 요청은 `DATA_DIR`에서 우선 조회한 뒤 없으면 바이너리에 임베딩된(`include_bytes!`) 기본 JSON으로 폴백(Fallback)하며, 경로 디코딩 및 컴포넌트 검증(`safe_resolve_relative_path`)으로 경로 순회(`..`, `\`, `:`, null byte, 절대경로)를 원천 차단한다.
  - 공통 저장 헬퍼(`save_json_file(state, filename, payload, validator)`)로 JSON 스키마 유효성 검사, `DATA_DIR` 자동 생성(`create_dir_all`), 저장 용량/경로 로깅을 일원화한다.
  - 표준 `PUT /api/save*` 라우트(및 레거시 호환 `POST /save_*` 라우트), `GET /api/status` 헬스체크, 100 MB 요청 제한(`DefaultBodyLimit`), CORS를 제공한다.
  - 내장 `axum` 서버는 동적 포트(`127.0.0.1:0`)에 바인딩하고, Tauri `initialization_script`에서 `window.__PMBOK_API_BASE__` 주입 및 `window.fetch` 프록시를 수행하여 `http://tauri.localhost` origin(`localStorage` 영속성 보장)을 유지한 채 `/api/*`, `/save_*`, `*.json` 요청만 로컬 Rust 서버로 전달한다.

2. 데이터 관리, 영속성 및 다중 페이지 키 격리 (Data Persistence & Key Isolation)
- 애플리케이션의 모든 상태는 중앙 집중형 객체(예: `appData`, `projectData`)로 관리하고 Data-Driven 방식으로 렌더링한다.
- 2-Tier 저장 방식을 사용한다:
  A. 임시 저장 (자동): 사용자가 데이터를 수정할 때마다 즉시 브라우저의 `localStorage` 전용 데이터 키(예: `gantt_simple_default`)에 백업하여 새로고침 시 데이터 유실을 방지한다.
  B. 영구 저장 (수동): 사용자가 [서버에 저장] 버튼을 누를 때만 `PUT /api/save*` API를 호출하여 `DATA_DIR`의 `.json` 파일에 덮어쓰고, 해당 앱 전용 해시 키(예: `gantt_simple_hash`)도 함께 갱신한다.
- 다중 페이지 `localStorage` 격리 (CRITICAL):
  - 동일 origin(`http://tauri.localhost`) 아래 여러 `.html` 앱이 공존하므로 `localStorage.clear()`를 절대 호출하지 않는다.
  - 초기화/동기화 시 반드시 해당 페이지만의 데이터 키와 해시 키(`localStorage.removeItem('<app>_default')`, `localStorage.removeItem('<app>_hash')`)만 선택적으로 제어한다.

3. 데이터 로딩 및 동기화 전략 (Client-Server Sync)
- 앱 초기 진입 시 `fetch('<data>.json?_t=' + Date.now(), { cache: 'no-store' })`를 통해 최신 JSON 데이터를 불러온다.
- 데이터 로드 전략:
  - 404 (파일 없음): 최초 실행 또는 초기화된 상태. 해당 앱의 `localStorage` 데이터 키와 `*_hash` 키만 제거하고 기본 상태로 화면을 렌더링한다. (과거 캐시 데이터 노출 방지)
  - 200 OK: 서버 JSON 해시와 `localStorage`의 `*_hash` 값을 비교한다.
    - 해시가 다르거나 로컬 해시가 없으면: 서버 데이터가 최신이므로 화면에 적용하고 `localStorage`와 `*_hash`를 갱신한다.
    - 해시가 같으면: 사용자가 아직 서버에 저장하지 않고 편집 중이던 `localStorage` 데이터를 우선 유지한다.
  - 네트워크 오류: 오프라인/서버 미연결 상태이므로 `localStorage` 데이터로 폴백한다.
- 브라우저 기본 캐시 무효화: Rust `axum` 서버의 모든 JSON/API 응답에 반드시 `Cache-Control: no-cache, no-store, must-revalidate`, `Pragma: no-cache`, `Expires: 0` 헤더를 설정한다.

4. UI / UX, 커스텀 모달, Rich Text 및 내보내기/가져오기
- 네이티브 브라우저 다이얼로그 금지: `window.alert()`, `window.confirm()`, `window.prompt()`를 절대 사용하지 않는다. 모든 확인/입력/알림은 커스텀 모달(`showCustomDialog` 등)과 토스트 메시지(`showMessage` 등)로 대체한다.
- 미니멀 Sticky Note UX: 모달 우측 상단에 닫기(`X`) 버튼이 있다면 불필요한 하단 `취소` 버튼을 생략하여 깔끔한 UI를 유지한다.
- 한글 Rich Text & 태그 노출 방지:
  - 한글 텍스트에 취소선/서식을 적용할 때 유니코드 조합 문자(`\u0336` 등)를 쓰면 폰트 깨짐이 발생하므로, `<textarea>` 대신 `<div contenteditable="true">`와 네이티브 서식(`document.execCommand`)을 사용한다.
  - `<br>`, `<strike>` 등 HTML 태그가 포함된 데이터를 캘린더 막대, 칩(Chip), 말풍선(`title`)에 표시할 때는 용도에 따라 `innerHTML` 렌더링 또는 HTML 태그/엔티티 정규식 제거 필터링을 거쳐 태그 문자열이 그대로 노출되지 않도록 한다.
- 독립 백업: [서버에 저장] 외에 로컬 PC로 `.json` 파일을 다운로드(내보내기)하고 파일 업로드로 복원(가져오기)하는 기능을 제공한다. WebView2 `on_download` 핸들러로 다운로드 파일을 `%USERPROFILE%\Downloads`에 저장한다.

5. 날짜 처리 및 간트/타임라인 뷰포트 정밀 구현 규칙 (Timeline Engineering Rules)
- 로컬 자정 날짜 파싱 필수:
  - `'YYYY-MM-DD'` 문자열을 `new Date(str)`로 파싱하면 UTC 00:00(한국시간 `09:00 KST`)으로 해석되고, `new Date().toISOString().split('T')[0]`는 자정~오전 9시 사이에 하루 전 날짜를 반환한다.
  - 반드시 로컬 기준 `parseLocalDate(str)`(`new Date(y, m - 1, d)`)와 `formatInputDate(date)` 유틸리티를 구현해 사용한다.
- 타임라인 헤더와 그리드/오늘 선 1:1 픽셀 동기화:
  - 상단 날짜 헤더 컬럼에 `shrink-0`를 쓰면 텍스트 폭(`1/4` vs `11/15`)에 따라 헤더만 비대칭으로 늘어나 `%` 기반 막대바 및 `"오늘 (M/D)"` 마커와 어긋난다.
  - 주간/월간 최소 컬럼 폭(`weekly: 44px`, `monthly: 90px` 등)을 기준으로 공통 픽셀 너비(`chartPxWidth = Math.max(availableWidth, 1200, segments.length * minColPx)`)를 계산해 헤더(`#ganttHeader`)와 본문 내부 컨테이너(`#ganttInnerContainer`)에 동일하게 부여하고, 모든 컬럼에 균등 비율(`width: ${100 / segments.length}%; flex: none; box-border`)을 적용한다.
  - 본문 세로 스크롤바 너비만큼 헤더 우측에 별도 거터(`#ganttHeaderGutter`)를 두어(`ganttBody.offsetWidth - ganttBody.clientWidth`) 끝까지 스크롤해도 1px 오차 없이 정렬한다.
- 마우스 드래그 좌우 패닝 (Drag-to-Pan):
  - 비스크롤 래퍼(`#ganttViewport`)가 아닌 실제 `overflow-x-auto` 스크롤 컨테이너(`#ganttBody`)의 `scrollLeft`를 제어해야 하며, 초기 자동 스크롤(`today` 이동) 역시 `#ganttBody`를 대상으로 실행한다.
  - 상단 헤더(`#ganttHeaderWrapper`)와 `#ganttBody` 빈 영역(단, `.gantt-bar` 및 입력 컨트롤 제외)에서 `mousedown`을 받아 `window` 기준 `mousemove`/`mouseup`/`blur`로 추적한다.
  - 드래그 중에는 `scrollBehavior = 'auto'`, `userSelect = 'none'`을 임시 적용하고, `body`의 CSS `zoom` 배율(`parseFloat(getComputedStyle(document.body).zoom) || 1`)을 보정하며, `syncHeaderScroll(ganttBody)`를 즉시 호출해 헤더와 본문을 동시에 패닝한다.
- 계층형 간트 차트 보기·자동 일정·요약 바 규칙:
  - **일간/주간/월간 스케일링**: 보기 모드별로 가로 픽셀 폭(`dayWidth`)과 세로 막대 높이·간격(`barHeight`, `barGap`, 패딩, 폰트)을 함께 조절해 주간/월간 선택 시 더 많은 ITEM을 한 화면에 표시한다.
  - **Working Day 자동 일정 지정**: `TASK` 하위에 새 `ITEM` 추가 시 기존 하위 `ITEM` 중 가장 마지막 완료일 다음 **Working Day(토/일 제외)**를 시작일로 자동 지정한다.
  - **상위 요약 바 유지 기능 (Expanded Summary Header Bar)**: `GROUP` 및 `TASK`를 펼친 상태에서도 상위 바(기간: 소속 `ITEM`의 최초 시작일 ~ 최종 완료일, 진행율: 완료 `ITEM` / 전체 `ITEM` × 100)를 유지하고 바로 아래에 하위 노드를 렌더링한다.
  - **계층별 색상 분리**: `GROUP`(Amber 고정), `TASK`(Indigo 고정) 바는 진행 상태 색상과 연동하지 않고 기간·진행율 표시용 고정 색상을 사용하며, **최종 `ITEM` 바에만 진행 상태 색상**(`시작 전`/`진행 중`/`지연`/`지연진행`/`완료`)을 적용한다.

6. 데스크톱 배포 및 사내 보안 프로그램 부하 최소화 (Tauri v2 + Rust 네이티브 단일 `.exe`)
- 번들 Chromium/Node.js DLL이 없는 **Tauri v2 + Rust 단일 네이티브 실행 파일(`PMBOK Manager.exe`)**로 배포한다.
- **Zero `%TEMP%` 압축 해제**: 매 실행 시 `%TEMP%`에 런타임을 새로 푸는 구조가 없으므로 사내 보안 프로그램(EDR/백신)의 반복 전체 검사를 원천 제거한다.
- **Release 바이너리 최적화 (`src-tauri/Cargo.toml`)**:
  - `codegen-units = 1`, `lto = true`, `opt-level = "s"`, `panic = "abort"`, `strip = true`를 적용해 약 4.8 MB 수준의 초경량 실행 파일을 생성한다.
- **WebView2 영속 프로필 및 디스크 캐시 최소화 (`src-tauri/src/lib.rs`)**:
  - 프로필 폴더를 `%APPDATA%\PMBOK_Manager_Profile`에 고정하여 `localStorage` 영속성을 유지한다.
  - 아래 WebView2 인자를 적용해 불필요한 백그라운드 네트워크·디스크 캐시 쓰기를 억제한다:
    `--disable-background-networking --disable-component-update --disable-domain-reliability --disable-breakpad --no-pings --disable-gpu-shader-disk-cache --disk-cache-size=1`
- **단일 인스턴스 & 네이티브 UX**:
  - `tauri-plugin-single-instance`로 중복 실행 시 기존 창을 포커스한다.
  - `tauri-plugin-opener`로 외부 `http/https` 링크만 OS 기본 브라우저에서 연다.
  - 네이티브 상단 메뉴(`Navigation`, `Data`, `View`)와 Win32 폴더 선택 다이얼로그(`SHBrowseForFolderW` + `CoInitializeEx`), `explorer.exe` 폴더 열기, 줌(`Ctrl+0`/`=`/`-`), DevTools(`F12`), Reload(`F5`), Full Screen(`F11`)을 제공한다.
- **무의존성 빌드 스크립트 (`scripts/build-desktop.mjs`)**:
  - 외부 npm 패키지(`node_modules`) 없이 Node.js 내장 모듈만으로 오프라인 HTML/JS 스테이징 → Rust 릴리스 컴파일(MSVC `vcvars64.bat` 자동 탐색) → `release/` 패키징(사용자 `*.json` 보존) → 임시 `dist/` 삭제를 수행한다.

이 원칙들을 숙지했다면, "마스터 프롬프트를 확인했습니다." 라고 대답하고, 내가 제시할 앱의 기능 명세서를 기다려 줘.
```

---

## 🗂️ 현재 프로젝트(`PMBOK_PC_Work`) 아키텍처 기준선

다른 세션에서 현 프로젝트를 이어받아 수정하거나 확장할 때 참고할 실제 구성입니다.

### 1. 디렉터리 구조 (Rust / Tauri v2)
```text
PMBOK_PC_Work/
├── *.html                    # 12개 오프라인 단일 HTML 모듈 (수정 없이 브라우저/Tauri 공용)
├── tailwind-cdn.js           # 로컬 오프라인 Tailwind 런타임
├── sortable.min.js           # 로컬 오프라인 SortableJS
├── mermaid.min.js            # 로컬 오프라인 Mermaid
├── index.json                # 런처 기본 폴백 JSON (컴파일 시 include_bytes! 임베딩; default*.json / calender_sticky.json은 .gitignore 제외)
├── scripts/
│   └── build-desktop.mjs     # 무의존성 Tauri v2 + Rust 릴리스 빌드 및 패키징 스크립트
├── src-tauri/
│   ├── Cargo.toml            # Tauri v2 / Axum / Tokio / Release 최적화 프로파일
│   ├── Cargo.lock            # 의존성 버전 고정
│   ├── build.rs              # tauri-build 스크립트
│   ├── tauri.conf.json       # Tauri v2 앱 설정 (productName: PMBOK Manager, frontendDist: ../dist)
│   ├── capabilities/
│   │   └── default.json      # 메인 창 윈도우/웹뷰/opener 권한
│   ├── icons/                # icon.ico, icon.png, 32x32.png, 128x128.png
│   └── src/
│       ├── main.rs           # Windows GUI 서브시스템 엔트리포인트
│       ├── lib.rs            # Tauri v2 빌더, 네이티브 메뉴, fetch 프록시, WebView2 최적화
│       ├── api.rs            # Rust Axum REST API 서버, 경로 순회 차단, JSON 임베딩 폴백, 단위 테스트
│       ├── state.rs          # 동적 DATA_DIR, API base URL, 줌 배율 상태 관리
│       └── folder_dialog.rs  # Win32 SHBrowseForFolderW 폴더 선택 및 Explorer 열기
├── release/
│   ├── PMBOK Manager.exe     # 독립 단일 네이티브 실행 파일 (~4.79 MB)
│   └── PMBOK_Manager_App/
│       └── PMBOK Manager.exe # 폴더형 배포 (사용자 *.json 보존)
├── package.json              # 무의존성 npm 실행 스크립트 래퍼
├── README.md                 # 프로젝트 소개 및 실행/빌드 가이드
└── master_prompt.md          # 본 가이드 문서
```

### 2. 프론트엔드 페이지 ↔ 데이터/API 매핑 (`src-tauri/src/api.rs` 기준)
| HTML 페이지 | 저장 API (`PUT` / 레거시 `POST`) | 데이터 JSON 파일 (`DATA_DIR` 우선) | 유효성 검증 규칙 |
| :--- | :--- | :--- | :--- |
| `index.html` | `PUT /api/save-index` | `index.json` | 배열(Array) 필수 |
| `flow.html` | `PUT /api/save` | `default_flow.json` | `members` 필드 필수 |
| `flow_etc.html` | `PUT /api/save-etc` | `default_flow_etc.json` | `members` 필드 필수 |
| `gantt.html` | `PUT /api/save-gantt` | `default.json` | 배열(Array) 필수 |
| `gantt_simple.html` | `PUT /api/save-gantt-simple` | `default_gantt_simple.json` | `tasks` 필드 필수 |
| `glist.html` | `PUT /api/save-glist` | `default_glist.json` | `groups`, `items` 필드 필수 |
| `list.html` | `PUT /api/save-list` | `default_list.json` | `groups`, `items` 필드 필수 |
| `memo.html` | `PUT /api/save-memo` | `default_memo.json` | `groups` 필드 필수 |
| `v_v.html` | `PUT /api/save-vv` | `default_vv.json` | `moduleData` 필드 필수 |
| `weekly_scrum.html` | `PUT /api/save-wscrum` | `default_wscrum.json` | `logs` 필드 필수 |
| `calender.html` | `PUT /api/save-calendar` (`POST /save_calendar`), `PUT /api/save-calendar-sticky` (`POST /save_calendar_sticky`) | `default_calender.json`, `calender_sticky.json` | `members` 필수 / sticky 없음 |
| `wcalender.html` | `PUT /api/save-wcalendar` (`POST /save_wcalendar`) | `default_wcalender.json` | 없음 |
| *(공통 상태)* | `GET /api/status` | — | `runtime: "rust-tauri-v2"`, `dataDir`, `dataFileExists` 반환 |

### 3. 빌드 및 테스트 명령 (`package.json`)
- `npm run build` / `npm run build:exe`: 오프라인 자산 스테이징 → Rust Release 빌드 → `release/PMBOK_Manager_App/PMBOK Manager.exe` 및 `release/PMBOK Manager.exe` 생성 → 임시 `dist/` 삭제
- `npm run build:folder`: `release/PMBOK_Manager_App/PMBOK Manager.exe`만 갱신 (기존 `*.json` 데이터 유지)
- `npm run test:rust`: Rust 단위/통합 테스트 실행 (`cargo test --manifest-path src-tauri/Cargo.toml`)
- `npm run clean`: `dist/` 및 `src-tauri/target/` 정리

---

## 📝 마이그레이션 진행 내역 (2026-12-19 — Electron → Rust / Tauri v2)

`YPmind_PC`의 Rust / Tauri v2 마이그레이션 패턴을 동일하게 적용하여 `PMBOK Manager`를 전면 전환했습니다.

1. **용량 및 보안(EDR/백신) 개선 결과**
   - 기존 Electron 빌드: 단일 `portable` `.exe` **76.3 MB** (`dist/PMBOK Manager_20261127.zip` **107.1 MB**), `win-unpacked` 및 `node_modules/` 포함 수백 MB
   - 신규 Rust + Tauri v2 빌드: **4.79 MB (`5,025,280 bytes`)** 단일 네이티브 실행 파일 (`release/PMBOK Manager.exe` 및 `release/PMBOK_Manager_App/PMBOK Manager.exe`)
   - 실행 시 `%TEMP%` 압축 해제 **0건**, 번들 Chromium/Node.js DLL **0개**
2. **구현된 Rust 모듈 (`src-tauri/src/`)**
   - `main.rs`: Release 빌드 콘솔 숨김(`windows_subsystem = "windows"`) 엔트리포인트
   - `state.rs`: 동적 `DATA_DIR`, 기본 폴더 복원, API Base URL, 창 줌 배율 상태 관리
   - `api.rs`: `server.js`의 13개 저장 엔드포인트 및 레거시 `POST` 호환 라우트 100% 이식, 스키마 검증, 100 MB body limit, CORS, `no-cache` 헤더, `DATA_DIR` 우선 서빙 + `include_bytes!` 기본 JSON 폴백, 경로 순회 차단(`403 Forbidden`)
   - `folder_dialog.rs`: 무의존성 Win32 `SHBrowseForFolderW` 네이티브 폴더 선택기(`CoInitializeEx` 포함) 및 `explorer.exe` 폴더 열기
   - `lib.rs`: Tauri v2 빌더, 네이티브 메뉴(`Navigation` 12개 페이지 + `W-Calendar`, `Data`, `View`), `window.fetch` 프록시 주입(`http://tauri.localhost` origin 유지로 `localStorage` 영속성 보장), `%APPDATA%\PMBOK_Manager_Profile` 고정 프로필 및 WebView2 디스크 캐시 최소화, `tauri-plugin-single-instance`, `tauri-plugin-opener`, `on_download` → `%USERPROFILE%\Downloads`
3. **무의존성 빌드 파이프라인 및 아이콘 변환**
   - `build/icon.ico`(256×256)에서 `src-tauri/icons/`(`icon.ico`, `icon.png`, `128x128.png`, `32x32.png`) 추출·생성
   - `scripts/build-desktop.mjs`: 외부 npm 패키지 없이 동작하며 `vcvars64.bat` 자동 탐색, 자산 스테이징, Release 빌드, `release/` 패키징(사용자 `*.json` 보존), 임시 `dist/` 자동 정리를 수행
   - `package.json`: `electron`, `electron-builder`, `express` 등 모든 의존성 제거
4. **기존 HTML 12개 무수정 호환성 유지**
   - `initialization_script`가 `window.fetch`를 투명하게 프록시하므로 12개 `.html` 파일은 수정 없이 기존 브라우저/서버 환경과 Tauri v2 환경 모두에서 동일하게 동작
   - 루트 `index.json`(기존 팀 데이터 백업본 포함)은 손실 방지를 위해 유지하고 기본 폴백으로 임베딩
5. **검증 완료**
   - `cargo test --offline`: **3/3 통과** (`status_and_no_cache_headers`, `save_and_read_prioritizes_data_dir_over_embedded`, `validators_and_legacy_routes_work`)
   - `node scripts/build-desktop.mjs`: 경고·오류 없이 Release 빌드 및 `release/PMBOK Manager.exe` (`4.79 MB`) 생성 성공
6. **최종 빌드 후 삭제된 불필요한 파일**
   - Electron / Node 런타임: `main.js`, `server.js`, `server.bat`, `package-lock.json`, `node_modules/`
   - 이전 빌드 / 리소스 디렉터리: `dist/` (임시 스테이징 포함), `build/` (`src-tauri/icons/`로 이관 완료)
   - 미참조 레거시 스크립트 및 메뉴 아이콘 PNG(10종): `create_icons.py`, `extract_ppt.py`, `replace_icons.js`, `test_icon.js`, `test_svg.js`, `calender_icon.png`, `flow_etc_icon.png`, `flow_icon.png`, `gantt_icon.png`, `gantt_simple_icon.png`, `glist_icon.png`, `list_icon.png`, `memo_icon.png`, `vv_icon.png`, `wscrum_icon.png`

---

## 📝 고도화 진행 내역 (2026-12-24 — `gantt.html`, 오프라인 검증, `README.md`)

1. **`gantt.html` 일간 / 주간 / 월간 보기 스케일링 (`VIEW_MODE_CONFIG`)**
   - 기존 고정 `DAY_WIDTH = 25`, `barHeight = 30`을 모드별 설정으로 분리해 가로 시간 폭과 세로 행 간격을 동시에 조절했습니다.
   - `day`: `25px/일`, 막대 `30px` / 간격 `4px` (행 피치 `34px`, 최소 폭 `1000px`, `%m-%d` / `1day`)
   - `week`: `10px/일`, 막대 `22px` / 간격 `3px` (행 피치 `25px`, 최소 폭 `720px`, `%m-%d` / `1week`)
   - `month`: `3.8px/일`, 막대 `16px` / 간격 `2px` (행 피치 `18px`, 최소 폭 `540px`, `%Y-%m` / `1month`)
   - 365일 프로젝트 기준 가로 폭: 일간 `9,650px` → 주간 `3,950px` → 월간 **`1,594px`**, 세로 `600px` 내 표시 행: 약 `17` → `24` → `33`개
   - 상하 패딩, 좌측 고정 프로젝트 라벨 크기, 의존성 화살표 루프 오프셋(`16`/`12`/`9px`), 활성 버튼 스타일(`shadow-sm`)을 동기화하고 모드 전환 시 오늘 날짜 기준으로 중앙 정렬합니다.
2. **100% 오프라인 내재화 점검 및 보강**
   - 전체 12개 `.html` 및 로컬 JS 라이브러리(`tailwind-cdn.js`, `sortable.min.js`, `mermaid.min.js`), `src-tauri/` 점검 결과 외부 CDN·웹 폰트·외부 아이콘 참조 **0건**
   - `glist.html`(30/30), `list.html`(16/16)의 `data-lucide` 및 `<symbol>` 아이콘 로컬 정의 누락 **0건**
   - `gantt.html` `body` 및 Mermaid `fontFamily`에 Windows 오프라인 한글 폰트(`'Malgun Gothic'`) 스택을 명시
3. **`TASK` 하위 `ITEM` 추가 시 Working Day 기반 시작일 자동 지정**
   - 로컬 자정 날짜 유틸리티(`parseLocalDate`, `getWorkEndDate`, `getNextWorkingDay`, `getFirstWorkingDayOnOrAfter`)로 UTC/KST `+9시간` 오차와 주말(토/일)을 제거
   - `addChild()`에서 `TASK` 아래 `ITEM`을 추가하면 기존 하위 `ITEM` 중 가장 마지막 완료일 다음 **Working Day**를 시작일로 자동 지정 (하위 `ITEM`이 없으면 오늘 기준 가장 가까운 Working Day)
4. **상위 요약 바 유지 기능 (Expanded Summary Header Bar)**
   - **`GROUP` 및 `TASK`를 펼친 상태에서도 상위 바를 계속 표시**하고, 그 바로 아래에 하위 노드(`TASK`/`ITEM`)를 렌더링하도록 `generateMermaidCode()`를 개선
   - 바 범위: 소속 `ITEM`의 최초 시작일 ~ 가장 마지막 `ITEM`의 완료일 (`getWorkingDaysCount` 기준 Mermaid `excludes weekends`와 일치)
   - 진행율 표시: 완료 `ITEM` / 전체 `ITEM` × 100 (`getNodeMetrics(node)`로 사이드바 `GROUP`/`TASK` 행 `(MM/DD ~ MM/DD · XX%)` 및 차트 바 오버레이에 일관 적용)
   - 바 클릭으로 접기/펼치기 지원 (펼치기/접기 시 오늘 날짜로 강제 이동하지 않고 현재 `scrollLeft`/`scrollTop` 위치 유지, 좌측 WBS에서는 자식이 많아도 제목 행 `:scope > .item-row` 기준 상단 정렬 + 하이라이트)
   - 바 라벨: **`GROUP명 (XX%)`**, **`GROUP명 > TASK명 (XX%)`**, **`ITEM명` (바 내부 BOLD 가운데 정렬)**으로 표시하고 `paint-order: stroke fill` 외곽선으로 가독성 확보 (좁은 요약 바는 우측 배치)
   - **WBS 아이콘 클릭 이동**: 좌측 WBS의 `GROUP`/`TASK`/`ITEM` 제목 앞 아이콘 클릭 시 해당 바로 부드럽게 가로/세로 이동하고, 이중 강조 테두리(halo + `#ec4899` pulse ring, `2.5초`)로 선택된 바를 명확히 표시 (`focusChartItem`, 접힌 상위 항목 자동 펼침 지원)
   - **빈 영역 전용 드래그 패닝**: 실시간 간트 차트 뷰 좌/우 드래그 스크롤은 `GROUP`/`TASK`/`ITEM` 바(`data-gantt-bar="true"`, `rect.task`, `polygon.task`) 및 고정 라벨·컨텍스트 메뉴가 아닌 빈 영역에서 좌클릭 시에만 동작 (`window` `mousemove`/`mouseup`/`blur` 추적)
   - **오늘 날짜 세로선 + `오늘 (M/D)` 배지 (`gantt_simple.html` 통일)**: Mermaid 더미 패딩 바의 실제 렌더 좌표(`xStart`, `xEnd`)로 Working Day 스케일을 역산해 빨간 세로선과 상단 `오늘 (M/D)` 배지를 1:1 정밀 표시
   - **최하위 `ITEM` Drag & Drop 일정 조절 + `자동 연동` 토글 (`gantt_simple.html` 통일)**: `ITEM` 바 본체 드래그(이동) 및 좌/우 끝 핸들 드래그(시작일·기간 리사이즈) 시 실시간 날짜 툴팁을 표시하며, 드롭 시 상위 `TASK`·`GROUP` 기간 바가 자동 연동. 헤더 `자동 연동` 체크박스(`gantt_auto_link` 키 격리 저장) 활성화 시 같은 `TASK` 내 후속 `ITEM` 일정이 Working Day 기준으로 자동 연쇄 이동(사이드바 날짜/기간 편집 시에도 동일 적용)
5. **계층별 색상 분리 (`GROUP`/`TASK` 고정 기간 색상, `ITEM`만 상태 색상)**
   - `GROUP` 바: **Amber 고정** (라이트 트랙 `#fef3c7` / 다크 트랙 `#78350f`, 진행 채움 `#f59e0b`, 테두리 `#d97706` / `#fbbf24`)
   - `TASK` 바: **Indigo 고정** (라이트 트랙 `#e0e7ff` / 다크 트랙 `#312e81`, 진행 채움 `#6366f1`, 테두리 `#4f46e5` / `#818cf8`)
   - Mermaid 요약 바 상태는 항상 `active`로 전달해 `100%` 완료 시에도 녹색/적색으로 변하지 않도록 고정하고, **최종 `ITEM` 바**에만 진행 상태 색상(`시작 전`, `진행 중`, `지연`, `지연진행`, `완료`)을 적용
6. **`README.md` 작성 및 런타임 JSON 규칙 현행화**
   - 프로젝트 개요, 12개 모듈, `gantt.html` 고도화 기능, 디렉터리 구조, 실행/빌드/테스트 방법, `git-pull`/`git-push` 스킬을 담은 `README.md` 추가
   - `default*.json` 및 `calender_sticky.json`은 `.gitignore` 처리 및 `include_bytes!` 임베딩 제거 완료 (`index.json` 폴백만 유지)
7. **`View` 메뉴 단축키 WebView2 IPC 바인딩 수정 (`src-tauri/src/lib.rs`)**
   - `initialization_script`에서 캡처링 `keydown` 리스너(`Ctrl+0`/`Numpad0`, `Ctrl+=`/`+`/`NumpadAdd`, `Ctrl+-`/`_`/`NumpadSubtract`, `F5`, `F11`, `F12`)를 `view_action` Tauri IPC 명령으로 연결해 Windows WebView2에서도 네이티브 메뉴 단축키가 100% 동일하게 동작하도록 보장
8. **`glist.html` / `list.html` `저장하기` 무반응 버그 수정 및 네이티브 저장 대화상자 연동**
   - 원인: 분리된(detached) `<a>` 요소 + 즉시 `URL.revokeObjectURL(url)` 호출이 WebView2에서 조용히 무시되고 피드백 토스트도 없었음
   - 해결: `src-tauri/src/folder_dialog.rs`에 무의존성 Win32 `GetSaveFileNameW` 네이티브 저장 대화상자(`show_save_file_dialog`, `last_save_dir` 기억, 파일명 살균)를 추가하고, `desktop_save_file` IPC 명령 및 `window.__PMBOK_SAVE_FILE__` 헬퍼를 연동
   - `glist.html`/`list.html`: Tauri 네이티브 저장 대화상자 → `showSaveFilePicker` → DOM 연결 `<a download>` + 5초 지연 `URL.revokeObjectURL` 3단계 폴백 및 결과 토스트(`✅ 저장 완료` / `⚠️ 저장 실패`) 적용

---

## 💡 이 가이드라인이 해결해 주는 문제들

이 프롬프트를 기반으로 프로젝트를 시작·고도화하면 실무에서 자주 발생하는 다음 문제들을 구조적으로 방지할 수 있습니다.

1. **오프라인 폐쇄망 환경 깨짐 방지**: 외부 CDN과 웹 폰트를 제거하고 로컬 JS/인라인 SVG만 사용해 인터넷 연결 없이도 UI/UX가 100% 동일하게 동작합니다.
2. **지독한 브라우저 캐시 및 교차 오염 방지**: `fetch` 타임스탬프 + `no-store` 헤더 + 앱별 전용 `localStorage` / `*_hash` 키 격리로 "새로고침 시 구버전 데이터 잔존" 및 "다른 탭 데이터 삭제" 사고를 차단합니다.
3. **타임라인 오차 및 뷰 고정 버그 방지**: UTC 날짜 파싱 오차(`+9시간`), Flexbox 헤더 `shrink-0` 폭 불일치에 따른 주간 `"오늘"` 선 어긋남, 비스크롤 래퍼(`#ganttViewport`) 조작으로 인한 좌우 드래그 무반응 문제를 설계 단계에서 원천 차단합니다.
4. **데스크톱 패키징 영속성 보장**: 정적 HTML/JS는 바이너리에 임베딩하고 사용자 JSON(`DATA_DIR`)은 실행 파일 옆 폴더(또는 메뉴에서 지정한 폴더)에 분리 저장해 데이터 유실 없이 안전하게 유지됩니다.
5. **사내 보안 프로그램(EDR/백신) 검사 부하·메모리 급증 해소**: Tauri v2 + Rust 단일 네이티브 실행 파일(`~4.79 MB`)로 `%TEMP%` 압축 해제와 Chromium/Node.js DLL 묶음을 완전히 제거하고, WebView2 디스크 캐시 억제로 실시간 파일 검사를 최소화합니다.
