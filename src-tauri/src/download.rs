use std::{
    fs::{self, OpenOptions},
    io::{ErrorKind, Write},
    path::Path,
};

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
        let result = async {
            while let Some(chunk) = res.chunk().await.map_err(|_| "附件下载中断")? {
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
