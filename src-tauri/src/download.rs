use std::{
    fs::{self, OpenOptions},
    io::{ErrorKind, Write},
    path::Path,
};

const MAX_ATTACHMENT_BYTES: u64 = 100 * 1024 * 1024;

fn clean(raw: &str) -> String {
    let s: String = raw
        .chars()
        .take(120)
        .map(|c| {
            if c.is_control() || "<>:\"/\\|?*".contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect();
    let s = s.replace("..", "_");
    let s = s.trim_matches([' ', '.']);
    if s.is_empty() {
        return "attachment".into();
    }
    let stem = s.split('.').next().unwrap_or("").trim_end().to_uppercase();
    if matches!(
        stem.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) || ["COM", "LPT"].iter().any(|p| {
        stem.strip_prefix(*p)
            .is_some_and(|n| n.chars().count() == 1 && "0123456789¹²³".contains(n))
    }) {
        format!("_{s}")
    } else {
        s.into()
    }
}

pub async fn save(
    dir: &Path,
    filename: &str,
    mut res: reqwest::Response,
) -> Result<String, String> {
    if res
        .content_length()
        .is_some_and(|n| n > MAX_ATTACHMENT_BYTES)
    {
        return Err("附件体积超过 100 MB 安全上限，已中止下载".into());
    }
    let name = clean(filename);
    let stem = Path::new(&name)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("attachment");
    let ext = Path::new(&name)
        .extension()
        .map(|s| format!(".{}", s.to_string_lossy()))
        .unwrap_or_default();
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    for n in 0..10000 {
        let path = dir.join(if n == 0 {
            name.clone()
        } else {
            format!("{stem} ({n}){ext}")
        });
        let mut file = match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(f) => f,
            Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.to_string()),
        };
        let mut written: u64 = 0;
        let result = async {
            while let Some(chunk) = res.chunk().await.map_err(|_| "附件下载中断")? {
                written = written.saturating_add(chunk.len() as u64);
                if written > MAX_ATTACHMENT_BYTES {
                    return Err("附件体积超过 100 MB 安全上限，已中止下载".to_string());
                }
                file.write_all(&chunk).map_err(|e| e.to_string())?;
            }
            file.sync_all().map_err(|e| e.to_string())
        }
        .await;
        drop(file);
        if let Err(e) = result {
            let _ = fs::remove_file(path);
            return Err(e);
        }
        return Ok(path.display().to_string());
    }
    Err("下载目录中同名文件过多".into())
}

#[cfg(test)]
mod tests {
    use super::clean;

    #[test]
    fn sanitizes_traversal_control_and_windows_reserved_names() {
        assert_eq!(clean("../../etc/passwd"), "____etc_passwd");
        assert_eq!(clean("CON"), "_CON");
        assert_eq!(clean("nul.txt"), "_nul.txt");
        assert_eq!(clean("COM1.pdf"), "_COM1.pdf");
        assert_eq!(clean("LPT¹.dat"), "_LPT¹.dat");
        assert_eq!(clean("  . .  "), "attachment");
        assert_eq!(clean("report:2026?.pdf"), "report_2026_.pdf");
    }
}
