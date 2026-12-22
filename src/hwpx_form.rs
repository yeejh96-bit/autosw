//! 기존 양식 작성: 구조 조회 → 바로 작성(저장 전 독립 구조 대조, 저장 후 값·보존 대조).
use crate::{
    atomic_file,
    hwpx_document::{inspect_hwpx, load_hwpx, sha256},
    hwpx_edit::{prepare_hwpx, verify_hwpx},
    hwpx_structure,
    paths::canonical_path,
};
use serde_json::{Value, json};
use std::{collections::HashMap, ffi::OsString, fs, io::Read, path::Path};

// 승인 해시는 기존 JSON.stringify와 동일한 숫자·속성 순서로 계산한다.
pub fn json_stringify(value: &Value) -> String {
    match value {
        Value::Number(_) => crate::input::js_string(value),
        Value::Array(values) => format!(
            "[{}]",
            values
                .iter()
                .map(json_stringify)
                .collect::<Vec<_>>()
                .join(",")
        ),
        Value::Object(values) => {
            let mut numeric = vec![];
            let mut ordinary = vec![];
            for key in values.keys() {
                if let Ok(index) = key.parse::<u32>()
                    && index != u32::MAX
                    && index.to_string() == *key
                {
                    numeric.push((index, key));
                } else {
                    ordinary.push(key);
                }
            }
            numeric.sort_by_key(|(index, _)| *index);
            let keys = numeric.iter().map(|(_, key)| *key).chain(ordinary);
            format!(
                "{{{}}}",
                keys.map(|key| format!(
                    "{}:{}",
                    serde_json::to_string(key).unwrap(),
                    json_stringify(&values[key])
                ))
                .collect::<Vec<_>>()
                .join(",")
            )
        }
        _ => serde_json::to_string(value).unwrap(),
    }
}
pub(crate) fn read_limited(path: &Path, limit: u64) -> Result<Vec<u8>, String> {
    let file = fs::File::open(path).map_err(|e| e.to_string())?;
    let metadata = file.metadata().map_err(|e| e.to_string())?;
    if !metadata.is_file() || metadata.len() > limit {
        return Err("지원하지 않는 파일 크기·종류입니다.".into());
    }
    let mut bytes = vec![];
    file.take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 > limit {
        return Err("파일 크기 한도를 넘었습니다.".into());
    }
    Ok(bytes)
}
pub(crate) fn read_json(path: &Path) -> Result<Value, String> {
    let bytes = read_limited(path, 16 * 1024 * 1024)?;
    let text = std::str::from_utf8(&bytes).map_err(|e| e.to_string())?;
    serde_json::from_str(text.strip_prefix('\u{feff}').unwrap_or(text)).map_err(|e| e.to_string())
}
fn read_source(path: &Path) -> Result<(String, Vec<u8>), String> {
    let canonical = canonical_path(path)?;
    let bytes = read_limited(Path::new(&canonical), 128 * 1024 * 1024)?;
    Ok((canonical, bytes))
}
pub(crate) fn absolute(path: &Path) -> Result<String, String> {
    std::path::absolute(path)
        .map_err(|e| e.to_string())?
        .to_str()
        .map(str::to_owned)
        .ok_or_else(|| "파일 경로가 올바른 Unicode가 아닙니다.".into())
}
pub(crate) fn destination(path: &Path, extension: &str) -> Result<String, String> {
    let out = absolute(path)?;
    let path = Path::new(&out);
    if !path
        .extension()
        .is_some_and(|s| s.to_string_lossy().eq_ignore_ascii_case(extension))
    {
        return Err(format!("새 산출물은 .{extension}로 지정하세요."));
    }
    if !path.parent().is_some_and(Path::is_dir) {
        return Err("출력 폴더가 없습니다.".into());
    }
    Ok(out)
}
pub fn validate_independent(bytes: &[u8]) -> Result<(), String> {
    let independent = hwpx_structure::read_structure(bytes)?;
    if independent != load_hwpx(bytes)?.structure {
        return Err("작성 결과의 독립 구조가 다릅니다.".into());
    }
    Ok(())
}
fn final_report(mut report: Value, output: &str) -> Value {
    report["independentCheck"] = json!("passed");
    report["outputPath"] = json!(output);
    report["status"] = json!("generated-awaiting-visual");
    report
}
/// Prepare, check and publish a new filled form in one step. Existing files are never overwritten.
pub fn write(input: &Path, request: &Value, output: &Path) -> Result<Value, String> {
    let (_, source_bytes) = read_source(input)?;
    if Some(sha256(&source_bytes).as_str()) != request.get("sourceSha256").and_then(Value::as_str) {
        return Err("입력의 sourceSha256이 원본과 다릅니다. 구조를 다시 읽으세요.".into());
    }
    let output = destination(output, "hwpx")?;
    if Path::new(&output).try_exists().map_err(|e| e.to_string())? {
        return Err("출력 파일이 이미 있습니다. 새 이름을 지정하세요.".into());
    }
    let prepared = prepare_hwpx(&source_bytes, request)?;
    validate_independent(&prepared.output)?;
    atomic_file::create_new(Path::new(&output), &prepared.output).map_err(|e| e.to_string())?;
    let report = verify_hwpx(
        &source_bytes,
        request,
        &read_limited(Path::new(&output), 128 * 1024 * 1024)?,
    )?;
    Ok(final_report(report, &output))
}
pub(crate) fn pretty(value: &Value) -> Result<String, String> {
    fn normalize_zero(value: &mut Value) {
        match value {
            Value::Number(n) if n.as_f64() == Some(0.0) => *value = json!(0),
            Value::Array(values) => values.iter_mut().for_each(normalize_zero),
            Value::Object(values) => values.values_mut().for_each(normalize_zero),
            _ => {}
        }
    }
    let mut output = value.clone();
    normalize_zero(&mut output);
    Ok(serde_json::to_string_pretty(&output).map_err(|e| e.to_string())? + "\n")
}
pub fn run(args: &[OsString]) -> Result<String, String> {
    let args = args
        .iter()
        .map(|v| v.to_str().ok_or("인자가 올바른 Unicode가 아닙니다."))
        .collect::<Result<Vec<_>, _>>()?;
    let command = args.first().copied().unwrap_or("--help");
    if command == "--help" {
        return Ok("inspect --input HWPX [--output JSON]\nwrite --input HWPX --request JSON --output 새HWPX\n".into());
    }
    let allowed: &[&str] = match command {
        "inspect" => &["input", "output"],
        "write" => &["input", "request", "output"],
        _ => return Err("알 수 없는 명령입니다. --help를 확인하세요.".into()),
    };
    let mut options = HashMap::new();
    for pair in args[1..].chunks(2) {
        let key = pair[0].strip_prefix("--").ok_or("잘못된 인자입니다.")?;
        let value = pair
            .get(1)
            .filter(|v| !v.is_empty() && !v.starts_with("--"))
            .ok_or("잘못된 인자입니다.")?;
        if !allowed.contains(&key) || options.insert(key, *value).is_some() {
            return Err("잘못되거나 중복된 인자입니다.".into());
        }
    }
    let required = if command == "inspect" {
        &["input"][..]
    } else {
        allowed
    };
    if required.iter().any(|key| !options.contains_key(key)) {
        return Err("필수 인자가 없습니다. --help를 확인하세요.".into());
    }
    match command {
        "inspect" => {
            let (_, bytes) = read_source(Path::new(options["input"]))?;
            let text = pretty(&inspect_hwpx(&bytes)?)?;
            if let Some(output) = options.get("output") {
                let output = absolute(Path::new(output))?;
                atomic_file::create_new(Path::new(&output), text.as_bytes())
                    .map_err(|e| e.to_string())?;
                Ok(format!("구조 저장: {output}\n"))
            } else {
                Ok(text + "\n")
            }
        }
        _ => pretty(&write(
            Path::new(options["input"]),
            &read_json(Path::new(options["request"]))?,
            Path::new(options["output"]),
        )?),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn approval_digest_uses_javascript_numeric_keys_and_number_spelling() {
        let value: Value = serde_json::from_str(
            r#"{"b":-0,"10":1.0,"2":1e21,"01":1e-7,"a":["😀",1.0000000000000002]}"#,
        )
        .unwrap();
        assert_eq!(
            json_stringify(&value),
            r#"{"2":1e+21,"10":1,"b":0,"01":1e-7,"a":["😀",1.0000000000000002]}"#
        );
    }
    #[test]
    fn json_output_normalizes_negative_zero_without_changing_input() {
        let input: Value =
            serde_json::from_str(r#"{"pageCount":-0,"visualStatus":[-0.0,{"n":-0}]}"#).unwrap();
        let text = pretty(&input).unwrap();
        assert!(!text.contains("-0"));
        assert!(input["pageCount"].as_f64().unwrap().is_sign_negative());
    }
}
