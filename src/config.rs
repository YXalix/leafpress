use std::net::SocketAddr;
use std::path::PathBuf;

use leptos::prelude::LeptosOptions;
use serde::Deserialize;

#[derive(Clone, Debug, Deserialize)]
#[serde(default)]
pub struct Config {
    pub site_name: String,
    pub admin_password: String,
    pub content_dir: String,
    pub database: String,
    /// Seconds between built-in `git pull --ff-only` on content_dir; 0 disables.
    /// No-op when content_dir is not a git repo. Pulled changes hot-reload via the watcher.
    pub content_pull_interval_secs: u64,
    /// Proxy for git network ops (fetch/pull/push), e.g. "http://127.0.0.1:7890".
    /// Default None = direct connection (any http_proxy env inherited from the server
    /// process is explicitly disabled). Set when the remote is unreachable without a proxy.
    pub git_proxy: Option<String>,
    /// Public file-sharing directory: listed at /files, downloadable at /f/<name>.
    /// Fully decoupled from content_dir — no git, no admin, no database.
    pub files_dir: String,
    /// Upload/delete token for /f/<name> (PUT/DELETE with header `X-Upload-Token`).
    /// None/empty = uploads and deletes disabled; downloads and the listing stay public.
    pub files_upload_token: Option<String>,
    /// Upload size cap in MB; 0 = unlimited. Applied to PUT /f/<name> only.
    pub files_max_mb: u64,
    /// Typst executable used to build /resume.pdf. Bare names search PATH, then
    /// <leafpress binary dir>/bin/<name> (where deploy/install.sh installs it).
    pub typst_bin: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            site_name: "My Blog".into(),
            admin_password: "changeme".into(),
            content_dir: "content".into(),
            database: "site.db".into(),
            content_pull_interval_secs: 300,
            git_proxy: None,
            files_dir: "files".into(),
            files_upload_token: None,
            files_max_mb: 200,
            typst_bin: "typst".into(),
        }
    }
}

impl Config {
    /// Lookup order: $LEAFPRESS_CONFIG > ./config.toml > $XDG_CONFIG_HOME/leafpress/config.toml
    /// (~/.config/leafpress/config.toml). Falls back to ./config.toml when none exist, so
    /// load() reports "not found" as before and init keeps writing to the current directory.
    pub fn path() -> PathBuf {
        if let Some(p) = std::env::var_os("LEAFPRESS_CONFIG") {
            return PathBuf::from(p);
        }
        let local = PathBuf::from("config.toml");
        if local.exists() {
            return local;
        }
        Self::global_path().filter(|p| p.exists()).unwrap_or(local)
    }

    fn global_path() -> Option<PathBuf> {
        let base = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
        Some(base.join("leafpress").join("config.toml"))
    }

    pub fn load() -> Self {
        let path = Self::path();
        match std::fs::read_to_string(&path) {
            Ok(s) => match toml::from_str::<Config>(&s) {
                Ok(mut c) => {
                    c.anchor_to_config_dir(&path);
                    c
                }
                Err(e) => {
                    eprintln!("[config] failed to parse config.toml, using defaults: {e}");
                    Self::default()
                }
            },
            Err(_) => {
                eprintln!("[config] config.toml not found (searched $LEAFPRESS_CONFIG, ./config.toml, ~/.config/leafpress), using defaults");
                Self::default()
            }
        }
    }

    /// Resolves relative content_dir/database against the config file's directory, so the
    /// systemd service (pinned WorkingDirectory) and the CLI (run from any cwd) always see
    /// the same paths. No-op when the config path itself is relative (plain ./config.toml —
    /// the local dev case — keeps resolving against the working directory as before).
    pub(crate) fn anchor_to_config_dir(&mut self, config_path: &std::path::Path) {
        let Some(base) = config_path.parent().filter(|p| !p.as_os_str().is_empty()) else {
            return;
        };
        for p in [
            &mut self.content_dir,
            &mut self.database,
            &mut self.files_dir,
        ] {
            if !std::path::Path::new(p.as_str()).is_absolute() {
                *p = base.join(p.as_str()).to_string_lossy().into_owned();
            }
        }
    }
}

/// Leptos runtime config: does not rely on cargo-leptos compile-time env vars,
/// kept consistent with [package.metadata.leptos]; listen addr overridable via LEPTOS_SITE_ADDR.
pub fn leptos_options() -> LeptosOptions {
    let site_addr = std::env::var("LEPTOS_SITE_ADDR")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or_else(|| SocketAddr::from(([127, 0, 0, 1], 3000)));
    let reload_port = std::env::var("LEPTOS_RELOAD_PORT")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(3001);
    LeptosOptions::builder()
        .output_name("leafpress")
        .site_root("target/site")
        .site_addr(site_addr)
        .reload_port(reload_port)
        .build()
}
