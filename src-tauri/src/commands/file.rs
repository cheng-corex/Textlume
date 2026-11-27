use serde::{Deserialize, Serialize};
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::Path;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

fn recent_files_path() -> PathBuf {
    let mut dir = dirs_next().unwrap_or_else(|| PathBuf::from("."));
    dir.push("textlume-recent.json");
    dir
}

fn dirs_next() -> Option<PathBuf> {
    std::env::var("APPDATA")
        .ok()
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var("HOME").ok().map(|h| {
                let mut p = PathBuf::from(h);
                p.push(".config");
                p
            })
        })
}

#[tauri::command]
pub fn get_recent_files() -> Result<Vec<String>, String> {
    let path = recent_files_path();
    if !path.exists() {
        return Ok(Vec::new());
    }
    let content = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
    serde_json::from_str(&content).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn add_recent_file(file_path: String) -> Result<Vec<String>, String> {
    let path = recent_files_path();
    let mut recent: Vec<String> = if path.exists() {
        let content = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
        serde_json::from_str(&content).unwrap_or_default()
    } else {
        Vec::new()
    };

    // Remove duplicate and add to front
    recent.retain(|f| f != &file_path);
    recent.insert(0, file_path);

    // Keep only last 20
    recent.truncate(20);

    let json = serde_json::to_string_pretty(&recent).map_err(|e| e.to_string())?;
    std::fs::write(&path, &json).map_err(|e| e.to_string())?;

    Ok(recent)
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileInfo {
    pub content: String,
    pub path: String,
    pub encoding: String,
    pub line_ending: String,
    pub file_size: u64,
    pub language_id: String,
    pub last_modified_at: u64,
    pub is_readonly: bool,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileMetadata {
    pub last_modified_at: u64,
    pub file_size: u64,
    pub is_readonly: bool,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavePayload {
    pub path: String,
    pub content: String,
    pub encoding: String,
    pub line_ending: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveResult {
    pub last_modified_at: u64,
    pub file_size: u64,
}

/// Guess language from file extension
fn guess_language(path: &str) -> &'static str {
    let ext = Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();

    match ext.as_str() {
        "js" | "mjs" => "javascript",
        "jsx" => "jsx",
        "ts" | "mts" => "typescript",
        "tsx" => "tsx",
        "json" => "json",
        "html" | "htm" => "html",
        "css" => "css",
        "py" => "python",
        "rs" => "rust",
        "md" => "markdown",
        "xml" | "svg" => "xml",
        "yaml" | "yml" => "yaml",
        "sql" => "sql",
        "go" => "go",
        "java" => "java",
        "c" | "h" => "c",
        "cpp" | "hpp" | "cc" => "cpp",
        "cs" => "csharp",
        "php" => "php",
        "rb" => "ruby",
        "swift" => "swift",
        "kt" | "kts" => "kotlin",
        "sh" | "bash" => "shell",
        "ps1" => "powershell",
        "bat" | "cmd" => "batch",
        "ini" | "cfg" => "ini",
        "env" => "dotenv",
        "toml" => "toml",
        "dockerfile" => "dockerfile",
        "csv" => "csv",
        "vcf" => "vcard",
        "log" => "log",
        "diff" | "patch" => "diff",
        _ => "plaintext",
    }
}

/// Detect line ending from content
fn detect_line_ending(content: &str) -> &'static str {
    if content.contains("\r\n") {
        "CRLF"
    } else if content.contains('\r') {
        "CR"
    } else {
        "LF"
    }
}

fn normalize_line_endings(content: &str) -> std::borrow::Cow<'_, str> {
    if content.contains('\r') {
        content.replace("\r\n", "\n").replace('\r', "\n").into()
    } else {
        content.into()
    }
}

fn detect_bomless_utf16(bytes: &[u8]) -> Option<(&'static encoding_rs::Encoding, &'static str)> {
    if bytes.len() % 2 != 0 {
        return None;
    }
    // ASCII text in UTF-16 has a zero byte consistently on the high-byte side.
    // Require several aligned units before overriding the normal UTF-8 fallback.
    let ascii_text = |byte: u8| matches!(byte, b'\t' | b'\r' | b'\n' | b' '..=b'~');
    let mut le = 0;
    let mut be = 0;
    for pair in bytes.chunks_exact(2).take(512) {
        le += usize::from(pair[1] == 0 && ascii_text(pair[0]));
        be += usize::from(pair[0] == 0 && ascii_text(pair[1]));
    }
    if le >= 4 && le > 4 * be {
        Some((encoding_rs::UTF_16LE, "utf-16le-no-bom"))
    } else if be >= 4 && be > 4 * le {
        Some((encoding_rs::UTF_16BE, "utf-16be-no-bom"))
    } else {
        None
    }
}

fn decode_content(bytes: &[u8]) -> (String, String) {
    for (bom, decoder, id) in [
        (b"\xEF\xBB\xBF".as_slice(), encoding_rs::UTF_8, "utf-8-bom"),
        (b"\xFF\xFE".as_slice(), encoding_rs::UTF_16LE, "utf-16le-bom"),
        (b"\xFE\xFF".as_slice(), encoding_rs::UTF_16BE, "utf-16be-bom"),
    ] {
        if let Some(content) = bytes.strip_prefix(bom) {
            let (text, _) = decoder.decode_without_bom_handling(content);
            return (text.into_owned(), id.to_owned());
        }
    }
    if let Some((decoder, id)) = detect_bomless_utf16(bytes) {
        if let Some(text) = decoder.decode_without_bom_handling_and_without_replacement(bytes) {
            return (text.into_owned(), id.to_owned());
        }
    }
    if let Ok(text) = std::str::from_utf8(bytes) {
        return (text.to_owned(), "utf-8".to_owned());
    }
    let (text, had_errors) = encoding_rs::GBK.decode_without_bom_handling(bytes);
    if !had_errors {
        return (text.into_owned(), "gbk".to_owned());
    }
    let (text, _) = encoding_rs::WINDOWS_1252.decode_without_bom_handling(bytes);
    (text.into_owned(), "latin1".to_owned())
}

#[tauri::command]
pub fn open_file(path: String) -> Result<FileInfo, String> {
    let p = Path::new(&path);

    if !p.exists() {
        return Err(format!("文件不存在: {}", path));
    }

    let metadata = std::fs::metadata(&path).map_err(|e| e.to_string())?;
    let file_size = metadata.len();
    let is_readonly = metadata.permissions().readonly();

    let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
    let (content, encoding) = decode_content(&bytes);
    let line_ending = detect_line_ending(&content).to_owned();
    // Normalize content to LF so CodeMirror doesn't treat line-ending conversion as a change
    let content = normalize_line_endings(&content).into_owned();
    let language_id = guess_language(&path);

    let last_modified_at = metadata
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);

    Ok(FileInfo {
        content,
        path: path.clone(),
        encoding,
        line_ending,
        file_size,
        language_id: language_id.to_string(),
        last_modified_at,
        is_readonly,
    })
}

fn encode_content(content: &str, encoding: &str) -> Result<Vec<u8>, String> {
    let bytes = match encoding {
        "utf-8-bom" => {
            [b"\xEF\xBB\xBF".as_slice(), content.as_bytes()].concat()
        }
        "utf-16le" | "utf-16le-bom" | "utf-16le-no-bom" => {
            let bom = (encoding != "utf-16le-no-bom").then_some(0xFEFF);
            bom.into_iter().chain(content.encode_utf16()).flat_map(u16::to_le_bytes).collect()
        }
        "utf-16be" | "utf-16be-bom" | "utf-16be-no-bom" => {
            let bom = (encoding != "utf-16be-no-bom").then_some(0xFEFF);
            bom.into_iter().chain(content.encode_utf16()).flat_map(u16::to_be_bytes).collect()
        }
        "gbk" | "latin1" => {
            let encoder = if encoding == "gbk" { encoding_rs::GBK } else { encoding_rs::WINDOWS_1252 };
            let (encoded, _, had_errors) = encoder.encode(content);
            if had_errors {
                return Err(format!("当前编码 {} 无法保存部分字符，请选择 Unicode 编码", encoding));
            }
            encoded.into_owned()
        }
        _ => content.as_bytes().to_vec(),
    };
    Ok(bytes)
}

#[tauri::command]
pub fn save_file(payload: SavePayload) -> Result<SaveResult, String> {
    let normalized = normalize_line_endings(&payload.content);
    let content = match payload.line_ending.as_str() {
        "CRLF" => normalized.replace('\n', "\r\n").into(),
        "CR" => normalized.replace('\n', "\r").into(),
        _ => normalized,
    };
    let final_bytes = encode_content(&content, &payload.encoding)?;

    let path = Path::new(&payload.path);
    let existing_metadata = fs::metadata(path).ok();
    let same_bytes = existing_metadata.as_ref().is_some_and(|metadata| {
        metadata.len() == final_bytes.len() as u64
            && fs::read(path).is_ok_and(|existing| existing == final_bytes)
    });
    if !same_bytes {
        // Write next to the target so the rename can replace it atomically.
        let temp_path = session_temp_path(path);
        let mut temp = OpenOptions::new().write(true).create_new(true).open(&temp_path)
            .map_err(|e| format!("保存失败: {}", e))?;
        let written = temp.write_all(&final_bytes);
        drop(temp);
        if let Err(error) = written.and_then(|()| fs::rename(&temp_path, path)) {
            let _ = fs::remove_file(&temp_path);
            return Err(format!("保存失败: {}", error));
        }
    }

    let saved_metadata = fs::metadata(path).map_err(|e| format!("保存失败: {}", e))?;
    let last_modified_at = saved_metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or(0);

    Ok(SaveResult { last_modified_at, file_size: saved_metadata.len() })
}

#[derive(Debug, Serialize, Deserialize)]
pub struct DirEntry {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub size: u64,
}

#[tauri::command]
pub fn list_directory(path: String) -> Result<Vec<DirEntry>, String> {
    let p = std::path::Path::new(&path);
    if !p.is_dir() {
        return Err(format!("不是目录: {}", path));
    }

    let mut entries = Vec::new();
    let mut dir = std::fs::read_dir(p).map_err(|e| format!("读取目录失败: {}", e))?;

    while let Some(Ok(entry)) = dir.next() {
        let name = entry.file_name().to_string_lossy().to_string();
        // Skip hidden files
        if name.starts_with('.') {
            continue;
        }
        let md = entry.metadata().ok();
        let is_dir = md.as_ref().map(|m| m.is_dir()).unwrap_or(false);
        let size = md.map(|m| m.len()).unwrap_or(0);
        let full_path = entry.path().to_string_lossy().to_string();

        entries.push(DirEntry {
            name,
            path: full_path,
            is_dir,
            size,
        });
    }

    // Directories first, then files
    entries.sort_by(|a, b| {
        if a.is_dir != b.is_dir {
            b.is_dir.cmp(&a.is_dir)
        } else {
            a.name.to_lowercase().cmp(&b.name.to_lowercase())
        }
    });

    Ok(entries)
}

#[tauri::command]
pub fn rename_file(old_path: String, new_name: String) -> Result<String, String> {
    let p = std::path::Path::new(&old_path);
    let parent = p.parent().ok_or("无法获取父目录")?;
    let new_path = parent.join(&new_name);

    if new_path.exists() {
        return Err(format!("文件已存在: {}", new_name));
    }

    std::fs::rename(&old_path, &new_path).map_err(|e| format!("重命名失败: {}", e))?;
    Ok(new_path.to_string_lossy().to_string())
}

#[tauri::command]
pub fn create_file(path: String) -> Result<(), String> {
    let p = std::path::Path::new(&path);
    if p.exists() {
        return Err(format!("文件已存在: {}", path));
    }
    // Ensure parent directory exists
    if let Some(parent) = p.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("创建目录失败: {}", e))?;
    }
    std::fs::write(p, "").map_err(|e| format!("创建文件失败: {}", e))?;
    Ok(())
}

#[tauri::command]
pub fn create_directory(path: String) -> Result<(), String> {
    let p = std::path::Path::new(&path);
    if p.exists() {
        return Err(format!("已存在: {}", path));
    }
    std::fs::create_dir_all(p).map_err(|e| format!("创建目录失败: {}", e))?;
    Ok(())
}

#[tauri::command]
pub fn delete_file_or_dir(path: String) -> Result<(), String> {
    let p = std::path::Path::new(&path);
    if !p.exists() {
        return Err(format!("文件不存在: {}", path));
    }
    if p.is_dir() {
        std::fs::remove_dir_all(p).map_err(|e| format!("删除目录失败: {}", e))?;
    } else {
        std::fs::remove_file(p).map_err(|e| format!("删除文件失败: {}", e))?;
    }
    Ok(())
}

/// Copy a file or directory into a target directory
#[tauri::command]
pub fn copy_file_or_dir(src_path: String, dest_dir: String) -> Result<String, String> {
    let src = std::path::Path::new(&src_path);
    let dest = std::path::Path::new(&dest_dir);

    if !src.exists() {
        return Err(format!("源路径不存在: {}", src_path));
    }
    if !dest.is_dir() {
        return Err(format!("目标不是目录: {}", dest_dir));
    }

    let file_name = src.file_name().ok_or("无法获取文件名")?;
    let new_path = dest.join(file_name);

    if new_path.exists() {
        return Err(format!("目标已存在同名文件: {}", file_name.to_string_lossy()));
    }

    if src.is_dir() {
        copy_dir_recursive(src, &new_path).map_err(|e| format!("复制目录失败: {}", e))?;
    } else {
        std::fs::copy(src, &new_path).map_err(|e| format!("复制文件失败: {}", e))?;
    }
    Ok(new_path.to_string_lossy().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_line_endings() {
        assert_eq!(detect_line_ending("a\nb"), "LF");
        assert_eq!(detect_line_ending("a\r\nb"), "CRLF");
        assert_eq!(detect_line_ending("a\rb"), "CR");
    }

    #[test]
    fn decodes_bom_and_utf8() {
        assert_eq!(decode_content(b"hello"), ("hello".to_string(), "utf-8".to_string()));
        assert_eq!(decode_content(&[0xEF, 0xBB, 0xBF, b'h']), ("h".to_string(), "utf-8-bom".to_string()));
        assert_eq!(decode_content(b"\xFF\xFEh\x00"), ("h".to_string(), "utf-16le-bom".to_string()));
        assert_eq!(decode_content(b"\xFE\xFF\x00h"), ("h".to_string(), "utf-16be-bom".to_string()));
        assert_eq!(decode_content(b"\xEF\xBB\xBF\xEF\xBB\xBF"), ("\u{feff}".to_owned(), "utf-8-bom".to_owned()));
    }

    #[test]
    fn guesses_common_languages() {
        assert_eq!(guess_language("app.tsx"), "tsx");
        assert_eq!(guess_language("README.MD"), "markdown");
        assert_eq!(guess_language("unknown.custom"), "plaintext");
    }

    #[test]
    fn detects_vcard_after_renaming() {
        let original = session_temp_path(&std::env::temp_dir().join("textlume-vcard"));
        let path_in = |path: &Path| path.to_string_lossy().into_owned();
        fs::write(&original, "BEGIN:VCARD\nVERSION:4.0\nFN:Jane Doe\nEND:VCARD\n").unwrap();
        assert_eq!(open_file(path_in(&original)).unwrap().language_id, "plaintext");
        let renamed_name = original.with_extension("VCF");
        let renamed = rename_file(
            path_in(&original),
            renamed_name.file_name().unwrap().to_string_lossy().into_owned(),
        ).unwrap();
        assert_eq!(open_file(renamed.clone()).unwrap().language_id, "vcard");
        assert_eq!(guess_language("contact.vcf"), "vcard");
        assert_eq!(guess_language("vcf"), "plaintext");
        assert_eq!(guess_language(".vcf"), "plaintext");
        assert_eq!(guess_language("contact.vcf.bak"), "plaintext");
        fs::remove_file(renamed).unwrap();
    }

    #[test]
    fn opens_and_saves_vcard_samples_without_rewriting_fields() {
        const V21: &str = "BEGIN:VCARD\nVERSION:2.1\nN;CHARSET=GBK;ENCODING=QUOTED-PRINTABLE:=D5=C5;=C8=FD;;;\nFN:张三\nTEL;CELL:+86-10-5550-0101\nEND:VCARD\n";
        const V30: &str = "BEGIN:VCARD\nVERSION:3.0\nN:Doe;Jane;;;\nFN:Jane Doe\nTEL;TYPE=HOME:+1-202-555-0142\nitem1.TEL;TYPE=CELL:+1-202-555-0143\nEMAIL:jane@example.test\nADR:;;123 Main St;Example City;;;US\nNOTE:First line\\nSecond line: with a comma\\, and a semicolon\\;\n folded continuation\nX-ORIGIN:Legacy\nEND:VCARD\n";
        const V40: &str = "BEGIN:VCARD\nVERSION:4.0\nFN:李雷\nTEL;VALUE=uri:tel:+86-10-5550-0102\nURL:https://example.test:8443/contact\nNOTE:会议 😀\n\t续行\nEND:VCARD\n";
        let multiple = format!("{V30}{V40}");
        let cases = [
            (multiple.as_str(), "utf-8"),
            (multiple.as_str(), "utf-8-bom"),
            (V21, "gbk"),
            (multiple.as_str(), "utf-16le-bom"),
            (multiple.as_str(), "utf-16be-bom"),
            (multiple.as_str(), "utf-16le-no-bom"),
            (multiple.as_str(), "utf-16be-no-bom"),
        ];
        for (content, encoding) in cases {
            for (line_ending, separator) in [("LF", "\n"), ("CRLF", "\r\n"), ("CR", "\r")] {
                let fixture = |content: &str| -> Vec<u8> {
                let raw = content.replace('\n', separator);
                match encoding {
                    "utf-8-bom" => [b"\xEF\xBB\xBF".as_slice(), raw.as_bytes()].concat(),
                    "gbk" => {
                        let (before, after) = raw.split_once("张三").unwrap();
                        [before.as_bytes(), b"\xD5\xC5\xC8\xFD", after.as_bytes()].concat()
                    }
                    "utf-16le-bom" | "utf-16le-no-bom" => {
                        let prefix: &[u8] = if encoding == "utf-16le-bom" { b"\xFF\xFE" } else { b"" };
                        prefix.iter().copied().chain(raw.encode_utf16().flat_map(u16::to_le_bytes)).collect()
                    }
                    "utf-16be-bom" | "utf-16be-no-bom" => {
                        let prefix: &[u8] = if encoding == "utf-16be-bom" { b"\xFE\xFF" } else { b"" };
                        prefix.iter().copied().chain(raw.encode_utf16().flat_map(u16::to_be_bytes)).collect()
                    }
                    _ => raw.into_bytes(),
                }
                };
                let path = session_temp_path(&std::env::temp_dir().join("textlume-encoding")).with_extension("vcf");
                let file_path = path.to_string_lossy().into_owned();
                let original = fixture(content);
                fs::write(&path, &original).unwrap();
                let modified = fs::metadata(&path).unwrap().modified().unwrap();
                let opened = open_file(file_path.clone()).unwrap();
                assert_eq!(opened.content, content);
                assert_eq!(opened.encoding, encoding);
                assert_eq!(opened.line_ending, line_ending);
                assert_eq!(opened.language_id, "vcard");

                let save = |content: String| {
                    save_file(SavePayload {
                        path: file_path.clone(),
                        content,
                        encoding: opened.encoding.clone(),
                        line_ending: opened.line_ending.clone(),
                    }).unwrap();
                };
                save(opened.content.clone());
                assert_eq!(fs::read(&path).unwrap(), original);
                assert_eq!(fs::metadata(&path).unwrap().modified().unwrap(), modified);

                let edited = opened.content.replacen("END:VCARD", "X-EDIT:Changed:verified\nEND:VCARD", 1);
                save(edited.clone());
                assert_eq!(fs::read(&path).unwrap(), fixture(&edited));
                let reopened = open_file(file_path).unwrap();
                assert_eq!(reopened.content, edited);
                assert_eq!(reopened.language_id, "vcard");
                assert_eq!(reopened.encoding, encoding);
                assert_eq!(reopened.line_ending, line_ending);
                fs::remove_file(path).unwrap();
            }
        }
    }

    #[test]
    fn utf16_byte_order_keeps_unicode_units_with_newline_byte_values() {
        let input = "\u{0D00}\u{010A}😀\r\n";
        assert_eq!(encode_content(input, "utf-16le-bom").unwrap(),
            b"\xFF\xFE\x00\x0D\x0A\x01\x3D\xD8\x00\xDE\x0D\x00\x0A\x00");
        assert_eq!(encode_content(input, "utf-16be-bom").unwrap(),
            b"\xFE\xFF\x0D\x00\x01\x0A\xD8\x3D\xDE\x00\x00\x0D\x00\x0A");
        assert_eq!(detect_line_ending("\u{0D00}\u{010A}"), "LF");
    }

    #[test]
    fn rejects_unrepresentable_text_before_touching_the_file() {
        let path = session_temp_path(&std::env::temp_dir().join("textlume-gbk"));
        let original = b"FN:\xD5\xC5\xC8\xFD\r\n";
        fs::write(&path, original).unwrap();
        let result = save_file(SavePayload {
            path: path.to_string_lossy().into_owned(),
            content: "FN:张三 😀\n".to_owned(),
            encoding: "gbk".to_owned(),
            line_ending: "CRLF".to_owned(),
        });
        assert!(result.is_err());
        assert_eq!(fs::read(&path).unwrap(), original);
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn saves_content_and_reports_size() {
        let path = std::env::temp_dir().join(format!("textlume-file-test-{}.txt", std::process::id()));
        let payload = SavePayload {
            path: path.to_string_lossy().into_owned(),
            content: "a\nb".to_string(),
            encoding: "utf-8".to_string(),
            line_ending: "CRLF".to_string(),
        };
        let result = save_file(payload).expect("save should succeed");
        assert_eq!(std::fs::read(&path).expect("file should exist"), b"a\r\nb");
        assert_eq!(result.file_size, 4);
        let second_result = save_file(SavePayload {
            path: path.to_string_lossy().into_owned(),
            content: "updated".to_string(),
            encoding: "utf-8".to_string(),
            line_ending: "LF".to_string(),
        }).expect("saving the same file again should succeed");
        assert_eq!(std::fs::read(&path).expect("updated file should exist"), b"updated");
        assert_eq!(second_result.file_size, 7);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn file_response_fields_match_frontend_contract() {
        let save = serde_json::to_value(SaveResult { last_modified_at: 123, file_size: 4 }).unwrap();
        assert_eq!(save["lastModifiedAt"], 123);
        assert_eq!(save["fileSize"], 4);

        let metadata = serde_json::to_value(FileMetadata { last_modified_at: 123, file_size: 4, is_readonly: false }).unwrap();
        assert_eq!(metadata["lastModifiedAt"], 123);
        assert_eq!(metadata["fileSize"], 4);
        assert_eq!(metadata["isReadonly"], false);

        let file = serde_json::to_value(FileInfo {
            content: String::new(), path: String::new(), encoding: "utf-8".to_string(),
            line_ending: "LF".to_string(), file_size: 4, language_id: "plaintext".to_string(),
            last_modified_at: 123, is_readonly: false,
        }).unwrap();
        assert_eq!(file["lineEnding"], "LF");
        assert_eq!(file["fileSize"], 4);
        assert_eq!(file["languageId"], "plaintext");
        assert_eq!(file["lastModifiedAt"], 123);
        assert_eq!(file["isReadonly"], false);
    }
}

#[tauri::command]
pub fn get_file_metadata(path: String) -> Result<FileMetadata, String> {
    let metadata = std::fs::metadata(&path).map_err(|e| e.to_string())?;
    let last_modified_at = metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or(0);
    Ok(FileMetadata {
        last_modified_at,
        file_size: metadata.len(),
        is_readonly: metadata.permissions().readonly(),
    })
}

/// Move a file or directory into a target directory
#[tauri::command]
pub fn move_file_or_dir(src_path: String, dest_dir: String) -> Result<String, String> {
    let src = std::path::Path::new(&src_path);
    let dest = std::path::Path::new(&dest_dir);

    if !src.exists() {
        return Err(format!("源路径不存在: {}", src_path));
    }
    if !dest.is_dir() {
        return Err(format!("目标不是目录: {}", dest_dir));
    }

    let file_name = src.file_name().ok_or("无法获取文件名")?;
    let new_path = dest.join(file_name);

    if new_path.exists() {
        return Err(format!("目标已存在同名文件: {}", file_name.to_string_lossy()));
    }

    // Try rename first (fast, works on same drive/filesystem)
    match std::fs::rename(src, &new_path) {
        Ok(_) => Ok(new_path.to_string_lossy().to_string()),
        Err(_) => {
            // Cross-drive: copy then delete
            if src.is_dir() {
                copy_dir_recursive(src, &new_path).map_err(|e| format!("跨盘移动失败: {}", e))?;
                std::fs::remove_dir_all(src).map_err(|e| format!("删除源目录失败: {}", e))?;
            } else {
                std::fs::copy(src, &new_path).map_err(|e| format!("跨盘复制失败: {}", e))?;
                std::fs::remove_file(src).map_err(|e| format!("删除源文件失败: {}", e))?;
            }
            Ok(new_path.to_string_lossy().to_string())
        }
    }
}

fn copy_dir_recursive(src: &std::path::Path, dest: &std::path::Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dest)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let src_path = entry.path();
        let dest_path = dest.join(entry.file_name());
        if src_path.is_dir() {
            copy_dir_recursive(&src_path, &dest_path)?;
        } else {
            std::fs::copy(&src_path, &dest_path)?;
        }
    }
    Ok(())
}

/// Get and clear files passed via command-line args (double-click / file association)
#[tauri::command]
pub fn get_startup_files() -> Vec<String> {
    let startup_file = std::env::temp_dir().join("textlume.startup");
    if let Ok(content) = std::fs::read_to_string(&startup_file) {
        let _ = std::fs::remove_file(&startup_file);
        content.lines().map(|s| s.to_string()).filter(|s| !s.is_empty()).collect()
    } else {
        Vec::new()
    }
}

fn session_file_path() -> PathBuf {
    let mut dir = dirs_next().unwrap_or_else(|| PathBuf::from("."));
    dir.push("textlume-session.json");
    dir
}

fn session_temp_path(file_path: &Path) -> PathBuf {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or_default();
    let process_id = std::process::id();
    let file_name = file_path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("session.json");
    file_path.with_file_name(format!(".{file_name}.{process_id}.{stamp}.tmp"))
}

fn atomic_replace_session(temp_path: &Path, file_path: &Path) -> io::Result<()> {
    #[cfg(not(windows))]
    {
        fs::rename(temp_path, file_path)
    }

    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        use std::ptr::{null, null_mut};

        const REPLACEFILE_WRITE_THROUGH: u32 = 0x00000001;
        const MOVEFILE_WRITE_THROUGH: u32 = 0x00000008;

        fn wide_path(path: &Path) -> Vec<u16> {
            path.as_os_str()
                .encode_wide()
                .chain(std::iter::once(0))
                .collect()
        }

        let temp_wide = wide_path(temp_path);
        let file_wide = wide_path(file_path);
        let replaced = unsafe {
            if file_path.exists() {
                ReplaceFileW(
                    file_wide.as_ptr(),
                    temp_wide.as_ptr(),
                    null(),
                    REPLACEFILE_WRITE_THROUGH,
                    null_mut(),
                    null_mut(),
                )
            } else {
                MoveFileExW(
                    temp_wide.as_ptr(),
                    file_wide.as_ptr(),
                    MOVEFILE_WRITE_THROUGH,
                )
            }
        };
        if replaced == 0 {
            Err(io::Error::last_os_error())
        } else {
            Ok(())
        }
    }
}

#[cfg(windows)]
#[link(name = "kernel32")]
unsafe extern "system" {
    fn MoveFileExW(existing_file_name: *const u16, new_file_name: *const u16, flags: u32) -> i32;
    fn ReplaceFileW(
        replaced_file_name: *const u16,
        replacement_file_name: *const u16,
        backup_file_name: *const u16,
        replace_flags: u32,
        exclude: *mut std::ffi::c_void,
        reserved: *mut std::ffi::c_void,
    ) -> i32;
}

fn atomic_write_session(file_path: &Path, contents: &str) -> io::Result<()> {
    let temp_path = session_temp_path(file_path);
    let result = (|| {
        let mut temp_file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp_path)?;
        temp_file.write_all(contents.as_bytes())?;
        temp_file.sync_all()?;
        drop(temp_file);
        atomic_replace_session(&temp_path, file_path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temp_path);
    }
    result
}

#[derive(Debug, serde::Serialize, serde::Deserialize, Default)]
pub struct SessionCursor {
    pub line: u32,
    pub col: u32,
}

#[derive(Debug, serde::Serialize, serde::Deserialize, Default)]
pub struct SessionSelection {
    pub anchor: u64,
    pub head: u64,
}

#[derive(Debug, serde::Serialize, serde::Deserialize, Default)]
pub struct SessionFile {
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pinned: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub encoding: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line_ending: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cursor: Option<SessionCursor>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub selection: Option<SessionSelection>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scroll_top: Option<f64>,
}

#[derive(Debug, serde::Serialize, serde::Deserialize, Default)]
pub struct SessionData {
    #[serde(default)]
    pub files: Vec<SessionFile>,
    #[serde(default)]
    pub active_path: Option<String>,
}

/// Save open files and their editor state so they can be restored on next launch
#[tauri::command]
pub fn save_session_files(session: SessionData) -> Result<(), String> {
    let session_path = session_file_path();
    let json = serde_json::to_string(&session).map_err(|e| e.to_string())?;
    atomic_write_session(&session_path, &json).map_err(|e| e.to_string())
}

/// Get previously open files and editor state for session restore.
/// Older versions stored a plain string array, so keep that format readable.
#[tauri::command]
pub fn get_session_files() -> SessionData {
    let session_path = session_file_path();
    if let Ok(content) = std::fs::read_to_string(&session_path) {
        let _ = std::fs::remove_file(&session_path);
        if let Ok(session) = serde_json::from_str::<SessionData>(&content) {
            return session;
        }
        if let Ok(file_paths) = serde_json::from_str::<Vec<String>>(&content) {
            return SessionData {
                files: file_paths.into_iter().map(|path| SessionFile { path, ..Default::default() }).collect(),
                ..Default::default()
            };
        }
        SessionData::default()
    } else {
        SessionData::default()
    }
}

/// Reveal a file or folder in the system file manager
#[tauri::command]
pub fn reveal_in_explorer(path: String) -> Result<(), String> {
    let p = std::path::Path::new(&path);
    if !p.exists() {
        return Err(format!("路径不存在: {}", path));
    }
    if p.is_dir() {
        std::process::Command::new("explorer")
            .arg(p)
            .spawn()
            .map_err(|e| format!("打开失败: {}", e))?;
    } else {
        std::process::Command::new("explorer")
            .arg("/select,")
            .arg(p)
            .spawn()
            .map_err(|e| format!("打开失败: {}", e))?;
    }
    Ok(())
}
