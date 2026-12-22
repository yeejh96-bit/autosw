# autosw

Windows용 Codex·Claude Code 겸용 플러그인입니다. 사회복지 문서의 초안·검토·한글파일 작성, HWP·HWPX·DOCX의 글 변환과 개인 인원 실적·지출 관리를 지원합니다. 소스와 설치용 카탈로그는 [GitHub](https://github.com/yeejh96-bit/autosw)에서 제공합니다.

## 빠른 설치

같은 GitHub 저장소를 Codex와 Claude Code 모두에서 설치할 수 있습니다. 사용하는 AI 도구의 절차 하나만 따르면 됩니다. 업무 폴더는 두 도구가 함께 쓸 수 있습니다.

### Claude Code에서 설치

Windows x64에서 Claude Code(데스크톱 앱 또는 명령줄)와 Git이 필요합니다. Claude Code 대화창에 아래 두 줄을 한 줄씩 입력합니다.

```text
/plugin marketplace add yeejh96-bit/autosw
/plugin install autosw@autosw-marketplace
```

PowerShell에서는 아래 두 줄을 한 줄씩 실행해도 됩니다.

```powershell
claude plugin marketplace add yeejh96-bit/autosw
claude plugin install autosw@autosw-marketplace
```

설치 뒤 새 대화에서 **“autosw 처음 설정해줘”**라고 요청하거나 `/autosw:autosw-setup`을 입력합니다. 설정이 알려 준 **바탕화면의 업무 폴더**를 Claude Code의 작업 폴더로 열고 새 대화를 시작합니다. 자세한 순서는 [Claude Code 설치 안내](docs/install-claude-code.md)를 참고하세요.

### Codex 앱에서 요청

Codex 앱의 새 대화에 아래 내용을 복사해 붙여 넣으세요.

```text
https://github.com/yeejh96-bit/autosw
이 플러그인을 설치하고 처음 설정까지 진행해줘.
```

권한 승인이나 앱 재시작이 필요하면 Codex의 안내에 따릅니다.

### Codex: PowerShell에서 직접 설치

Windows x64에서 Codex 앱과 Git이 필요합니다. Codex 앱이 설치돼 있어도 PowerShell에서 `codex` 명령을 찾지 못할 수 있으므로, 처음 설치할 때는 아래 순서로 진행합니다.

**1. PowerShell에서 명령줄용 Codex를 설치합니다.** 이미 설치돼 있으면 업데이트합니다. [OpenAI 공식 설치 안내](https://learn.chatgpt.com/docs/codex/cli)

```powershell
powershell -ExecutionPolicy ByPass -c "irm https://chatgpt.com/codex/install.ps1 | iex"
```

**2. 설치가 끝나면 PowerShell을 닫았다가 다시 엽니다.** 새 창에서 아래 두 줄을 한 줄씩 실행합니다. 첫 번째 명령이 성공한 뒤 두 번째 명령을 실행합니다.

```powershell
codex plugin marketplace add yeejh96-bit/autosw --ref main
codex plugin add autosw@autosw-marketplace
```

**3. Codex 앱을 완전히 종료한 뒤 다시 열고** autosw의 **설정**을 실행합니다. 설정 버튼이 없으면 새 대화에서 **“autosw 처음 설정해줘”**라고 요청합니다.

첫 설정은 플러그인에 포함된 Windows x64 실행 파일을 확인하고 바탕화면에 `autosw-workspace`를 만듭니다. Node, Rust, 관리자 권한은 필요하지 않습니다. 인터넷은 GitHub에서 플러그인을 가져올 때 필요합니다.

설정이 알려 준 **바탕화면의 업무 폴더**를 Codex 프로젝트로 열고 새 대화를 시작합니다. 사용 중인 autosw 폴더가 있다면 첫 설정에서 그 폴더의 전체 경로를 알려 주세요.

## 사용

- **계획서 작성** · “프로그램 계획서 초안을 작성해줘. 필요한 정보부터 물어봐줘.”
- **검토** · “drafts에 넣은 결과보고서에서 빠진 내용과 숫자 오류를 알려줘.”
- **한글 출력** · “확인한 초안으로 templates의 기관 양식을 채우고 한글파일을 만들어줘.”
- **여러 건 한꺼번에** · “templates에 있는 자료를 나눠 읽고 회기별 결과보고서 세 건을 만들어줘.”
- **글 변환** · “templates에 넣은 한글파일 내용을 글로 바꿔서 읽어줘.”
- **인원·지출** · “오늘 건강체조 3회기 인원 12명, 교재비 3만 원 등록해줘.” 잘못 넣었으면 “취소”

| 업무 폴더 안 | 용도 |
|---|---|
| `templates/` | 기관 양식. 가능하면 HWPX로 준비합니다. |
| `drafts/` | 원고·검토 자료 |
| `outputs/` | 완성 문서 |
| `previews/` | 한글 확인용 PDF |
| `autosw.config.json` | 기관명과 문체 기본값 |
| `AGENTS.md` | AI 도구가 읽는 업무 폴더 안내. 기관에 맞게 고쳐도 됩니다. |
| `.autosw/` | 개인 장부와 작업 상태 |

폴더를 옮길 때는 작업을 끝내고 **업무 폴더 전체를 옮긴 뒤** 새 위치를 Codex 프로젝트 또는 Claude Code 작업 폴더로 엽니다.

문서를 요청하면 `outputs/`에 한글파일 초안을 바로 만듭니다. 한글에서 열어 보고 고칠 점을 말하면 같은 파일을 고칩니다. HWP를 읽거나 HWP·PDF로 출력할 때는 설치된 한글 프로그램이 필요합니다. 인원·지출의 등록·정정·삭제는 요청하면 바로 저장한 뒤 이전 값과 함께 알려 주고, 「취소」라고 하면 되돌립니다. 대상이 불분명할 때만 먼저 묻습니다. 익명 참여자 ID가 없는 회기는 실인원 집계가 미확정입니다. [지원 범위와 문제 해결](docs/support.md)

자료가 많거나 문서가 여러 건이면 AI가 보조 AI(서브에이전트)에게 읽기와 사실 대조를 나눠 맡깁니다. 이 기능이 없는 도구에서는 차례로 처리합니다. 보조 AI를 쓰면 AI 사용량이 더 듭니다.

업무 폴더는 직원마다 분리해 사용합니다. AI에 전달한 본문과 명령 결과는 사용 중인 AI 서비스에서 처리할 수 있습니다. 실제 기관 자료와 개인정보는 공개 저장소에 올리지 않습니다.

## 업데이트와 제거

**Claude Code**: `claude plugin marketplace update autosw-marketplace`로 카탈로그를 갱신한 뒤 `claude plugin update autosw@autosw-marketplace`를 실행하고 새 대화를 시작합니다. 대화창의 `/plugin` 메뉴에서도 업데이트·제거하거나 이 카탈로그의 자동 업데이트를 켤 수 있습니다.

**Codex**: `codex plugin marketplace upgrade autosw-marketplace`로 GitHub 카탈로그를 갱신하고 Codex에서 플러그인 업데이트를 적용합니다. 명령줄에서 적용할 때는 `codex plugin add autosw@autosw-marketplace`를 다시 실행합니다. 앱을 다시 열고 기존 업무 폴더를 사용하세요. 새 버전에서도 기존 장부와 설정을 그대로 읽습니다. 0.2에서 끝내지 않은 문서·장부 미리보기는 이어서 쓸 수 없으니 다시 요청하세요. 플러그인은 Codex의 플러그인 메뉴에서 제거할 수 있으며 업무 폴더는 별도로 남습니다.

업데이트한 뒤 새 대화에서 “autosw 처음 설정해줘”라고 하고 쓰던 업무 폴더를 알려 주면 새 안내 파일이 추가됩니다. 두 도구를 함께 쓰면 **양쪽 모두** 업데이트하세요. 0.3이 장부를 쓴 뒤에는 0.2가 장부에 쓰지 못합니다.

이전 설치의 연결을 사용하던 경우, 새 플러그인의 업무 폴더로 기존 위치를 지정하세요. 이전 프로젝트의 autosw 연결과 이전 작성 지침을 정리할 때는 대상 항목을 확인한 뒤 제거합니다.

## 개발

개발에는 Rust와 Windows용 Visual C++ 빌드 도구를 사용합니다. 직원에게 배포할 실행 파일은 `scripts/package.ps1`로 만듭니다. [명령행 사용법](docs/usage.md)과 [공개 전 확인](docs/release.md)을 참고하세요.

자체 코드·지침은 [MIT License](LICENSE)를 따릅니다. 포함된 외부 코드와 의존성은 [NOTICE](NOTICE)와 해당 고지를 따릅니다.
