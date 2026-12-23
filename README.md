# Leafpress

A full-stack Rust blog engine — **Leptos** (SSR + WASM hydration) + **Axum** + **SQLite**, shipped as a single self-updating binary. The server never compiles anything.

- Markdown as content — hot-reload on every change, no restart
- `/admin` console: git sync (status, auto pull, per-file staging, commit+push, dual-pane diff with inline editing) plus shared-file management (list + delete)
- Comments / likes in a single SQLite file; light/dark theme toggle
- Public file drop: a browsable `files_dir` (subdirectories included) listed at `/files`, downloadable at `/f/<rel path>` — token-gated `curl -T` uploads, no auth to download
- Content decoupled from the program: `content_dir` points at any directory (typically a separate private repo)

## Local development

Requires the Rust toolchain, `cargo-leptos`, and the `wasm32-unknown-unknown` target.

```bash
cp config.example.toml config.toml    # set admin_password
git clone <content-repo> content      # your content repo; or start with an empty content/
cargo leptos watch
```

Runs at http://127.0.0.1:3000 (admin at `/admin`).

**config.toml** (gitignored; only `admin_password` is required). Lookup order: `$LEAFPRESS_CONFIG` → `./config.toml` → `~/.config/leafpress/config.toml` (`$XDG_CONFIG_HOME` respected); `init` always writes `./config.toml`:

| Key | Default | Purpose |
|---|---|---|
| `site_name` | `"My Blog"` | site title |
| `content_dir` | `"content"` | where the markdown lives |
| `database` | `"site.db"` | comments/likes database |
| `files_dir` | `"files"` | public file-sharing folder (see [File sharing](#file-sharing)) |
| `files_upload_token` | unset | enables PUT/DELETE on `/f/<rel path>` when set; downloads stay public |
| `files_max_mb` | `200` | upload size cap in MB; `0` = unlimited |

Relative `content_dir` / `database` / `files_dir` paths resolve against the **config file's directory**, so the systemd service and the `leafpress` CLI see the same paths no matter where they run from (a relative `./config.toml` — the local dev case — keeps resolving against the working directory).
| `content_pull_interval_secs` | `300` | built-in `git pull --ff-only` on the content dir; `0` disables |
| `git_proxy` | unset (direct) | proxy for git fetch/pull/push, e.g. `"http://127.0.0.1:7890"` |

The listen address is set by `[package.metadata.leptos] site-addr` in `Cargo.toml` (or the `LEPTOS_SITE_ADDR` env).

**CLI** (the same binary):

```bash
leafpress            # = serve: what the systemd unit runs
leafpress init       # interactive setup: write config.toml, prepare the content dir
leafpress doctor     # read-only health check: config / content / git sync / database / embedded assets
leafpress passwd     # change the admin password (takes effect after restart)
leafpress update     # self-update: download the latest release, replace itself, restart the service
```

## Server deployment

Release flow: `git push` → CI builds dual-arch releases (static assets embedded) → the server updates itself.

Install (as root, interactive prompts; re-running is a pure upgrade — config / content / database are never touched, and it also repairs the systemd unit and git safe.directory if they are missing):

```bash
curl -fsSL https://raw.githubusercontent.com/YXalix/leafpress/main/deploy/install.sh | sudo bash
```

Upgrade:

```bash
sudo leafpress update
```

For SSH content remotes (`git@host:…`), the installer also seeds SSH for the `leafpress` service user (its `$HOME` is the install dir): the host key is copied from root's `known_hosts` (or scanned, printing the fingerprint to verify against your git host's published one), and root's key pair is reused when present — otherwise a new key is generated and printed; add it as a deploy key **with write access** on your git host, or pull/push will fail.

The installer drops a `leafpress` wrapper into `/usr/local/bin` (already on PATH — no PATH edits needed); it pins `LEAFPRESS_CONFIG=/opt/leafpress/config.toml` so the CLI works from any directory.

All state lives in explicit locations and survives reinstalls:

| State | Location |
|---|---|
| `config.toml` | `/opt/leafpress/config.toml` (written once, never overwritten) |
| database | `/opt/leafpress/data/site.db` |
| content | the directory chosen at install time (e.g. `/srv/leafpress-content`) |
| shared files | `<config dir>/files` (or `files_dir`) |

Run `sudo leafpress doctor` afterwards to verify.

## Content

Content is just a directory of `.md` files in its own private repo, flowing one way: local → GitHub → server.

`posts/my-post.md`:

```markdown
---
title: "My Post"
date: "2026-01-01 12:00"
tags: [rust]
status: published    # anything else stays out of the frontend
---

Body in GFM: tables, task lists, code blocks all work; `$...$` / `$$...$$` math renders via KaTeX (server-side, no client JS).
```

- `posts/**/*.md` → `/posts/<slug>`, `pages/**/*.md` → `/pages/<slug>`, `images/foo.png` → `/images/foo.png`
- Subdirectories are for organization only — URLs stay flat, slugs are globally unique; a post with no tags defaults to the folder name as its only tag, falling back to the default tag `未分类` when there is no folder

**Server auto-sync**: at install time choose "clone git repo" as the content source. The server fast-forwards the content dir itself every `content_pull_interval_secs` (default 300, `0` disables) and hot-reloads — no cron job needed. If a sync fails (host key verification, unreachable remote, …), the timestamped error is surfaced in the /admin console instead of only landing in the service log.

**/admin git console**: /admin is git-only — branch/ahead/behind status (remote refs refreshed in the background, so a dead network never stalls page load), a manual **pull** button (applies immediately, no waiting for the periodic sync), per-file **stage/unstage** plus one-click **stage all**, and **commit+push** of the staged set (message optional, auto-generated when empty). The dual-pane (side-by-side) diff viewer shows the working tree vs HEAD — untracked files included — and the working-tree copy can be fixed right there: click a line for inline single-line editing, or open the full-file editor. For push to work, the server's content remote needs write credentials (a read/write token in the URL, `https://<token>@github.com/you/content.git`, or a deploy key with write access). If the content dir is not a git repo at all, the console is replaced by a setup guide that walks through putting the content under a fresh private repo.

**Proxy**: git network ops are direct by default (any `http_proxy` env inherited by the server process is explicitly ignored). If pull/push fails because the remote is unreachable without a proxy (e.g. GitHub behind a firewall), set `git_proxy = "http://127.0.0.1:7890"` in config.toml and restart — it applies to the periodic auto-pull, the status fetch, and the manual pull/push buttons. Network-looking failures also surface a hint in the console.

**Writing flow**: all writing happens locally — write/edit → push → the server auto-pulls. Quick server-side fixes can be done in the /admin diff editor and pushed from there. If pulls start failing, content probably diverged — check `git -C <content-dir> status`.

## File sharing

A public, password-free file drop, fully decoupled from the content repo — no git, no admin, no database. A folder (`files_dir`, default `files` next to `config.toml`) is listed at `/files` (subdirectories first, files newest first) and every file is downloadable at `/f/<rel path>`. Subdirectories are browsable: `/files` shows them as folder rows (breadcrumbs on top), backed by `/files?dir=<rel path>` shareable URLs. Clicking a file name always downloads; text files also get a **查看** link on the listing (`/f/<rel path>?view=1`) that renders the content inline for copy-paste. Anyone with the link can download; treat everything in `files_dir` as world-readable.

**Uploads** need a token so strangers can't write to your server. Set `files_upload_token` in config.toml and restart, then from any machine:

```bash
# upload / overwrite; the response is the share link
curl -T report.pdf -H "X-Upload-Token: <token>" https://your-host/f/report.pdf
# upload into a subdirectory — parent dirs are created automatically
curl -T report.pdf -H "X-Upload-Token: <token>" https://your-host/f/docs/report.pdf
# delete (files only; directories are left alone)
curl -X DELETE -H "X-Upload-Token: <token>" https://your-host/f/docs/report.pdf
```

Or skip HTTP entirely: `scp`/`rsync` straight into `files_dir` — the page lists the folder live, nothing to restart. `files_max_mb` (default 200, `0` = unlimited) caps uploads; behind nginx raise `client_max_body_size` to match, or big uploads will be cut off by the proxy first. Paths must stay under `files_dir`: components may not start with `.` (no hidden files, no `..` traversal), so uploads can never escape the folder.

## Adding a page

1. Add a component in `src/pages/` (see `archive.rs`)
2. Add a `<Route>` in `src/app.rs`
3. Add a nav link in `src/components/layout.rs`

Dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.
