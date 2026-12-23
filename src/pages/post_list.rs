use leptos::prelude::*;
use leptos_router::hooks::{use_navigate, use_query_map};

use crate::api::posts_resource;
use crate::components::post_card::PostCard;
use crate::types::PostMeta;
use crate::util::url_encode;

/// Post list page: supports filtering by tag via the shareable ?tag= query param
#[component]
pub fn PostList() -> impl IntoView {
    let posts = posts_resource();
    let query_map = use_query_map();
    let navigate = use_navigate();
    let filter = RwSignal::new(
        query_map
            .get_untracked()
            .get("tag")
            .filter(|t| !t.is_empty()),
    );

    Effect::new(move || {
        let tag = query_map.get().get("tag").filter(|t| !t.is_empty());
        if tag != filter.get_untracked() {
            filter.set(tag);
        }
    });

    let tags = Memo::new(move |_| {
        let mut tags: Vec<String> = posts
            .get()
            .and_then(|r| r.ok())
            .unwrap_or_default()
            .iter()
            .flat_map(|p| p.tags.iter().cloned())
            .collect();
        tags.sort();
        tags.dedup();
        tags
    });

    let navigate_all = navigate.clone();

    view! {
        <h1>"文章"</h1>
        <div class="filter-bar">
            <button
                class=move || if filter.get().is_none() { "chip active" } else { "chip" }
                on:click=move |_| navigate_all("/posts", Default::default())
            >
                "全部"
            </button>
            {move || {
                tags.get().into_iter().map(|c| {
                    let c2 = c.clone();
                    let c3 = c.clone();
                    let navigate = navigate.clone();
                    view! {
                        <button
                            class=move || if filter.get().as_deref() == Some(c2.as_str()) { "chip active" } else { "chip" }
                            on:click=move |_| navigate(&format!("/posts?tag={}", url_encode(&c3)), Default::default())
                        >
                            {c}
                        </button>
                    }
                }).collect_view()
            }}
        </div>
        <Suspense fallback=|| view! { <p class="muted">"加载中…"</p> }>
            {move || {
                posts.get().map(|res| match res {
                    Ok(list) => {
                        let cur = filter.get();
                        let filtered: Vec<PostMeta> = list
                            .into_iter()
                            .filter(|p| match &cur {
                                Some(f) => p.tags.iter().any(|t| t == f),
                                None => true,
                            })
                            .collect();
                        if filtered.is_empty() {
                            view! { <p class="muted">"该标签下暂无文章"</p> }.into_any()
                        } else {
                            filtered.into_iter().map(|m| view! { <PostCard meta=m/> }).collect_view().into_any()
                        }
                    }
                    Err(e) => view! { <p class="error">{e.to_string()}</p> }.into_any(),
                })
            }}
        </Suspense>
    }
}
