use leptos::prelude::*;

use crate::api::get_resume;
use crate::resume::{safe_resume_url, ResumeBlock, ResumeContact, ResumeInline, ResumeSection};

fn icon_view(icon: &str) -> AnyView {
    let src = format!("/resume-assets/{icon}");
    view! { <img class="resume-icon" src=src alt=""/> }.into_any()
}

fn inlines_view(items: &[ResumeInline]) -> Vec<AnyView> {
    items
        .iter()
        .map(|item| match item {
            ResumeInline::Text { text } => text.clone().into_any(),
            ResumeInline::Strong { items } => {
                view! { <strong>{inlines_view(items)}</strong> }.into_any()
            }
            ResumeInline::Emph { items } => view! { <em>{inlines_view(items)}</em> }.into_any(),
            ResumeInline::Code { text } => view! { <code>{text.clone()}</code> }.into_any(),
            ResumeInline::Link { url, items } => {
                let href = safe_resume_url(url).unwrap_or_else(|| "#".to_string());
                let external = href.starts_with("http://") || href.starts_with("https://");
                view! {
                    <a
                        href=href
                        target=if external { "_blank" } else { "_self" }
                        rel=if external { "noopener noreferrer" } else { "" }
                    >
                        {inlines_view(items)}
                    </a>
                }
                .into_any()
            }
            ResumeInline::Break => view! { <br/> }.into_any(),
        })
        .collect()
}

fn blocks_view(blocks: &[ResumeBlock]) -> Vec<AnyView> {
    blocks
        .iter()
        .map(|block| match block {
            ResumeBlock::Paragraph { inlines } => {
                view! { <p class="resume-p">{inlines_view(inlines)}</p> }.into_any()
            }
            ResumeBlock::List { ordered, items } => {
                let rows: Vec<_> = items
                    .iter()
                    .map(|item| view! { <li>{blocks_view(item)}</li> }.into_any())
                    .collect();
                if *ordered {
                    view! { <ol class="resume-list">{rows}</ol> }.into_any()
                } else {
                    view! { <ul class="resume-list">{rows}</ul> }.into_any()
                }
            }
            ResumeBlock::Entry {
                title,
                date,
                blocks,
            } => {
                let date_view = date.as_ref().map(|d| {
                    view! { <span class="resume-entry-date">{d.clone()}</span> }.into_any()
                });
                view! {
                    <div class="resume-entry">
                        <div class="resume-entry-head">
                            <h3 class="resume-entry-title">{title.clone()}</h3>
                            {date_view}
                        </div>
                        <div class="resume-entry-body">{blocks_view(blocks)}</div>
                    </div>
                }
                .into_any()
            }
        })
        .collect()
}

fn contact_view(c: &ResumeContact) -> AnyView {
    let label = view! {
        {icon_view(&c.icon)}
        <span>{c.text.clone()}</span>
    };
    if let Some(url) = c.url.as_deref().and_then(safe_resume_url) {
        let external = url.starts_with("http://") || url.starts_with("https://");
        view! {
            <a
                class="resume-contact"
                href=url
                target=if external { "_blank" } else { "_self" }
                rel=if external { "noopener noreferrer" } else { "" }
            >
                {label}
            </a>
        }
        .into_any()
    } else {
        view! { <span class="resume-contact">{label}</span> }.into_any()
    }
}

fn section_view(sec: &ResumeSection) -> AnyView {
    view! {
        <section class="resume-section">
            <h2 class="resume-section-title">
                {sec.icon.as_deref().map(icon_view)}
                <span>{sec.title.clone()}</span>
            </h2>
            {blocks_view(&sec.blocks)}
        </section>
    }
    .into_any()
}

#[component]
pub fn ResumePage() -> impl IntoView {
    let doc = Resource::new(|| (), |_| async move { get_resume().await });

    view! {
        <div class="resume-page">
            <div class="resume-toolbar">
                <a class="resume-btn resume-btn-primary" href="/resume.pdf" target="_blank" rel="noopener">"打开 PDF"</a>
            </div>
            <Suspense fallback=|| view! { <p class="muted">"加载简历中…"</p> }>
                {move || {
                    doc.get().map(|res| match res {
                        Ok(Some(d)) => {
                            let photo = d.photo.as_ref().map(|p| {
                                let src = format!("/resume-assets/{p}");
                                let alt = format!("{} 的照片", d.name);
                                view! { <img class="resume-photo" src=src alt=alt/> }.into_any()
                            });
                            let contacts: Vec<_> = d.contacts.iter().map(contact_view).collect();
                            let sections: Vec<_> = d.sections.iter().map(section_view).collect();
                            view! {
                                <article class="resume-card">
                                    <header class="resume-header">
                                        <div class="resume-identity">
                                            <h1 class="resume-name">{d.name.clone()}</h1>
                                            {d.headline.as_deref().map(|h| view! { <p class="resume-headline">{h.to_string()}</p> })}
                                            {(!contacts.is_empty()).then(|| view! {
                                                <div class="resume-contacts">{contacts}</div>
                                            })}
                                        </div>
                                        {photo}
                                    </header>
                                    {sections}
                                </article>
                            }
                            .into_any()
                        }
                        Ok(None) => view! {
                            <p class="muted">"简历尚未配置（需要 content/pages/resume.md）"</p>
                        }.into_any(),
                        Err(e) => view! { <p class="error">{e.to_string()}</p> }.into_any(),
                    })
                }}
            </Suspense>
        </div>
    }
}
