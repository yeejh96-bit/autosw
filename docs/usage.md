# 명령행 사용법

AI가 설치된 플러그인의 `scripts/autosw.ps1`을 전체 경로로 호출합니다. 아래 예시는 설치 폴더에서 실행하는 모양입니다. 업무 폴더는 `--workspace`에 전체 경로로 주고, 나머지 경로는 그 안의 상대 경로로 씁니다. 성공하면 JSON을 출력하고, 실패하면 이유를 알리고 0이 아닌 값으로 끝납니다.

| 명령 | 하는 일 |
|---|---|
| `init`, `doctor` | 업무 폴더 준비, 설치 상태 진단 |
| `list`, `read`, `write-draft` | 업무 폴더의 파일 목록, 글 읽기, `drafts/`에 새 원고 저장 |
| `convert` | HWP·HWPX·DOCX를 글로 변환 |
| `inspect` | HWPX의 문단·표·칸 구조 읽기 |
| `create` | 원고로 새 HWPX 만들기 |
| `fill` | 기존 HWPX 양식 채우기 |
| `check-hangul` | 한글로 열기·저장·재열기·PDF 출력, HWP 변환 |
| `ledger-query`, `ledger-write`, `ledger-undo`, `ledger-history`, `ledger-report` | 인원·지출 장부 |

## 글로 변환

```powershell
./scripts/autosw.ps1 convert --workspace "D:\autosw-work" --input "templates" --output "drafts/변환"
```

결과 이름과 실패 처리는 [글 변환 스킬](../skills/autosw-convert/SKILL.md)에 있습니다.

## 새 HWPX 만들기

```powershell
./scripts/autosw.ps1 create --workspace "D:\autosw-work" --input "drafts/원고.md" --output "outputs/결과.hwpx"
```

원고는 UTF-8 Markdown 또는 JSON입니다. 기본은 A4, 여백 20mm, 굴림 11pt, 줄 간격 160%입니다.

- Markdown: `#`~`###` 제목, 일반 문단, `-`·`+` 한 단계 목록, 파이프 표(구분행은 `---`), `---`·`***` 쪽 나눔을 지원합니다. 강조·코드·링크·이미지·HTML·중첩 목록은 거부됩니다. 기호를 그대로 써야 하면 JSON을 씁니다.
- JSON: `schemaVersion: 1`, `title`, `blocks`. 선택 설정은 `page`의 `widthMm`·`heightMm`·`marginsMm`(left/right/top/bottom)과 `style`의 `font`·`fontSize`·`lineSpacing`입니다.

| 블록 `type` | 필드 |
|---|---|
| `paragraph` | `text`, 선택 `align`(left/center/right) |
| `heading` | `text`, `level`(1~3), 선택 `align` |
| `list` | 문자열 배열 `items` |
| `table` | 직사각형 문자열 배열 `rows`, 선택 `columnWidths`(비율), `header`(기본 true) |
| `pageBreak` | 없음. 처음·마지막·연속 사용은 거부 |

## 기존 양식 채우기

```powershell
./scripts/autosw.ps1 inspect --workspace "D:\autosw-work" --input "templates/양식.hwpx"
./scripts/autosw.ps1 fill --workspace "D:\autosw-work" --input "templates/양식.hwpx" --request "drafts/입력.json" --output "outputs/결과.hwpx"
```

입력 JSON은 [명세](../skills/autosw-document/references/form-input.md)를 따릅니다.

## 같은 문서 고치기

`create`와 `fill`은 `outputs/`에만 저장하고 기존 파일을 덮어쓰지 않습니다. 같은 문서를 고칠 때만 방금 `inspect`로 읽은 `sourceSha256`을 `--expected`로 줍니다. 파일이 그 뒤에 바뀌었으면 멈춥니다.

```powershell
./scripts/autosw.ps1 fill --workspace "D:\autosw-work" --input "outputs/결과.hwpx" --request "drafts/수정.json" --output "outputs/결과.hwpx" --expected <sourceSha256>
```

## 한글로 확인·변환

```powershell
./scripts/autosw.ps1 check-hangul --workspace "D:\autosw-work" --input "templates/양식.hwp" --output "drafts/양식.hwpx" --pdf "previews/양식.pdf"
./scripts/autosw.ps1 check-hangul --workspace "D:\autosw-work" --input "outputs/결과.hwpx" --format HWP --output "outputs/결과.hwp" --verification "previews/대조용.hwpx" --pdf "previews/결과.pdf"
```

기존 파일은 덮어쓰지 않습니다. `awaiting-visual-review`는 한글 변환과 PDF 출력까지 된 상태이며 PDF 확인은 남아 있습니다. `contentCheck`가 `passed`이면 본문과 표 구조가 입력과 같습니다. HWP 입력은 자동 대조할 수 없어 `hwp-source-needs-review`로 표시됩니다.

## 인원 실적·지출

```powershell
./scripts/autosw.ps1 ledger-query --workspace "D:\autosw-work" --program <프로그램명> --from <시작일> --to <종료일>
./scripts/autosw.ps1 ledger-write --workspace "D:\autosw-work" --input "drafts/장부입력.json"
./scripts/autosw.ps1 ledger-undo --workspace "D:\autosw-work" --revision <번호>
```

입력 형식과 실행 조건은 [장부 스킬](../skills/autosw-ledger/SKILL.md)에 있습니다.

## 0.2에서 바뀐 명령

| 0.2 | 0.3 |
|---|---|
| `preview` → `apply` → `verify` | `create` 또는 `fill` 한 번 |
| `publish` | `create`·`fill`의 `--expected`, HWP는 `check-hangul`이 바로 저장 |
| `ledger-preview` → `ledger-apply` | `ledger-write` 한 번, 되돌리기는 `ledger-undo` |
| `render`, `guide` | 없앰. 한글에서 직접 열어 확인하고, 지침은 스킬 파일을 읽음 |
