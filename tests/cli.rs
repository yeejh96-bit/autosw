use serde_json::{Value, json};
use std::{
    fs,
    path::Path,
    process::{Command, Output},
};

const LEDGER: &[u8] = include_bytes!("fixtures/ledger-v1.json");
const REPORT: &str = include_str!("fixtures/ledger-v1-report.json");

fn call(root: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_autosw"))
        .arg(args[0])
        .arg("--workspace")
        .arg(root)
        .args(&args[1..])
        .output()
        .unwrap()
}
fn ok(root: &Path, args: &[&str]) -> Value {
    let output = call(root, args);
    assert!(
        output.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}
fn fail(root: &Path, args: &[&str]) {
    assert!(!call(root, args).status.success(), "{args:?}");
}
fn field<'a>(value: &'a Value, name: &str) -> &'a str {
    value[name].as_str().unwrap()
}

#[test]
fn convert_writes_markdown_inside_workspace_and_protects_sources() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("한글 # 변환");
    ok(&root, &["init"]);
    let ole = [0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1, 0];
    let docx = autosw::office_zip::create_zip(&[(
        "word/document.xml".into(),
        r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:r><w:t>합성 워드 본문</w:t></w:r></w:p></w:body></w:document>"#.as_bytes().to_vec(),
    )])
    .unwrap();
    let hwpx = autosw::office_zip::create_zip(&[(
        "Contents/section0.xml".into(),
        r#"<hs:sec xmlns:hs="http://www.hancom.co.kr/hwpml/2011/section" xmlns:hp="http://www.hancom.co.kr/hwpml/2011/paragraph"><hp:p><hp:run><hp:t>합성 한글 본문</hp:t></hp:run></hp:p></hs:sec>"#.as_bytes().to_vec(),
    )])
    .unwrap();
    let sources = root.join("templates");
    fs::create_dir(sources.join("하위")).unwrap();
    fs::write(sources.join("같은이름.docx"), &docx).unwrap();
    fs::write(sources.join("하위/같은이름.hwpx"), &hwpx).unwrap();
    fs::write(sources.join("암호.docx"), ole).unwrap();
    fs::write(sources.join("~$잠금.docx"), b"lock").unwrap();

    let args = ["convert", "--input", "templates", "--output", "drafts/변환"];
    let first = ok(&root, &args);
    assert_eq!(first["status"], "converted-with-skips");
    assert_eq!(first["converted"], 2);
    assert_eq!(first["skippedProtected"], 1);
    let word = ok(&root, &["read", "--input", "drafts/변환/같은이름.docx.md"]);
    assert!(field(&word, "content").contains("합성 워드 본문"));
    assert!(
        fs::read_to_string(root.join("drafts/변환/하위/같은이름.hwpx.md"))
            .unwrap()
            .contains("합성 한글 본문")
    );
    assert!(!root.join("drafts/변환/암호.docx.md").exists());
    assert_eq!(fs::read(sources.join("같은이름.docx")).unwrap(), docx);
    assert_eq!(ok(&root, &args)["reused"], 2);

    let result = root.join("drafts/변환/같은이름.docx.md");
    fs::write(&result, "사용자가 고친 글").unwrap();
    fail(&root, &args);
    assert_eq!(fs::read_to_string(&result).unwrap(), "사용자가 고친 글");

    for (input, output) in [
        ("templates", "templates/결과"),
        ("drafts", "drafts/변환/다시"),
        ("../밖.docx", "drafts/결과"),
        ("templates/같은이름.docx", "../밖"),
        (".autosw", "drafts/결과"),
    ] {
        fail(&root, &["convert", "--input", input, "--output", output]);
    }
    fs::write(sources.join("이름만.hwpx"), ole).unwrap();
    fail(&root, &["inspect", "--input", "templates/이름만.hwpx"]);
}

#[test]
fn legacy_ledger_opens_unchanged_then_writes_corrects_and_undoes() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("한글 # 기존 장부");
    ok(&root, &["init"]);
    let file = root.join(".autosw/ledger.json");
    fs::write(&file, LEDGER).unwrap();
    let config = root.join("autosw.config.json");
    let settings = br#"{"schemaVersion":1,"institution":"Existing"}"#;
    fs::write(&config, settings).unwrap();
    let guide = root.join("AGENTS.md");
    assert!(
        fs::read_to_string(&guide)
            .unwrap()
            .contains("autosw-ledger")
    );
    fs::write(&guide, "기관이 고친 안내").unwrap();
    ok(&root, &["init"]);
    assert_eq!(fs::read(&config).unwrap(), settings);
    assert_eq!(fs::read_to_string(&guide).unwrap(), "기관이 고친 안내");
    assert_eq!(
        ok(&root, &["ledger-report"]),
        serde_json::from_str::<Value>(REPORT).unwrap()
    );
    let expense = ok(
        &root,
        &[
            "ledger-query",
            "--kind",
            "expense",
            "--from",
            "2026-11-09",
            "--to",
            "2026-11-09",
        ],
    );
    assert_eq!(expense["totals"]["expenseTotal"], 1500);
    assert!(expense["totals"]["totalAttendance"].is_null());
    let write = |name: &str, input: Value| {
        let path = format!("drafts/{name}.json");
        fs::write(root.join(&path), input.to_string()).unwrap();
        path
    };
    let add = |key: &str, amount: u64| json!({"operation":"add","kind":"expense","data":{"program":"합성 *교육* [A]","date":"2026-11-09","entryKey":key,"item":"합성 종이","amount":amount}});

    // One bad change leaves the whole request unwritten.
    let bad = write(
        "bad",
        json!({"changes":[add("신규/1",500),add("신규/1",500)]}),
    );
    fail(&root, &["ledger-write", "--input", &bad]);
    assert_eq!(fs::read(&file).unwrap(), LEDGER);

    let old: Value = serde_json::from_slice(LEDGER).unwrap();
    let first = write("first", json!({"changes":[add("신규/1", 500)]}));
    let written = ok(&root, &["ledger-write", "--input", &first]);
    assert_eq!(ok(&root, &["ledger-query"])["totals"]["expenseTotal"], 2000);
    // A repeated request is refused instead of being recorded twice.
    fail(&root, &["ledger-write", "--input", &first]);
    let id = written["changes"][0]["recordId"].clone();
    let new: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    assert_eq!(new["schemaVersion"], 1);
    for key in ["history", "applied", "attendance", "expense"] {
        assert!(
            new[key]
                .as_array()
                .unwrap()
                .starts_with(old[key].as_array().unwrap())
        );
    }

    // Corrections need the revision that was just read, and report the earlier value.
    let mut change = add("신규/1", 700);
    change["operation"] = json!("update");
    change["id"] = id.clone();
    change["reason"] = json!("합성 정정");
    let missing = write("missing", json!({"changes":[change]}));
    fail(&root, &["ledger-write", "--input", &missing]);
    let stale = write(
        "stale",
        json!({"revision":old["revision"],"changes":[change]}),
    );
    fail(&root, &["ledger-write", "--input", &stale]);
    let update = write(
        "update",
        json!({"revision":written["revision"],"changes":[change]}),
    );
    let updated = ok(&root, &["ledger-write", "--input", &update]);
    assert_eq!(updated["changes"][0]["before"]["amount"], 500);
    assert_eq!(updated["changes"][0]["after"]["amount"], 700);

    // Undo refuses a record that changed again, then restores values in order.
    let revision = |v: &Value| v["revision"].to_string();
    fail(&root, &["ledger-undo", "--revision", &revision(&written)]);
    ok(&root, &["ledger-undo", "--revision", &revision(&updated)]);
    assert_eq!(ok(&root, &["ledger-query"])["totals"]["expenseTotal"], 2000);
    let current = ok(&root, &["ledger-query"]);
    let delete = write(
        "delete",
        json!({"revision":current["revision"],"changes":[{"operation":"delete","kind":"expense","id":id,"reason":"합성 삭제"}]}),
    );
    let deleted = ok(&root, &["ledger-write", "--input", &delete]);
    assert_eq!(ok(&root, &["ledger-query"])["totals"]["expenseTotal"], 1500);
    ok(&root, &["ledger-undo", "--revision", &revision(&deleted)]);
    let restored = ok(&root, &["ledger-query"]);
    assert_eq!(restored["records"], current["records"]);
    let history = ok(&root, &["ledger-history"]);
    assert_eq!(history["history"][0]["operation"], "undo");
    fail(&root, &["ledger-undo", "--revision", "9999"]);
}

#[test]
fn simultaneous_agents_never_lose_a_ledger_write() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("동시 쓰기");
    ok(&root, &["init"]);
    // A lock file left behind by an interrupted 0.2 run must not block writing.
    fs::write(root.join(".autosw/ledger.lock"), b"").unwrap();
    std::thread::scope(|scope| {
        for n in 1..=8 {
            let root = &root;
            scope.spawn(move || {
                let input = format!("drafts/{n}.json");
                let change = json!({"changes":[{"operation":"add","kind":"attendance","data":{"program":"합성","date":"2026-12-01","session":n.to_string(),"count":n}}]});
                fs::write(root.join(&input), change.to_string()).unwrap();
                ok(root, &["ledger-write", "--input", &input]);
            });
        }
    });
    let result = ok(&root, &["ledger-query"]);
    assert_eq!(result["revision"], 8);
    assert_eq!(result["totals"]["totalAttendance"], 36);
}

#[test]
fn document_create_fill_replace_and_scope() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("한글 # 문서");
    ok(&root, &["init"]);
    let (input, first, second) = ("drafts/원고.md", "outputs/원본.hwpx", "outputs/후보.hwpx");
    ok(
        &root,
        &[
            "write-draft",
            "--output",
            input,
            "--content",
            "# 합성 제목\n\n검증 문단\n",
        ],
    );
    fail(
        &root,
        &["write-draft", "--output", input, "--content", "교체 시도"],
    );
    fail(&root, &["read", "--input", "../밖.md"]);
    fail(&root, &["read", "--input", ".autosw/ledger.json"]);
    fail(
        &root,
        &[
            "write-draft",
            "--output",
            "drafts/nul.md",
            "--content",
            "예약 이름",
        ],
    );
    fail(
        &root,
        &[
            "create",
            "--input",
            input,
            "--output",
            "templates/양식.hwpx",
        ],
    );
    let created = ok(&root, &["create", "--input", input, "--output", first]);
    assert_eq!(created["independentCheck"], "passed");
    fail(&root, &["create", "--input", input, "--output", first]);
    let original = fs::read(root.join(first)).unwrap();
    let structure = ok(&root, &["inspect", "--input", first]);
    let target = structure["targets"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["writable"] == true && p["before"][0] == "검증 문단")
        .unwrap();
    let request = json!({"schemaVersion":1,"sourceSha256":structure["sourceSha256"],"changes":[{"target":target["key"],"label":"검증","source":"합성 입력","action":"set","expected":target["before"],"values":["바꾼 문단"]}],"requiredTargets":[target["key"]],"unmapped":[]});
    fs::write(root.join("drafts/fill.json"), request.to_string()).unwrap();
    let fill = |output: &str, expected: Option<&str>| {
        let mut args = vec![
            "fill",
            "--input",
            first,
            "--request",
            "drafts/fill.json",
            "--output",
            output,
        ];
        if let Some(hash) = expected {
            args.extend(["--expected", hash]);
        }
        call(&root, &args)
    };
    let hash = field(&structure, "sourceSha256");
    assert!(!fill(second, Some(hash)).status.success());
    assert!(fill(second, None).status.success());
    assert_eq!(fs::read(root.join(first)).unwrap(), original);
    let text = |path: &str| ok(&root, &["inspect", "--input", path]).to_string();
    assert!(text(second).contains("바꾼 문단"));

    // The same document is replaced only with the hash of the file that was read.
    assert!(!fill(first, None).status.success());
    assert!(!fill(first, Some(&"0".repeat(64))).status.success());
    assert_eq!(fs::read(root.join(first)).unwrap(), original);
    let replaced = fill(first, Some(hash));
    assert!(
        replaced.status.success(),
        "{}",
        String::from_utf8_lossy(&replaced.stderr)
    );
    let replaced: Value = serde_json::from_slice(&replaced.stdout).unwrap();
    assert_eq!(replaced["replaced"], true);
    assert!(field(&replaced, "outputPath").ends_with("원본.hwpx"));
    assert!(text(first).contains("바꾼 문단"));
    assert!(!fill(first, Some(hash)).status.success());

    let outside = temp.path().join("outside.md");
    fs::write(&outside, "합성 외부").unwrap();
    fs::hard_link(&outside, root.join("drafts/link.md")).unwrap();
    fail(&root, &["read", "--input", "drafts/link.md"]);
}
