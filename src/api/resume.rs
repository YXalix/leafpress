use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::OnceLock;
use std::time::Duration;

use axum::body::Body;
use axum::extract::State;
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use sha2::{Digest, Sha256};
use tokio::process::Command;

use crate::state::AppState;

const TYPST_TIMEOUT_SECS: u64 = 20;
const MAX_JSON_ARG_BYTES: usize = 100_000;

fn build_lock() -> &'static tokio::sync::Mutex<()> {
    static LOCK: OnceLock<tokio::sync::Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| tokio::sync::Mutex::new(()))
}

pub(crate) fn resolve_typst_bin(configured: &str) -> PathBuf {
    let configured = configured.trim();
    let p = Path::new(configured);
    if p.components().count() > 1 || p.is_absolute() {
        return p.to_path_buf();
    }
    if let Some(paths) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&paths) {
            let candidate = dir.join(configured);
            if candidate.is_file() {
                return candidate;
            }
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let bundled = dir.join("bin").join(configured);
            if bundled.is_file() {
                return bundled;
            }
        }
    }
    p.to_path_buf()
}

fn cache_dir(database: &str) -> PathBuf {
    Path::new(database)
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .map(|p| p.join("resume-cache"))
        .unwrap_or_else(|| std::env::temp_dir().join("leafpress-resume-cache"))
}

fn hash_file_metadata(hasher: &mut Sha256, label: &str, path: &Path) {
    hasher.update(label.as_bytes());
    hasher.update([0]);
    if let Ok(meta) = std::fs::metadata(path) {
        hasher.update(meta.len().to_le_bytes());
        if let Ok(t) = meta.modified() {
            if let Ok(d) = t.duration_since(std::time::UNIX_EPOCH) {
                hasher.update(d.as_secs().to_le_bytes());
                hasher.update(d.subsec_nanos().to_le_bytes());
            }
        }
    } else {
        hasher.update(b"missing");
    }
}

fn cache_key(payload: &str, resume_dir: &Path, typst_bin: &Path) -> String {
    let mut hasher = Sha256::new();
    hasher.update(b"leafpress-resume-typst-v2\0");
    hasher.update(payload.as_bytes());
    for file in ["main.typ", "template.typ"] {
        let path = resume_dir.join(file);
        hasher.update(file.as_bytes());
        match std::fs::read(&path) {
            Ok(bytes) => hasher.update(bytes),
            Err(_) => hasher.update(b"missing"),
        }
    }
    for sub in ["figures", "fonts"] {
        let dir = resume_dir.join(sub);
        let mut entries: Vec<_> = std::fs::read_dir(&dir)
            .into_iter()
            .flatten()
            .filter_map(Result::ok)
            .map(|e| e.path())
            .collect();
        entries.sort();
        for path in entries {
            let label = path
                .file_name()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            hash_file_metadata(&mut hasher, &label, &path);
        }
    }
    hash_file_metadata(&mut hasher, "typst-bin", typst_bin);
    format!("{:x}", hasher.finalize())
}

async fn run_typst(
    typst_bin: &Path,
    resume_dir: &Path,
    payload: &str,
    target: &Path,
) -> Result<(), String> {
    if payload.len() > MAX_JSON_ARG_BYTES {
        return Err(format!(
            "简历数据过大（{} KB），超过单次编译输入上限",
            payload.len() / 1024
        ));
    }
    if !resume_dir.join("main.typ").is_file() || !resume_dir.join("template.typ").is_file() {
        return Err(format!(
            "缺少 PDF 模板文件（{} 下需要 main.typ 和 template.typ）",
            resume_dir.display()
        ));
    }

    let tmp_out = target.with_extension("tmp.pdf");
    let _ = tokio::fs::remove_file(&tmp_out).await;
    let mut cmd = Command::new(typst_bin);
    cmd.arg("compile")
        .arg("--root")
        .arg(resume_dir)
        .arg("--font-path")
        .arg(resume_dir.join("fonts"))
        .arg("--input")
        .arg(format!("resume={payload}"))
        .arg(resume_dir.join("main.typ"))
        .arg(&tmp_out)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);

    let child = cmd.spawn().map_err(|e| {
        format!(
            "无法启动 Typst（{}）：{e}，请安装 Typst 或在 config.toml 配置 typst_bin",
            typst_bin.display()
        )
    })?;

    match tokio::time::timeout(
        Duration::from_secs(TYPST_TIMEOUT_SECS),
        child.wait_with_output(),
    )
    .await
    {
        Err(_) => {
            let _ = tokio::fs::remove_file(&tmp_out).await;
            Err(format!("Typst 编译超时（{TYPST_TIMEOUT_SECS}s）"))
        }
        Ok(Ok(output)) if output.status.success() => tokio::fs::rename(&tmp_out, target)
            .await
            .map_err(|e| format!("保存 PDF 缓存失败：{e}")),
        Ok(Ok(output)) => {
            let _ = tokio::fs::remove_file(&tmp_out).await;
            let stderr = String::from_utf8_lossy(&output.stderr);
            let msg: String = stderr.trim().chars().take(1500).collect();
            Err(format!("Typst 编译失败（{}）：{msg}", output.status))
        }
        Ok(Err(e)) => {
            let _ = tokio::fs::remove_file(&tmp_out).await;
            Err(format!("读取 Typst 输出失败：{e}"))
        }
    }
}

fn pdf_bytes_response(bytes: Vec<u8>, stale: bool) -> Response {
    let mut builder = Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "application/pdf")
        .header(
            header::CONTENT_DISPOSITION,
            "inline; filename=\"resume.pdf\"",
        )
        .header(header::CACHE_CONTROL, "no-cache");
    if stale {
        builder = builder.header("x-resume-stale", "1");
    }
    builder
        .body(Body::from(bytes))
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

fn text_response(status: StatusCode, msg: String) -> Response {
    Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, "text/plain; charset=utf-8")
        .header(header::CACHE_CONTROL, "no-cache")
        .body(Body::from(msg))
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

async fn stale_or_error(dir: &Path, err: &str) -> Response {
    eprintln!("[resume] {err}");
    let last_good = dir.join("last-good.pdf");
    if let Ok(bytes) = tokio::fs::read(&last_good).await {
        if !bytes.is_empty() {
            return pdf_bytes_response(bytes, true);
        }
    }
    text_response(
        StatusCode::SERVICE_UNAVAILABLE,
        format!("简历 PDF 暂时无法生成：{err}"),
    )
}

pub async fn resume_pdf(State(state): State<AppState>) -> Response {
    let (doc, resume_error) = {
        let index = state.index.read();
        (index.resume.clone(), index.resume_error.clone())
    };

    let dir = cache_dir(&state.config.database);
    if let Err(e) = tokio::fs::create_dir_all(&dir).await {
        return text_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("无法创建简历缓存目录：{e}"),
        );
    }

    let Some(doc) = doc else {
        if let Some(err) = resume_error {
            let _guard = build_lock().lock().await;
            return stale_or_error(&dir, &format!("简历内容格式有误：{err}")).await;
        }
        return text_response(
            StatusCode::NOT_FOUND,
            "未找到简历内容（pages/resume.md 缺失或被标记为 draft）".to_string(),
        );
    };

    let payload = match serde_json::to_string(&doc) {
        Ok(s) => s,
        Err(e) => {
            let _guard = build_lock().lock().await;
            return stale_or_error(&dir, &format!("简历数据序列化失败：{e}")).await;
        }
    };
    let content_dir = PathBuf::from(&state.config.content_dir);
    let resume_dir = content_dir.join("resume");
    let typst_bin = resolve_typst_bin(&state.config.typst_bin);
    let key = cache_key(&payload, &resume_dir, &typst_bin);
    let target = dir.join(format!("resume-{key}.pdf"));

    let _guard = build_lock().lock().await;
    if let Ok(bytes) = tokio::fs::read(&target).await {
        if !bytes.is_empty() {
            return pdf_bytes_response(bytes, false);
        }
    }

    if let Err(err) = run_typst(&typst_bin, &resume_dir, &payload, &target).await {
        return stale_or_error(&dir, &err).await;
    }

    let bytes = match tokio::fs::read(&target).await {
        Ok(b) if !b.is_empty() => b,
        Ok(_) => return stale_or_error(&dir, "Typst 生成了空文件").await,
        Err(e) => return stale_or_error(&dir, &format!("读取生成的 PDF 失败：{e}")).await,
    };

    let last_good_tmp = dir.join("last-good.tmp.pdf");
    if tokio::fs::write(&last_good_tmp, &bytes).await.is_ok() {
        let _ = tokio::fs::rename(&last_good_tmp, dir.join("last-good.pdf")).await;
    }

    if let Ok(mut entries) = tokio::fs::read_dir(&dir).await {
        while let Ok(Some(entry)) = entries.next_entry().await {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            if path != target && name.starts_with("resume-") && name.ends_with(".pdf") {
                let _ = tokio::fs::remove_file(path).await;
            }
        }
    }

    pdf_bytes_response(bytes, false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cache_dir_is_next_to_database() {
        assert_eq!(
            cache_dir("/opt/leafpress/data/site.db"),
            PathBuf::from("/opt/leafpress/data/resume-cache")
        );
        assert_eq!(
            cache_dir("site.db"),
            std::env::temp_dir().join("leafpress-resume-cache")
        );
    }
}
