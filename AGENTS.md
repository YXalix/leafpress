# Leafpress

Leptos (SSR + WASM) + Axum + SQLite blog engine.

## Commands

- Dev server: `cargo leptos watch`
- Build: `cargo leptos build --release`
- Check SSR: `cargo check --features ssr`
- Check WASM: `cargo check --target wasm32-unknown-unknown --features hydrate`
- Test: `cargo test --features ssr`

## Layout

- `src/` — server, API, pages, components, config
- `style/main.css` — styles
- `assets/` — embedded static assets (KaTeX, Mermaid, favicon)
- `deploy/install.sh` — server installer
- Config: `config.example.toml` (local `config.toml` is gitignored)

## Content & config

- Content: Markdown files in `content_dir` (default `content/`), hot-reloaded on change; typically a separate git repo synced via `/admin` or `content_pull_interval_secs`.
- Content repo guidance (owner accounts etc.): see `AGENTS.md` inside `content_dir` (local checkout: `/Users/nashzhou/code/leafpress-content/AGENTS.md`).
- Config file lookup: `$LEAFPRESS_CONFIG` → `./config.toml` → `~/.config/leafpress/config.toml`. Relative `content_dir` / `database` / `files_dir` paths resolve against the config file's directory (except `./config.toml`, which uses the working directory).
