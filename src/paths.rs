//! 파일 경로 정규화와 파일 해시.
use sha2::{Digest, Sha256};
use std::{fs, io::Read, path::Path};

pub(crate) fn canonical_path(path: &Path) -> Result<String, String> {
    let normalized: std::path::PathBuf = path.components().collect();
    let path = normalized.as_path();
    // Validate the target, but retain the spelling of ordinary components as
    // Node's non-native realpath does. Only links replace input components.
    fs::canonicalize(path).map_err(|e| e.to_string())?;
    let mut resolved = std::path::absolute(path).map_err(|e| e.to_string())?;
    let mut seen = std::collections::HashSet::new();
    loop {
        if !seen.insert(resolved.clone()) {
            return Err("파일 경로 연결이 순환합니다.".into());
        }
        let mut partial = std::path::PathBuf::new();
        let mut replacement = None;
        let mut components = resolved.components();
        while let Some(component) = components.next() {
            partial.push(component.as_os_str());
            if !matches!(component, std::path::Component::Normal(_)) {
                continue;
            }
            if fs::symlink_metadata(&partial)
                .map_err(|e| e.to_string())?
                .file_type()
                .is_symlink()
            {
                let target = fs::read_link(&partial).map_err(|e| e.to_string())?;
                let target = ordinary_path(&target)?;
                let next = partial
                    .parent()
                    .unwrap_or(Path::new(""))
                    .join(target)
                    .join(components.as_path());
                replacement = Some(std::path::absolute(next).map_err(|e| e.to_string())?);
                break;
            }
        }
        match replacement {
            Some(next) => resolved = next,
            None => {
                return resolved
                    .to_str()
                    .map(str::to_owned)
                    .ok_or_else(|| "파일 경로가 올바른 Unicode가 아닙니다.".into());
            }
        }
    }
}

fn ordinary_path(path: &Path) -> Result<String, String> {
    let text = path
        .to_str()
        .ok_or("파일 경로가 올바른 Unicode가 아닙니다.")?;
    if let Some(unc) = text.strip_prefix(r"\\?\UNC\") {
        Ok(format!(r"\\{unc}"))
    } else {
        Ok(text.strip_prefix(r"\\?\").unwrap_or(text).to_owned())
    }
}

pub(crate) fn hash_file(path: &Path) -> Result<String, String> {
    let normalized: std::path::PathBuf = path.components().collect();
    let mut file = fs::File::open(normalized).map_err(|e| e.to_string())?;
    let mut digest = Sha256::new();
    let mut buffer = [0; 65536];
    loop {
        let count = file.read(&mut buffer).map_err(|e| e.to_string())?;
        if count == 0 {
            break;
        }
        digest.update(&buffer[..count]);
    }
    Ok(digest
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}
