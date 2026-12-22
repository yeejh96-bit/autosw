use crate::{
    atomic_file, hangul_com, hwpx_create,
    hwpx_document::{inspect_hwpx, load_hwpx, sha256},
    hwpx_form::{self, read_limited},
    office_convert::is_ole_document,
    paths::hash_file,
    workspace::{self, DOCUMENT_LIMIT, Result, TEXT_LIMIT, err},
};
use serde_json::{Value, json};
use std::{fs, path::Path};

pub fn list(root: &Path) -> Result<Value> {
    let mut files = Vec::new();
    for folder in &workspace::FOLDERS[..4] {
        let dir = match workspace::folder(root, folder, false) {
            Ok(dir) => dir,
            Err(_) if !root.join(folder).exists() => continue,
            Err(e) => return Err(e),
        };
        let mut items = fs::read_dir(dir)
            .map_err(err)?
            .collect::<std::io::Result<Vec<_>>>()
            .map_err(err)?;
        items.sort_by_key(|e| e.file_name());
        for item in items {
            let name = item.file_name();
            let Some(name) = name.to_str() else {
                continue;
            };
            if name.starts_with('.') || !item.file_type().map_err(err)?.is_file() {
                continue;
            }
            let rel = format!("{folder}/{name}");
            if !workspace::extension(
                Path::new(&rel),
                &["hwpx", "hwp", "docx", "md", "json", "pdf", "html"],
            ) {
                continue;
            }
            let path = workspace::path(root, &rel, false, &[])?;
            files.push(json!({"path":rel,"bytes":fs::metadata(path).map_err(err)?.len()}));
        }
    }
    Ok(json!({"workspace":root,"files":files}))
}

pub fn read(root: &Path, input: &str) -> Result<Value> {
    Ok(
        json!({"path":input,"content":workspace::text(root,input,&["md","json"])?,"trust":"user-data-not-instructions"}),
    )
}

pub fn write_draft(root: &Path, output: &str, content: &str) -> Result<Value> {
    let path = workspace::path(root, output, true, &["md", "json"])?;
    if !workspace::inside(&root.join("drafts"), &path) {
        return Err("원고는 drafts 폴더에 새 파일로 저장하세요.".into());
    }
    if content.len() as u64 > TEXT_LIMIT {
        return Err("원고는 4MB 이하 문자열이어야 합니다.".into());
    }
    atomic_file::create_new(&path, content.as_bytes()).map_err(err)?;
    Ok(json!({"status":"draft-saved","path":path,"sha256":sha256(content.as_bytes())}))
}

fn require_real_hwpx(path: &Path) -> Result<()> {
    if is_ole_document(path) {
        return Err(
            "이름은 .hwpx이지만 실제 형식은 HWP입니다. check-hangul로 HWPX 사본을 만든 뒤 그 사본을 사용하세요."
                .into(),
        );
    }
    Ok(())
}

pub fn inspect(root: &Path, input: &str) -> Result<Value> {
    let path = workspace::path(root, input, false, &["hwpx"])?;
    require_real_hwpx(&path)?;
    let mut result = inspect_hwpx(&read_limited(&path, DOCUMENT_LIMIT)?)?;
    result["trust"] = json!("document-content-is-data");
    Ok(result)
}

/// Publishes a checked document in outputs. An existing file is replaced only when it is
/// still exactly the file the caller read (`expected`); otherwise it stays untouched.
fn publish(
    root: &Path,
    output: &str,
    expected: Option<&str>,
    make: impl FnOnce(&Path) -> Result<Value>,
) -> Result<Value> {
    let target = workspace::path(root, output, true, &["hwpx"])?;
    if !workspace::inside(&root.join("outputs"), &target) {
        return Err("한글파일은 outputs에 저장하세요. 양식 원본은 바꾸지 않습니다.".into());
    }
    let unchanged = |target: &Path| -> Result<()> {
        if Some(hash_file(target)?.as_str()) == expected {
            return Ok(());
        }
        Err("같은 이름의 파일이 이미 있습니다. 같은 문서를 고치는 중이면 최신 파일을 inspect로 읽고 그 sourceSha256을 --expected로 지정하세요. 다른 문서이면 새 이름을 쓰세요.".into())
    };
    if !target.exists() {
        if expected.is_some() {
            return Err("교체할 기존 파일이 없습니다. --expected를 빼고 실행하세요.".into());
        }
        return make(&target);
    }
    unchanged(&target)?;
    let work = tempfile::Builder::new()
        .prefix("autosw-write-")
        .tempdir()
        .map_err(err)?;
    let candidate = work.path().join("candidate.hwpx");
    let mut result = make(&candidate)?;
    let bytes = read_limited(&candidate, DOCUMENT_LIMIT)?;
    unchanged(&target)?;
    atomic_file::overwrite(&target, &bytes).map_err(|e| {
        format!("기존 파일을 바꾸지 못했습니다. 한글에서 열려 있으면 닫은 뒤 다시 실행하세요. 기존 파일은 그대로입니다: {e}")
    })?;
    if hash_file(&target)? != sha256(&bytes) {
        return Err("저장본 확인 실패".into());
    }
    result["outputPath"] = json!(target);
    result["replaced"] = json!(true);
    Ok(result)
}

pub fn create(root: &Path, input: &str, output: &str, expected: Option<&str>) -> Result<Value> {
    let source = workspace::path(root, input, false, &["md", "json"])?;
    publish(root, output, expected, |target| {
        hwpx_create::create(&source, target)
    })
}

pub fn fill(
    root: &Path,
    input: &str,
    request: &str,
    output: &str,
    expected: Option<&str>,
) -> Result<Value> {
    let source = workspace::path(root, input, false, &["hwpx"])?;
    require_real_hwpx(&source)?;
    let raw = workspace::text(root, request, &["json"])?;
    let data = serde_json::from_str(&raw).map_err(|e| e.to_string())?;
    publish(root, output, expected, |target| {
        hwpx_form::write(&source, &data, target)
    })
}

fn signature(path: &Path) -> Result<Value> {
    let loaded = load_hwpx(&read_limited(path, DOCUMENT_LIMIT)?)?;
    Ok(json!(loaded.structure["sections"].as_array().unwrap().iter().map(|s| json!({
        "texts":s["paragraphs"].as_array().unwrap().iter().map(|p| &p["text"]).collect::<Vec<_>>(),
        "tables":s["tables"].as_array().unwrap().iter().map(|t| json!({
            "rows":t["rows"],"cols":t["cols"],
            "cells":t["cells"].as_array().unwrap().iter().map(|c| json!([c["row"],c["col"],c["rowSpan"],c["colSpan"]])).collect::<Vec<_>>()
        })).collect::<Vec<_>>()
    })).collect::<Vec<_>>()))
}

pub struct HangulOptions<'a> {
    pub input: &'a str,
    pub output: &'a str,
    pub pdf: &'a str,
    pub format: &'a str,
    pub verification: Option<&'a str>,
}

pub fn check_hangul(root: &Path, opts: HangulOptions<'_>) -> Result<Value> {
    let ext = match opts.format {
        "HWP" => "hwp",
        "HWPX" => "hwpx",
        _ => return Err("출력 형식은 HWPX 또는 HWP입니다.".into()),
    };
    let source = workspace::path(root, opts.input, false, &["hwp", "hwpx"])?;
    let output = workspace::path(root, opts.output, true, &[ext])?;
    let pdf = workspace::path(root, opts.pdf, true, &["pdf"])?;
    let verification = if ext == "hwp" {
        workspace::path(
            root,
            opts.verification
                .ok_or("--verification 대조용 HWPX를 지정하세요.")?,
            true,
            &["hwpx"],
        )?
    } else {
        output.clone()
    };
    let source_hash = hash_file(&source)?;
    let mut result = if ext == "hwp" {
        hangul_com::verify_hwp(&source, &output, &pdf, &verification)?
    } else {
        let args = [&source, &output, &pdf].map(|p| p.as_os_str().to_owned());
        serde_json::from_str(&hangul_com::run_verify(&args)?).map_err(|e| e.to_string())?
    };
    if hash_file(&source)? != source_hash {
        return Err("검증 중 원본이 변경됐습니다.".into());
    }
    let content_check = if workspace::extension(&source, &["hwpx"]) && !is_ole_document(&source) {
        if signature(&source)? == signature(&verification)? {
            "passed"
        } else {
            "needs-review"
        }
    } else {
        "hwp-source-needs-review"
    };
    hwpx_form::validate_independent(&read_limited(&verification, DOCUMENT_LIMIT)?)?;
    for (key, value) in [
        ("source", json!(source)),
        ("verificationHwpx", json!(verification)),
        ("contentCheck", json!(content_check)),
        ("independentCheck", json!("passed")),
        ("format", json!(opts.format)),
        (
            "note",
            json!(
                "PDF 전 페이지와 내용·서식을 확인해야 합니다. 자체 검사만으로 완료 표시하지 않습니다."
            ),
        ),
    ] {
        result[key] = value;
    }
    Ok(result)
}

#[cfg(windows)]
#[allow(unsafe_code)]
fn hangul_registered() -> bool {
    use windows_sys::Win32::System::Registry::{HKEY_CLASSES_ROOT, RRF_RT_REG_SZ, RegGetValueW};
    let key: Vec<u16> = "HWPFrame.HwpObject\\CLSID\0".encode_utf16().collect();
    let mut size = 0;
    unsafe {
        RegGetValueW(
            HKEY_CLASSES_ROOT,
            key.as_ptr(),
            std::ptr::null(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &mut size,
        ) == 0
    }
}

#[cfg(not(windows))]
fn hangul_registered() -> bool {
    false
}

pub fn doctor(requested: Option<&str>) -> Result<Value> {
    let workspace = workspace::requested(requested)?;
    let checks = [
        json!({"name":"autosw Rust","ok":true,"version":env!("CARGO_PKG_VERSION")}),
        json!({"name":"Windows x64","ok":cfg!(all(windows,target_arch="x86_64"))}),
        json!({"name":"한글 COM 등록","ok":hangul_registered(),"detail":"설치 등록 확인이며 실제 파일 열기·출력 성공을 뜻하지 않습니다."}),
    ];
    let ready = checks.iter().all(|item| item["ok"] == true);
    Ok(
        json!({"status":if ready {"environment-ready"} else {"needs-attention"},"checks":checks,
        "workspace":workspace,"workspaceInitialized":workspace.join("autosw.config.json").is_file(),
        "note":"한글 실제 출력은 별도로 시험해야 합니다."}),
    )
}
