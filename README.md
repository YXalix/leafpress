# Leafpress

A full-stack Rust blog engine — **Leptos** (SSR + WASM hydration) + **Axum** + **SQLite**, shipped as a single self-updating binary. The server never compiles Rust or site code; resume PDFs are typeset on demand by an external Typst CLI (template typography matched to the web preview's CSS).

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
| `typst_bin` | `"typst"` | Typst executable for `/resume.pdf`; bare names search `PATH`, then `<leafpress binary dir>/bin/` |

| `content_pull_interval_secs` | `300` | built-in `git pull --ff-only` on the content dir; `0` disables |
| `git_proxy` | unset (direct) | proxy for git fetch/pull/push, e.g. `"http://127.0.0.1:7890"` |

Relative `content_dir` / `database` / `files_dir` paths resolve against the **config file's directory**, so the systemd service and the `leafpress` CLI see the same paths no matter where they run from (a relative `./config.toml` — the local dev case — keeps resolving against the working directory).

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

The installer also downloads a pinned static Typst `0.15.1` binary into `$INSTALL_DIR/bin/typst` (override the version with `TYPST_VERSION`). This is used only for on-demand `/resume.pdf` compilation; if the download fails, the rest of the blog still installs normally. Re-running the installer upgrades Typst to the pinned version and cleans up any leftover experimental headless browser files.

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

## 简历页面与 PDF 导出

`/pages/resume` 展示原生网页简历，右上角只有一个「打开 PDF」按钮：在新标签页打开 `/resume.pdf`，由浏览器自带的 PDF 查看器预览和下载（接口固定返回 `Content-Type: application/pdf` 与 `Content-Disposition: inline`）。PDF 由同一个 `pages/resume.md` 经 Typst 编译，不带浏览器页眉页脚，文字可选中、链接可点击；Typst 模板的字体和各级字号、间距均按网页 `.resume-card` 的 CSS 比例配置。`/resume.pdf` 是公开地址，谁拿到链接都能访问。

内容仓库需要这两部分（本项目的简历内容仓库已经配好）：

- `pages/resume.md`：唯一内容源，front matter 放姓名、可选的一行定位 `headline`、联系方式和 PDF 参数，正文用约定好的 Markdown 结构：
  - `## 模块名` 新建模块；`### 标题 | 日期` 新建条目（日期和 `|` 可省略）。
  - 条目下的段落、列表归该条目，直到下一个 `###` 或 `##`；支持粗体、斜体、链接、行内代码和嵌套列表。
  - 不要在正文里写 HTML 或 Typst 指令；正文里的 `#`、`*` 等字符会作为普通文本处理。
  - PDF 页数或分页位置不理想时，调 front matter 的 `pdf.size_pt`（8–14）、四个 `*_cm` 页边距，或用 `pdf.page_break_before: ["模块名"]` 在指定模块前分页（仅影响 PDF，网页不受影响）。
  - 默认 `status: hidden`，不出现在普通页面列表中，但可通过 `/pages/resume` 直接访问。
- `resume/`：PDF 排版与资产目录，跟内容仓库一起同步，改 PDF 模板不需要重新编译 LeafPress：
  - `main.typ` 把 `ResumeDoc` JSON 渲染成行栈文档（所有元素间距显式给定，避免嵌套块间距折叠）；`template.typ` 定义 A4 页面、字体和页眉。
  - 正文字体列表为 `("Songti SC", "Noto Serif CJK SC")`：macOS 上使用系统宋体 Songti SC（与本机浏览器实际回退字体一致，中西文同源），Linux 服务器无 Songti SC 时自动回退到打包的 `Noto Serif CJK SC`；等宽字体回退到 `IBM Plex Mono`。
  - `figures/` 放图标（svg/png）和可选头像（png/jpg），文件名写进 `contacts[].icon` 或 `photo`。这些文件同时通过 `/resume-assets/<文件名>` 公开给网页使用，因此这里只放适合公开的素材。
  - `fonts/` 放随仓库分发的回退字体（IBM Plex Mono 与 Noto Serif CJK SC 等），通过 `--font-path` 提供给 Typst（编译不启用 `--ignore-system-fonts`，以便本机使用 Songti SC）。

修改方式与普通内容完全一致：本地改完 push，或在 `/admin` 的文件 diff 编辑器里修改已有文件（`pages/resume.md`、`resume/main.typ` 等）后提交推送。网页随 `content` watcher 热更新；PDF 按「内容 JSON + 模板文件 + 字体/图标元数据 + typst 二进制」哈希缓存，首次修改后第一次请求重新编译（实测约几十毫秒），后续命中缓存直接返回。

PDF 缓存写在 `<database 所在目录>/resume-cache/`（数据库路径没有父目录时写到系统临时目录的 `leafpress-resume-cache`），不会写进内容仓库，不会弄脏 git 或触发 watcher 循环。编译超时为 20 秒；新版本编译失败时会保留并返回上一份成功 PDF（响应头 `x-resume-stale: 1`），详细错误在服务端日志里。`leafpress doctor` 会检查 `pages/resume.md`、模板文件、字体目录和 Typst 可执行文件。

本地开发推荐 Typst `0.15.1`（macOS：`brew install typst`）。服务器由 `deploy/install.sh` 自动安装到 `/opt/leafpress/bin/typst`（或自定义的 `$INSTALL_DIR/bin/typst`），无需手动配置 `typst_bin`；也可在 `config.toml` 中用绝对路径指定其它版本。若线上只跑过 `leafpress update` 而未重跑过 `install.sh`，服务器上需先安装好 `typst`（或重跑一次安装脚本）。

## Adding a page

1. Add a component in `src/pages/` (see `archive.rs`)
2. Add a `<Route>` in `src/app.rs`
3. Add a nav link in `src/components/layout.rs`

Dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.
