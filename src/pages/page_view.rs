use leptos::prelude::*;

use crate::api::get_page;
use crate::pages::resume::ResumePage;

/// Standalone pages: pages/resume.md gets a dedicated HTML view; other pages render Markdown.
#[component]
pub fn PageView() -> impl IntoView {
    let params = leptos_router::hooks::use_params_map();
    let slug_for_view = move || {
        params
            .read()
            .get("slug")
            .map(|s| s.to_string())
            .unwrap_or_default()
    };
    let params_for_res = leptos_router::hooks::use_params_map();
    let page = Resource::new(
        move || {
            params_for_res
                .read()
                .get("slug")
                .map(|s| s.to_string())
                .unwrap_or_default()
        },
        |slug| async move { get_page(slug).await },
    );

    view! {
        <Suspense fallback=|| view! { <p class="muted">"加载中…"</p> }>
            {move || {
                let is_resume = slug_for_view() == "resume";
                page.get().map(|res| match res {
                    _ if is_resume => view! { <ResumePage/> }.into_any(),
                    Ok(Some(page)) => view! {
                        <article class="post">
                            <div class="markdown-body" inner_html=page.html></div>
                        </article>
                    }.into_any(),
                    Ok(None) => view! { <p class="muted">"页面不存在"</p> }.into_any(),
                    Err(e) => view! { <p class="error">{e.to_string()}</p> }.into_any(),
                })
            }}
        </Suspense>
    }
}
