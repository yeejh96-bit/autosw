//! 양식 없는 새 HWPX를 원고(JSON·제한 Markdown)에서 바로 만든다.
//! 기존 파일은 덮어쓰지 않고, 저장 전 두 XML 파서의 구조 읽기가 같아야 한다.
use crate::{
    atomic_file,
    hwpx_compose::{compose_hwpx, document_from_markdown, normalize_document},
    hwpx_document::{load_hwpx, sha256},
    hwpx_form::{destination, pretty, read_limited, validate_independent},
    paths::canonical_path,
};
use serde_json::{Value, json};
use std::{collections::HashMap, ffi::OsString, fs, path::Path};

const SOURCE_LIMIT: u64 = 4 * 1024 * 1024;

struct Source {
    path: String,
    bytes: Vec<u8>,
}

fn source(file: &Path) -> Result<Source, String> {
    let path = canonical_path(file)?;
    let metadata = fs::metadata(&path).map_err(|error| error.to_string())?;
    if !metadata.is_file() || metadata.len() > SOURCE_LIMIT {
        return Err("입력은 4MB 이하 파일이어야 합니다.".into());
    }
    // The bounded second read also protects against growth after stat.
    let bytes = read_limited(Path::new(&path), SOURCE_LIMIT)?;
    Ok(Source { path, bytes })
}

fn decode(bytes: &[u8]) -> Result<&str, String> {
    let text = std::str::from_utf8(bytes).map_err(|error| error.to_string())?;
    // TextDecoder removes one initial UTF-8 BOM; the original replace removes
    // one more. Three BOMs leave the third for the JSON/Markdown parser.
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    Ok(text.strip_prefix('\u{feff}').unwrap_or(text))
}

fn model_for(src: &Source) -> Result<Value, String> {
    let text = decode(&src.bytes)?;
    let extension = Path::new(&src.path)
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or("");
    if extension.eq_ignore_ascii_case("md") {
        return document_from_markdown(text);
    }
    if !extension.eq_ignore_ascii_case("json") {
        return Err("생성 입력은 .json 또는 .md".into());
    }
    normalize_document(&serde_json::from_str(text).map_err(|error| error.to_string())?)
}

fn absent(file: &str) -> Result<(), String> {
    if Path::new(file)
        .try_exists()
        .map_err(|error| error.to_string())?
    {
        return Err(format!("기존 파일은 덮어쓰지 않습니다: {file}"));
    }
    Ok(())
}

/// Compose, check and publish a new HWPX in one step.
pub fn create(input: &Path, output: &Path) -> Result<Value, String> {
    let src = source(input)?;
    let output = destination(output, "hwpx")?;
    absent(&output)?;
    let generated = compose_hwpx(&model_for(&src)?)?;
    validate_independent(&generated.bytes)?;
    atomic_file::create_new(Path::new(&output), &generated.bytes)
        .map_err(|error| error.to_string())?;
    let document = load_hwpx(&generated.bytes)?;
    let sections = document.structure["sections"]
        .as_array()
        .ok_or("생성본 구획 정보가 없습니다.")?;
    let count = |key: &str| {
        sections
            .iter()
            .filter_map(|section| section[key].as_array())
            .map(Vec::len)
            .sum::<usize>()
    };
    Ok(json!({
        "status":"generated",
        "outputPath":output,
        "sha256":sha256(&generated.bytes),
        "independentCheck":"passed",
        "paragraphs":count("paragraphs"),
        "tables":count("tables")
    }))
}

pub fn run(args: &[OsString]) -> Result<String, String> {
    let args = args
        .iter()
        .map(|value| value.to_str().ok_or("인자가 올바른 Unicode가 아닙니다."))
        .collect::<Result<Vec<_>, _>>()?;
    if args.is_empty() || args[0] == "--help" {
        return Ok("--input 원고.json|md --output 새.hwpx\n".into());
    }
    let mut options = HashMap::new();
    for pair in args.chunks(2) {
        let key = pair[0].strip_prefix("--").ok_or("잘못되거나 중복된 인자")?;
        let value = pair
            .get(1)
            .filter(|value| !value.is_empty() && !value.starts_with("--"))
            .ok_or("잘못되거나 중복된 인자")?;
        if !matches!(key, "input" | "output") || options.insert(key, *value).is_some() {
            return Err("잘못되거나 중복된 인자".into());
        }
    }
    let (Some(input), Some(output)) = (options.get("input"), options.get("output")) else {
        return Err("필수 인자 없음".into());
    };
    pretty(&create(Path::new(input), Path::new(output))?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manuscript() -> Value {
        json!({"schemaVersion":1,"title":"가상 원고","blocks":[
            {"type":"heading","text":"합성 제목"},{"type":"paragraph","text":"검증 & <내용> 😀"}
        ]})
    }

    #[test]
    fn source_decoding_removes_exactly_two_boms_and_rejects_invalid_utf8() {
        assert_eq!(decode(b"text").unwrap(), "text");
        assert_eq!(decode("\u{feff}text".as_bytes()).unwrap(), "text");
        assert_eq!(decode("\u{feff}\u{feff}text".as_bytes()).unwrap(), "text");
        assert_eq!(
            decode("\u{feff}\u{feff}\u{feff}text".as_bytes()).unwrap(),
            "\u{feff}text"
        );
        assert!(decode(&[0xff]).is_err());
        let json = serde_json::to_string(&manuscript()).unwrap();
        for count in 0..=2 {
            let src = Source {
                path: "synthetic.JSON".into(),
                bytes: format!("{}{json}", "\u{feff}".repeat(count)).into_bytes(),
            };
            assert_eq!(model_for(&src).unwrap()["title"], "가상 원고");
        }
        let src = Source {
            path: "synthetic.json".into(),
            bytes: format!("\u{feff}\u{feff}\u{feff}{json}").into_bytes(),
        };
        assert!(model_for(&src).is_err());
        let md = Source {
            path: "synthetic.MD".into(),
            bytes: b"# Heading\n\nBody".to_vec(),
        };
        assert_eq!(model_for(&md).unwrap()["title"], "Heading");
        let other = Source {
            path: "synthetic.txt".into(),
            bytes: b"# Heading".to_vec(),
        };
        assert_eq!(model_for(&other).unwrap_err(), "생성 입력은 .json 또는 .md");
    }

    #[test]
    fn create_publishes_checked_file_and_never_overwrites() {
        let directory = tempfile::tempdir().unwrap();
        let input = directory.path().join("가상 # 원고.json");
        let original = serde_json::to_vec(&manuscript()).unwrap();
        fs::write(&input, &original).unwrap();
        let output = directory.path().join("가상 결과.hwpx");
        let report = create(&input, &output).unwrap();
        assert_eq!(report["status"], "generated");
        assert_eq!(report["independentCheck"], "passed");
        assert_eq!(report["paragraphs"], 2);
        assert_eq!(report["tables"], 0);
        let generated = fs::read(&output).unwrap();
        assert_eq!(report["sha256"], sha256(&generated));
        assert!(
            create(&input, &output)
                .unwrap_err()
                .starts_with("기존 파일은 덮어쓰지 않습니다: ")
        );
        assert_eq!(fs::read(&output).unwrap(), generated);
        assert_eq!(fs::read(&input).unwrap(), original);
        assert_eq!(fs::read_dir(directory.path()).unwrap().count(), 2);
    }

    #[test]
    fn source_limits_and_cli_rejections() {
        let directory = tempfile::tempdir().unwrap();
        assert!(source(directory.path()).is_err());
        let oversized = directory.path().join("large.json");
        let file = fs::File::create(&oversized).unwrap();
        file.set_len(SOURCE_LIMIT + 1).unwrap();
        drop(file);
        assert_eq!(
            source(&oversized).err().unwrap(),
            "입력은 4MB 이하 파일이어야 합니다."
        );
        for args in [
            vec!["--input"],
            vec!["--input", "x"],
            vec!["--input", "x", "--input", "y"],
            vec!["--plan", "x"],
            vec!["--input", "--output"],
        ] {
            let args: Vec<OsString> = args.into_iter().map(OsString::from).collect();
            assert!(run(&args).is_err());
        }
        assert!(
            run(&[])
                .unwrap()
                .contains("--input 원고.json|md --output 새.hwpx")
        );
    }
}
