use leptos::prelude::*;
use leptos_router::components::A;

use crate::types::PostMeta;
use crate::util::url_encode;

/// Meta row shared by cards and detail views: date + tags linking to /posts?tag=...
#[component]
pub fn CardMeta(meta: PostMeta) -> impl IntoView {
    view! {
        <div class="card-meta">
            {meta.date.unwrap_or_default()}
            {meta.tags.into_iter().map(|t| {
                let href = format!("/posts?tag={}", url_encode(&t));
                view! { <A href=href attr:class="tag">{t}</A> }
            }).collect_view()}
        </div>
    }
}
