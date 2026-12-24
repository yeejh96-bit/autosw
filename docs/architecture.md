# 프로젝트 구조와 출처

autosw는 로컬 my-system의 문서 작성·한글 출력을 분리하고 개인별 인원 실적·지출 관리를 추가한 초기판입니다. 원본 프로젝트를 호출하지 않으며 기존 운영 장부·일정·위키·일지·백업 연결을 포함하지 않습니다.

## 역할

| 구성 | 역할 |
|---|---|
| `AGENTS.md` | autosw를 개발하는 AI의 작업 범위와 검증 기준. Codex는 직접 읽음. Claude Code는 2.1.277부터 직접 읽을 수 있지만, 옛 판을 위해 둔 `CLAUDE.md`(`@AGENTS.md`)가 있어 이 저장소에서는 그것을 거쳐 읽음 |
| `skills/autosw-document/` | 문서 작성·한글 출력 절차와 종류별 지침, 보조 AI에게 나눠 맡기는 기준의 정본 |
| `skills/autosw-ledger/`·`autosw-review/`·`autosw-convert/`·`autosw-setup/` | 장부, 문서 검토, 글 변환, 첫 설정 절차의 정본 |
| `agents/` | Claude Code에 등록되는 읽기 전용 보조 에이전트(자료 읽기, 사실 대조). Codex 등은 `references/delegate.md`의 기준으로 기본 서브에이전트를 씀 |
| `src/main.rs`·`src/workspace.rs`·`src/service.rs` | 명령행, 작업 폴더 경계와 안내 파일, 문서 저장·교체 |
| `src/document_convert.rs`·`src/office_*` | 업무 폴더 안의 HWP·HWPX·DOCX를 평문 Markdown으로 변환. 표는 `office_blocks.rs`가 줄·칸이 있는 표로 배치 |
| `src/ledger.rs` | 인원·지출 검증, v1 로컬 JSON 저장·변경 이력, 기간·프로그램 집계와 문서 원고 |
| `src/hwpx_*`·`src/hangul_*` | HWPX 구조 읽기·생성·양식 작성·대조, 한글 프로그램으로 변환·확인 |
| `runtime/` | 배포용 Windows x64 실행 파일·확인값·의존성 고지 |
| `examples/`·`tests/` | 합성 원고와 재현 시험 |
| `.agents/plugins/marketplace.json`·`plugin.json` | GitHub에서 추가하는 Codex 플러그인 카탈로그와 구성 |
| `.claude-plugin/marketplace.json`·`.claude-plugin/plugin.json` | GitHub에서 추가하는 Claude Code 플러그인 카탈로그와 구성. 같은 `skills/`·`scripts/`·`runtime/`을 사용 |
| `scripts/install.ps1` | 첫 사용 준비 |
| `scripts/check.ps1`·`scripts/stop-check.ps1`·`scripts/git-hooks/`·`.claude/settings.json`·`.github/workflows/` | 개발용 검사(공개 전·Claude Code 끝 검사·push 전·GitHub). 플러그인 설치 사용자의 업무 폴더 설정에는 적용되지 않음 |

문서 작성 판단은 스킬이 담당하고, 파일 보호·입력 일치·허용 경로 같은 조건은 실행 도구도 검사합니다. Codex와 Claude Code는 설치된 같은 스킬을 따라 플러그인의 명령행을 Windows PowerShell에서 직접 실행합니다.

## 분리한 내용

장부는 별도 개인 작업 폴더에서 빈 상태로 시작합니다. `ledger-write`는 운영체제 파일 잠금 안에서 장부를 읽고, 정정·삭제이면 조회 때의 `revision`과 같은지 확인한 뒤 한 요청의 변경 전체를 현재 기록·변경 이력과 함께 하나의 JSON에 원자적으로 저장합니다. 그래서 여러 대화나 보조 AI가 동시에 써도 기록이 사라지지 않습니다. `ledger-undo`는 이력의 이전 값으로 되돌리며, 그 뒤 다시 바뀐 기록은 건드리지 않습니다. 0.2의 `applied` 목록은 읽기 호환을 위해 그대로 둡니다. 집계는 한 번 읽은 자료 버전에서 계산하며 문서 원고에도 조회 조건과 버전을 표시합니다. 저장과 입력 계약의 정본은 [인원·지출 관리](../skills/autosw-ledger/SKILL.md)입니다.

문서 준비·초안·검토·한글 출력 규칙을 범용화했습니다. 문체 기준은 계획·결과·회의·기타 문서로 나누고 기관의 고정 명칭·사업목적·결재선·자료지도 연결을 제거했습니다. 기관 양식과 이전 문서는 사용자가 지정한 작업 폴더에서만 입력받습니다.

마이시스템의 Rust 한글 처리·안전 저장을 재사용했습니다. `hwpx_create.rs`·`hwpx_form.rs`·`hwpx_edit.rs`·`hwpx_document.rs`·`hwpx_structure.rs`·`paths.rs`·`office_text.rs`·`office_blocks.rs` 등은 원본과 같은 내용이며, autosw만의 경계 검사와 파일 교체는 `service.rs`에 둡니다. 0.3.0에서 원본과 같이 그림 미리보기 엔진과 브라우저 연결을 없앴습니다. 저장 전 구조 대조는 실제 한글 확인과 구분합니다.

## 원본 프로젝트와의 관계

물리적으로 다른 프로젝트의 하위 폴더에 둘 수 있지만, 실행과 배포 범위는 autosw 폴더입니다. 부모 프로젝트의 설정·업무 자료·변경 이력을 공개판에 포함하지 않습니다. 부모 프로젝트 안에서 우연히 찾은 의존성에 기대지 않는지는 별도 위치에 설치한 시험으로 확인합니다.

GitHub에서 플러그인과 소스를 배포합니다. 첫 설정은 플러그인에 포함된 실행 파일을 확인하고 별도의 업무 폴더를 준비합니다. 사용자 업무 폴더는 각 명령에 전체 경로로 전달합니다.
