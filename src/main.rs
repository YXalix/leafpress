// Everything below serves the axum SSR binary and only exists under the `ssr`
// feature; a bare featureless build of the bin (plain `cargo check`) links none of
// the server deps, so imports and items are gated and main falls back to a stub.
#[cfg(feature = "ssr")]
use std::borrow::Cow;
#[cfg(feature = "ssr")]
use std::net::SocketAddr;
#[cfg(feature = "ssr")]
use std::sync::Arc;

#[cfg(feature = "ssr")]
use axum::body::Body;
#[cfg(feature = "ssr")]
use axum::extract::Request;
#[cfg(feature = "ssr")]
use axum::http::{header, HeaderValue, StatusCode};
#[cfg(feature = "ssr")]
use axum::middleware::{self, Next};
#[cfg(feature = "ssr")]
use axum::response::Response;
#[cfg(feature = "ssr")]
use axum::Router;
#[cfg(feature = "ssr")]
use leafpress::app::App;
#[cfg(feature = "ssr")]
use leafpress::assets::Assets;
#[cfg(feature = "ssr")]
use leafpress::config::Config;
#[cfg(feature = "ssr")]
use leafpress::state::AppState;
#[cfg(feature = "ssr")]
use leptos::prelude::*;
#[cfg(feature = "ssr")]
use leptos_axum::{generate_route_list, LeptosRoutes};

/// build.rs fingerprints target/site into LEAPTRESS_ASSETS_HASH; asset filenames
/// carry no content hash, so it doubles as a strong ETag: clients revalidate on
/// every visit (no-cache) but get an empty 304 until a new binary is deployed.
#[cfg(feature = "ssr")]
const ASSETS_ETAG: &str = concat!("\"leafpress-", env!("LEAFPRESS_ASSETS_HASH"), "\"");

/// Static assets are served from the embedded target/site first (single-binary
/// release deployment); anything not found falls through to the leptos routes /
/// fallback to render pages.
#[cfg(feature = "ssr")]
async fn embedded_static(req: Request, next: Next) -> Response {
    let path = req.uri().path().trim_start_matches('/');
    if !path.is_empty() && !path.contains("..") {
        if let Some(file) = Assets::get(path) {
            if req
                .headers()
                .get(header::IF_NONE_MATCH)
                .and_then(|v| v.to_str().ok())
                == Some(ASSETS_ETAG)
            {
                return Response::builder()
                    .status(StatusCode::NOT_MODIFIED)
                    .header(header::ETAG, ASSETS_ETAG)
                    .header(header::CACHE_CONTROL, "no-cache")
                    .body(Body::empty())
                    .unwrap();
            }
            let mime = mime_guess::from_path(path).first_or_octet_stream();
            let body = match file.data {
                Cow::Borrowed(b) => Body::from(b),
                Cow::Owned(v) => Body::from(v),
            };
            let mut resp = Response::new(body);
            resp.headers_mut().insert(
                header::CONTENT_TYPE,
                HeaderValue::from_str(mime.as_ref())
                    .unwrap_or_else(|_| HeaderValue::from_static("application/octet-stream")),
            );
            resp.headers_mut()
                .insert(header::ETAG, HeaderValue::from_static(ASSETS_ETAG));
            resp.headers_mut()
                .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
            return resp;
        }
    }
    next.run(req).await
}

#[cfg(feature = "ssr")]
fn shell(options: LeptosOptions, site_name: String) -> impl IntoView {
    // hot-reload inserts `<!>` anchors into dynamic text nodes, and <title> content is
    // parsed as plain text, so the anchor would show up as title text; injecting via
    // the inner_html attribute creates no text node but requires manual escaping
    let title_html = site_name
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    view! {
        <!DOCTYPE html>
        <html lang="zh-CN" data-theme="light">
            <head>
                <meta charset="utf-8"/>
                <meta name="viewport" content="width=device-width, initial-scale=1"/>
                <link rel="icon" href="/favicon.svg" type="image/svg+xml"/>
                <link rel="stylesheet" href="/pkg/leafpress.css"/>
                <link rel="stylesheet" href="/katex/katex.min.css"/>
                <AutoReload options=options.clone()/>
                <HydrationScripts options=options/>
                <script>{r#"(function(){try{var t=localStorage.getItem('theme');if(!t){t=window.matchMedia('(prefers-color-scheme: dark)').matches?'dark':'light';}document.documentElement.setAttribute('data-theme',t);}catch(e){document.documentElement.setAttribute('data-theme','light');}})();"#}</script>
                // mermaid diagrams render client-side; the 3.5MB UMD bundle is vendored at
                // assets/mermaid/ and injected on demand only on pages that have diagrams.
                // Renders go through one serial promise chain using mermaid.render(uniqueId, src):
                // mermaid.run() seeds ids with Date.now() and shares temp DOM, so concurrent or
                // same-millisecond renders overwrite each other's SVGs.
                <script>{r#"(function(){
  var SRC = 'data-mm-src', DONE = 'data-mm-done';
  var seq = 0, libState = 'idle', libWaiters = [];
  var queue = Promise.resolve(), scanTimer = null, themeTimer = null;
  function isDark() { return document.documentElement.getAttribute('data-theme') === 'dark'; }
  function mmConfig(isState) {
    var dark = isDark();
    var fontFamily = '-apple-system, BlinkMacSystemFont, "Segoe UI", "PingFang SC", "Hiragino Sans GB", "Microsoft YaHei", "Noto Sans CJK SC", sans-serif';
    var vars = dark ? {
      fontFamily: fontFamily, fontSize: '14px', background: '#16181c',
      primaryColor: '#121418', primaryBorderColor: '#3f3f3f', primaryTextColor: '#dadada',
      mainBkg: '#121418', nodeBkg: '#121418', nodeBorder: '#3f3f3f', nodeTextColor: '#dadada',
      stateBkg: '#121418', stateLabelColor: '#dadada',
      secondaryColor: '#181b1f', tertiaryColor: '#16181c',
      lineColor: '#dadada', defaultLinkColor: '#dadada', arrowheadColor: '#dadada',
      transitionColor: '#dadada', transitionLabelColor: '#dadada', specialStateColor: '#dadada',
      textColor: '#dadada', edgeLabelBackground: '#16181c',
      clusterBkg: '#16181c', clusterBorder: '#3f3f3f',
      actorBkg: '#121418', actorBorder: '#3f3f3f', actorTextColor: '#dadada', actorLineColor: '#4f5258',
      signalColor: '#dadada', signalTextColor: '#dadada', sequenceNumberColor: '#dadada',
      labelBoxBkgColor: '#121418', labelBoxBorderColor: '#3f3f3f', labelTextColor: '#dadada', loopTextColor: '#dadada',
      noteBkgColor: '#1d2026', noteBorderColor: '#3f3f3f', noteTextColor: '#dadada',
      activationBkgColor: '#1d2026', activationBorderColor: '#6e7075'
    } : {
      fontFamily: fontFamily, fontSize: '14px', background: '#f7f5ef',
      primaryColor: '#fdfcf9', primaryBorderColor: '#b8b3a6', primaryTextColor: '#22262b',
      mainBkg: '#fdfcf9', nodeBkg: '#fdfcf9', nodeBorder: '#b8b3a6', nodeTextColor: '#22262b',
      stateBkg: '#fdfcf9', stateLabelColor: '#22262b',
      secondaryColor: '#f3efe4', tertiaryColor: '#efece3',
      lineColor: '#2f3338', defaultLinkColor: '#2f3338', arrowheadColor: '#2f3338',
      transitionColor: '#2f3338', transitionLabelColor: '#22262b', specialStateColor: '#2f3338',
      textColor: '#22262b', edgeLabelBackground: '#f7f5ef',
      clusterBkg: '#f3efe4', clusterBorder: '#b8b3a6',
      actorBkg: '#fdfcf9', actorBorder: '#b8b3a6', actorTextColor: '#22262b', actorLineColor: '#b8b3a6',
      signalColor: '#2f3338', signalTextColor: '#22262b', sequenceNumberColor: '#22262b',
      labelBoxBkgColor: '#f3efe4', labelBoxBorderColor: '#b8b3a6', labelTextColor: '#22262b', loopTextColor: '#22262b',
      noteBkgColor: '#fdf6d8', noteBorderColor: '#d8c77b', noteTextColor: '#22262b',
      activationBkgColor: '#f0ede4', activationBorderColor: '#8f8a7d'
    };
    return {
      startOnLoad: false,
      theme: 'base',
      look: 'classic',
      securityLevel: 'loose', // html labels so <br/> line breaks in node text work
      suppressErrorRendering: true, // syntax errors fall back to source text without bomb svg
      flowchart: { curve: isState ? 'basis' : 'bumpX', htmlLabels: true, nodeSpacing: isState ? 55 : 45, rankSpacing: isState ? 65 : 55, padding: 12, useMaxWidth: true },
      sequence: { actorFontSize: 14, messageFontSize: 13, noteFontSize: 13, useMaxWidth: true, actorMargin: 42, boxMargin: 8, messageMargin: 30, width: 150, height: 55 },
      state: { useMaxWidth: true },
      themeVariables: vars
    };
  }
  function ensureLib(cb) {
    if (window.mermaid) { libState = 'ready'; cb(); return; }
    if (libState === 'failed') return;
    libWaiters.push(cb);
    if (libState === 'loading') return;
    libState = 'loading';
    var s = document.createElement('script');
    s.src = '/mermaid/mermaid.min.js';
    s.async = true;
    s.onload = function () {
      libState = 'ready';
      libWaiters.splice(0).forEach(function (fn) { fn(); });
    };
    s.onerror = function () { libState = 'failed'; libWaiters.length = 0; };
    document.head.appendChild(s);
  }
  var NS = 'http://www.w3.org/2000/svg';
  function ensureMask(svg, defs, id, boxes) {
    var mask = document.createElementNS(NS, 'mask');
    mask.setAttribute('id', id);
    mask.setAttribute('maskUnits', 'userSpaceOnUse');
    mask.setAttribute('x', '-10000'); mask.setAttribute('y', '-10000');
    mask.setAttribute('width', '20000'); mask.setAttribute('height', '20000');
    var bg = document.createElementNS(NS, 'rect');
    bg.setAttribute('x', '-10000'); bg.setAttribute('y', '-10000');
    bg.setAttribute('width', '20000'); bg.setAttribute('height', '20000');
    bg.setAttribute('fill', '#fff');
    mask.appendChild(bg);
    boxes.forEach(function (b) {
      var cut = document.createElementNS(NS, 'rect');
      cut.setAttribute('x', b.x.toFixed(2)); cut.setAttribute('y', b.y.toFixed(2));
      cut.setAttribute('width', b.w.toFixed(2)); cut.setAttribute('height', b.h.toFixed(2));
      cut.setAttribute('rx', '2');
      cut.setAttribute('fill', '#000');
      mask.appendChild(cut);
    });
    defs.appendChild(mask);
    return 'url(#' + id + ')';
  }
  function labelBoxInSvg(fo, inv, padX, padY) {
    var r = fo.getBoundingClientRect();
    if (r.width < 2 || r.height < 2) return null;
    var p1 = new DOMPoint(r.left, r.top).matrixTransform(inv);
    var p2 = new DOMPoint(r.right, r.bottom).matrixTransform(inv);
    var x = Math.min(p1.x, p2.x), y = Math.min(p1.y, p2.y);
    return { x: x - padX, y: y - padY, w: Math.abs(p2.x - p1.x) + 2 * padX, h: Math.abs(p2.y - p1.y) + 2 * padY };
  }
  // State diagrams: mermaid 11 places self-loops toward neighbor centroid (right of Live in LR)
  // and squeezes labels at 200px. Put self-loops as clean U-loops below the node with label
  // underneath, and widen narrow-wrapped state labels up to 260px before cutting gaps.
  function tidyStateSvg(el, inv) {
    var svg = el.querySelector('svg');
    if (!svg) return;
    var edges = Array.prototype.slice.call(svg.querySelectorAll('path.transition, path.flowchart-link'));
    edges.forEach(function (path) {
      var dp = path.getAttribute('data-points');
      if (!dp) return;
      var pts;
      try { pts = JSON.parse(atob(dp)); } catch (e) { return; }
      if (!pts || pts.length < 3) return;
      var xs = pts.map(function (p) { return p.x; }), ys = pts.map(function (p) { return p.y; });
      var minX = Math.min.apply(null, xs), maxX = Math.max.apply(null, xs);
      var p0 = pts[0], pl = pts[pts.length - 1];
      if (Math.abs(p0.x - pl.x) >= 6 || (maxX - minX) >= 70) return;
      var midY = (p0.y + pl.y) / 2, bestNode = null, bestDist = 1e9;
      svg.querySelectorAll('g.node').forEach(function (gn) {
        var sh = gn.querySelector('rect, polygon, ellipse, path');
        if (!sh || !sh.getBoundingClientRect) return;
        var sr = sh.getBoundingClientRect();
        if (sr.width < 2) return;
        var q1 = new DOMPoint(sr.left, sr.top).matrixTransform(inv);
        var q2 = new DOMPoint(sr.right, sr.bottom).matrixTransform(inv);
        var r = { left: Math.min(q1.x, q2.x), right: Math.max(q1.x, q2.x), top: Math.min(q1.y, q2.y), bottom: Math.max(q1.y, q2.y) };
        var dist = Math.abs(r.right - p0.x) + Math.abs((r.top + r.bottom) / 2 - midY) * 0.5;
        if (dist < bestDist) { bestDist = dist; bestNode = r; }
      });
      if (!bestNode || bestDist > 150) return;
      var cx = (bestNode.left + bestNode.right) / 2;
      var loopW = 40, loopD = 24, rad = 8;
      var yTop = bestNode.bottom - 1, yBot = yTop + loopD;
      var xl = cx - loopW / 2, xr = cx + loopW / 2;
      path.setAttribute('d', 'M' + xl.toFixed(2) + ',' + yTop.toFixed(2) +
        'L' + xl.toFixed(2) + ',' + (yBot - rad).toFixed(2) +
        'Q' + xl.toFixed(2) + ',' + yBot.toFixed(2) + ' ' + (xl + rad).toFixed(2) + ',' + yBot.toFixed(2) +
        'L' + (xr - rad).toFixed(2) + ',' + yBot.toFixed(2) +
        'Q' + xr.toFixed(2) + ',' + yBot.toFixed(2) + ' ' + xr.toFixed(2) + ',' + (yBot - rad).toFixed(2) +
        'L' + xr.toFixed(2) + ',' + yTop.toFixed(2));
      // move matching label below the loop
      var edgeId = path.id;
      svg.querySelectorAll('g.edgeLabel').forEach(function (g) {
        var lbl = g.querySelector('g.label');
        var did = lbl && lbl.getAttribute('data-id');
        if (did && (edgeId === did || edgeId.slice(-did.length - 1) === '-' + did)) {
          var fo = g.querySelector('foreignObject');
          var lblH = fo ? (parseFloat(fo.getAttribute('height')) || 20) : 20;
          g.setAttribute('transform', 'translate(' + cx.toFixed(2) + ', ' + (yBot + lblH / 2 + 10).toFixed(2) + ')');
        }
      });
    });
    // widen narrow soft-wrapped labels so phrases like 任意步 don't split mid-word
    svg.querySelectorAll('g.edgeLabel foreignObject').forEach(function (fo) {
      var w = parseFloat(fo.getAttribute('width')) || 0, h = parseFloat(fo.getAttribute('height')) || 0;
      if (h < 28 || w < 2) return; // only multi-line wraps (single line ~21px)
      var div = fo.querySelector('.labelBkg');
      var lbl = fo.closest('g.label');
      if (!div || !lbl) return;
      div.style.setProperty('max-width', '260px', 'important');
      div.style.setProperty('display', 'block', 'important');
      div.style.setProperty('width', 'max-content', 'important');
      div.style.setProperty('white-space', 'normal', 'important');
      var dr = div.getBoundingClientRect();
      var invNow = svg.getScreenCTM().inverse();
      var a = new DOMPoint(dr.left, dr.top).matrixTransform(invNow);
      var b = new DOMPoint(dr.right, dr.bottom).matrixTransform(invNow);
      var nw = Math.abs(b.x - a.x), nh = Math.abs(b.y - a.y);
      if (nw < 2 || nh < 2) return;
      var m = (lbl.getAttribute('transform') || '').match(/translate\(\s*([-0-9.]+)[,\s]+([-0-9.]+)\s*\)/);
      fo.setAttribute('width', nw.toFixed(2)); fo.setAttribute('height', nh.toFixed(2));
      if (m) lbl.setAttribute('transform', 'translate(' + (parseFloat(m[1]) - (nw - w) / 2).toFixed(2) + ', ' + (parseFloat(m[2]) - (nh - h) / 2).toFixed(2) + ')');
    });
  }
  // Break each edge stroke around its own label boxes using an SVG luminance mask.
  // Per-edge masks avoid cutting chunks out of neighboring curves that pass near a label.
  function cutLabelGaps(el) {
    var svg = el.querySelector('svg');
    if (!svg || !svg.getScreenCTM) return;
    var ctm = svg.getScreenCTM();
    if (!ctm) return;
    var inv = ctm.inverse();
    var defs = svg.querySelector('defs');
    if (!defs) { defs = document.createElementNS(NS, 'defs'); svg.insertBefore(defs, svg.firstChild); }
    var edges = Array.prototype.slice.call(svg.querySelectorAll('path.flowchart-link, path.transition, .edgePath path'));
    var buckets = [], fallback = [], nMask = 0;
    function bucketFor(path) {
      for (var i = 0; i < buckets.length; i++) if (buckets[i].path === path) return buckets[i];
      var b = { path: path, boxes: [] };
      buckets.push(b);
      return b;
    }
    svg.querySelectorAll('g.edgeLabel').forEach(function (g) {
      var fo = g.querySelector('foreignObject');
      if (!fo) return;
      var box = labelBoxInSvg(fo, inv, 2, 1);
      if (!box) return;
      var lbl = g.querySelector('g.label');
      var did = lbl && lbl.getAttribute('data-id');
      var target = null;
      if (did) {
        for (var i = 0; i < edges.length; i++) {
          var id = edges[i].id || '';
          if (id === did || id.slice(-did.length - 1) === '-' + did) { target = edges[i]; break; }
        }
      }
      if (target) bucketFor(target).boxes.push(box);
      else fallback.push(box);
    });
    var baseId = 'mm-cut-' + svg.id;
    buckets.forEach(function (b) {
      b.path.setAttribute('mask', ensureMask(svg, defs, baseId + '-' + (nMask++), b.boxes));
    });
    if (fallback.length) {
      var url = ensureMask(svg, defs, baseId + '-f' + (nMask++), fallback);
      edges.forEach(function (p) { if (!p.getAttribute('mask')) p.setAttribute('mask', url); });
    }
  }
  function drain() {
    if (!window.mermaid) return Promise.resolve();
    var nodes = Array.prototype.slice.call(document.querySelectorAll('.mermaid[' + SRC + ']:not([' + DONE + '])'));
    var chain = Promise.resolve();
    nodes.forEach(function (n) {
      chain = chain.then(function () {
        if (!n.isConnected || n.getAttribute(DONE)) return;
        var src = n.getAttribute(SRC);
        var isState = /^\s*stateDiagram/.test(src);
        // serialized chain: per-diagram config (basis for state, bumpX for flowcharts) never races
        window.mermaid.initialize(mmConfig(isState));
        return window.mermaid.render('lp-mermaid-' + (++seq), src).then(function (res) {
          if (!n.isConnected || n.getAttribute(SRC) !== src) return;
          n.innerHTML = res.svg;
          n.setAttribute(DONE, '1');
          if (isState) {
            var svg = n.querySelector('svg'), m = svg && svg.getScreenCTM();
            if (m) tidyStateSvg(n, m.inverse());
          }
          cutLabelGaps(n);
          if (res.bindFunctions) res.bindFunctions(n);
        }).catch(function () {
          n.classList.add('mermaid-error'); // syntax error: fall back to the source text
          n.textContent = src;
          n.setAttribute(DONE, '1');
        });
      });
    });
    return chain;
  }
  function enqueue(fn) { queue = queue.then(fn, fn); }
  function scan() {
    var codes = document.querySelectorAll('pre[lang="mermaid"] > code');
    if (!codes.length) return;
    codes.forEach(function (code) {
      var div = document.createElement('div');
      div.className = 'mermaid';
      div.setAttribute(SRC, code.textContent);
      div.textContent = code.textContent;
      code.parentElement.replaceWith(div);
    });
    ensureLib(function () { enqueue(drain); });
  }
  document.addEventListener('DOMContentLoaded', function () {
    scan();
    // client-side navigation inserts post html later — debounce and ignore mermaid's own DOM writes
    new MutationObserver(function (muts) {
      for (var i = 0; i < muts.length; i++) {
        var t = muts[i].target;
        if (t.nodeType === 1 && t.closest && t.closest('.mermaid')) continue;
        if (muts[i].addedNodes.length) {
          clearTimeout(scanTimer);
          scanTimer = setTimeout(scan, 50);
          return;
        }
      }
    }).observe(document.body, { childList: true, subtree: true });
    new MutationObserver(function () {
      clearTimeout(themeTimer);
      themeTimer = setTimeout(function () {
        enqueue(function () {
          document.querySelectorAll('.mermaid[' + SRC + ']').forEach(function (n) {
            if (!n.classList.contains('mermaid-error')) n.removeAttribute(DONE);
          });
          if (!window.mermaid) { scan(); return; }
          return drain();
        });
      }, 80);
    }).observe(document.documentElement, { attributes: true, attributeFilter: ['data-theme'] });
  });
})();"#}</script>
                <title inner_html={title_html}></title>
            </head>
            <body>
                <App/>
            </body>
        </html>
    }
}

#[cfg(feature = "ssr")]
#[tokio::main]
async fn main() -> anyhow::Result<()> {
    use leafpress::cli::Cmd;
    match leafpress::cli::parse() {
        Cmd::Init(args) => leafpress::cli::init(args),
        Cmd::Doctor => {
            let ok = leafpress::cli::doctor().await;
            std::process::exit(if ok { 0 } else { 1 });
        }
        Cmd::Passwd => leafpress::cli::passwd(),
        Cmd::Update => leafpress::cli::update(),
        Cmd::Serve => serve().await,
    }
}

#[cfg(feature = "ssr")]
async fn serve() -> anyhow::Result<()> {
    let config = Arc::new(Config::load());
    let leptos_options = leafpress::config::leptos_options();
    let addr = leptos_options.site_addr;
    // Read the site name once at startup; like other config, changes require a restart
    let site_name = config.site_name.clone();

    let pool = leafpress::db::init(&config.database).await?;
    let content_dir = std::path::PathBuf::from(&config.content_dir);
    let images_dir = content_dir.join("images");
    let resume_assets_dir = content_dir.join("resume/figures");
    // Public file-sharing dir (decoupled from content); created up front so both the
    // /f download service and PUT uploads always find it
    let files_dir = std::path::PathBuf::from(&config.files_dir);
    std::fs::create_dir_all(&files_dir)
        .map_err(|e| anyhow::anyhow!("无法创建文件分发目录 {}: {e}", files_dir.display()))?;
    // Upload size cap for PUT /f/<name> only (axum's default 2MB stays for everything else);
    // computed before config is moved into AppState
    let files_body_limit = if config.files_max_mb == 0 {
        usize::MAX
    } else {
        usize::try_from(config.files_max_mb.saturating_mul(1024 * 1024)).unwrap_or(usize::MAX)
    };
    let index = leafpress::content::SharedIndex::default();
    *index.write() = leafpress::content::scan(&content_dir)?;
    leafpress::content::spawn_watcher(content_dir.clone(), index.clone());
    let git_last_error = Arc::new(std::sync::RwLock::new(None));
    leafpress::content::spawn_git_sync(
        content_dir,
        config.content_pull_interval_secs,
        config.git_proxy.clone(),
        git_last_error.clone(),
    );

    let state = AppState {
        leptos_options: leptos_options.clone(),
        pool,
        index,
        config,
        git_last_error,
    };
    let routes = generate_route_list(App);

    let app = Router::new()
        // Map the content repo's images/ dir to /images/; markdown references it as ![alt](/images/xxx.png)
        .nest_service("/images", tower_http::services::ServeDir::new(images_dir))
        // Resume icons and optional photo live in content/resume/figures/
        .nest_service(
            "/resume-assets",
            tower_http::services::ServeDir::new(resume_assets_dir),
        )
        .route(
            "/resume.pdf",
            axum::routing::get(leafpress::api::resume_pdf),
        )
        // Public file sharing: GET (and HEAD) stream files_dir at /f/<rel path> —
        // subdirectories included; PUT uploads (creating parent dirs as needed) and
        // DELETE removes are token-gated (src/api/files.rs). Downloads need no auth.
        // Nested so ServeDir sees the path with the /f prefix stripped (a plain .route
        // would hand it the full /f/<name> path and 404); the {*path} wildcard carries
        // the whole files_dir-relative path including "/" separators
        .nest(
            "/f",
            axum::Router::new().route(
                "/{*path}",
                axum::routing::get_service(tower_http::services::ServeDir::new(&files_dir))
                    .put(leafpress::api::upload_shared_file)
                    .delete(leafpress::api::delete_shared_file)
                    .layer(axum::extract::DefaultBodyLimit::max(files_body_limit))
                    // text files display inline (copy-friendly), binaries force download
                    .layer(axum::middleware::from_fn_with_state(
                        state.clone(),
                        leafpress::api::file_disposition,
                    )),
            ),
        )
        .leptos_routes_with_context(
            &state,
            routes,
            {
                let state = state.clone();
                move || provide_context(state.clone())
            },
            {
                let options = leptos_options.clone();
                let site_name = site_name.clone();
                move || shell(options.clone(), site_name.clone())
            },
        )
        .fallback(leptos_axum::file_and_error_handler::<AppState, _>(
            move |options| shell(options, site_name.clone()),
        ))
        .layer(middleware::from_fn(embedded_static))
        // outermost layer: compress everything (SSR HTML, wasm/js/css); images are
        // skipped by tower-http's default compression predicate
        .layer(tower_http::compression::CompressionLayer::new())
        .with_state(state);

    let listener = tokio::net::TcpListener::bind(addr).await?;
    println!("listening on http://{addr}");
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await?;
    Ok(())
}

/// The real builds go through cargo-leptos (`bin-features = ["ssr"]`, `lib-features =
/// ["hydrate"]`); a bare featureless build of the bin (plain `cargo check`) links none
/// of the server deps, so the server entry above is cfg-gated and this stub keeps the
/// bin target valid.
#[cfg(not(feature = "ssr"))]
fn main() {}
