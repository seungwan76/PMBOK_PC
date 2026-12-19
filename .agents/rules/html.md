---
trigger: always_on
---

1. html로 작성된 모든 파일은 Off-line에서도 UI/UX가 깨지지 않고 정상 동작 해야한다.
2. 동일 workspace에 있는 html들은 Interface와 UX 및 UI Style 에 있어서 통일성을 가져야한다. 
3. **한글 깨짐 및 서식(Rich Text) 렌더링 주의:** 한글 텍스트에 취소선 등 스타일을 적용할 때는 유니코드 조합 기호(`\u0336` 등) 사용 시 폰트 깨짐 현상이 발생할 수 있으므로, `textarea` 대신 `contenteditable="true"` 속성의 `div`와 네이티브 HTML 서식(예: `document.execCommand`)을 활용한다.
4. **데이터 렌더링 시 HTML 태그 노출 방지:** `contenteditable`로 작성되어 HTML 태그(`<br>`, `<strike>` 등)가 포함된 데이터를 캘린더 막대바, 칩(Chip), 말풍선(`title`) 등에 표시할 때는 태그가 텍스트로 노출되지 않도록 용도에 맞게 필터링(`innerHTML` 적용 또는 정규식을 이용한 태그 제거)을 거쳐야 한다.
5. **다중 환경 동기화 (WebApp_Node & Ubuntu_Node):** `WebApp_Node`에서 구현되거나 수정된 주요 기능 및 파일(`html`, `server.js` 등)은 요구에 따라 `../Ubuntu_Node` 환경에도 잊지 않고 동일하게 반영(동기화)해야 한다.
6. **미니멀 UX/UI 지향 (Sticky Note 컨셉 활용):** 모달 창 구성 시 우측 상단에 '닫기(X)' 아이콘이 있다면 불필요한 하단 '취소' 버튼은 생략하며, 입력 인터페이스는 일관된 Sticky Note 형태의 UX를 적극 활용한다.
7. **데이터 영속성 보장:** 사용자 입력 데이터(메모 등)는 새로고침이나 재시작 시에도 유지되도록 반드시 `server.js`에 REST API(POST/PUT 등)를 구성하고 로컬 `.json` 파일에 연동하여 저장 및 로딩한다.