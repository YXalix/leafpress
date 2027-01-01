use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ResumeDoc {
    pub name: String,
    /// 姓名下方的一行定位（岗位方向 + 关键词）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub headline: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub photo: Option<String>,
    pub contacts: Vec<ResumeContact>,
    pub pdf: ResumePdfOptions,
    pub sections: Vec<ResumeSection>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ResumePdfOptions {
    pub size_pt: f64,
    pub top_cm: f64,
    pub bottom_cm: f64,
    pub left_cm: f64,
    pub right_cm: f64,
    pub page_break_before: Vec<String>,
}

impl Default for ResumePdfOptions {
    fn default() -> Self {
        Self {
            size_pt: 10.5,
            top_cm: 1.2,
            bottom_cm: 1.2,
            left_cm: 1.6,
            right_cm: 1.6,
            page_break_before: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ResumeContact {
    /// Icon filename under content/resume/figures/ (e.g. "fa-envelope.svg")
    pub icon: String,
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ResumeSection {
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    pub blocks: Vec<ResumeBlock>,
}

/// Entry 块拥有其后直到下一个 Entry 或模块标题之前的正文块。
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ResumeBlock {
    Paragraph {
        inlines: Vec<ResumeInline>,
    },
    List {
        ordered: bool,
        items: Vec<Vec<ResumeBlock>>,
    },
    Entry {
        title: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        date: Option<String>,
        blocks: Vec<ResumeBlock>,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ResumeInline {
    Text {
        text: String,
    },
    Strong {
        items: Vec<ResumeInline>,
    },
    Emph {
        items: Vec<ResumeInline>,
    },
    Code {
        text: String,
    },
    Link {
        url: String,
        items: Vec<ResumeInline>,
    },
    Break,
}

pub fn section_icon(title: &str) -> Option<&'static str> {
    if title.contains("教育") {
        Some("fa-graduation-cap.svg")
    } else if title.contains("技能") {
        Some("fa-wrench.svg")
    } else if title.contains("实习") || title.contains("工作") || title.contains("职业") {
        Some("fa-building-columns.svg")
    } else if title.contains("项目") {
        Some("fa-code.svg")
    } else if title.contains("开源") {
        Some("fa-github.svg")
    } else if title.contains("荣誉") || title.contains("获奖") {
        Some("fa-award.svg")
    } else if title.contains("总结") || title.contains("简介") || title.contains("关于") {
        Some("info.png")
    } else {
        None
    }
}

pub fn safe_resume_url(url: &str) -> Option<String> {
    let u = url.trim();
    if u.is_empty() || u.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return None;
    }
    let lower = u.to_ascii_lowercase();
    let ok = lower.starts_with("https://")
        || lower.starts_with("http://")
        || lower.starts_with("mailto:")
        || u.starts_with('#')
        || (u.starts_with('/') && !u.starts_with("//") && !u.starts_with("/\\"));
    ok.then(|| u.to_string())
}

#[cfg(feature = "ssr")]
mod parser {
    use super::*;
    use anyhow::{anyhow, bail, Result};
    use comrak::nodes::{AstNode, ListType, NodeValue};
    use comrak::Arena;
    use gray_matter::engine::YAML;
    use gray_matter::Matter;

    #[derive(Debug, Default, Deserialize)]
    #[serde(default)]
    struct ResumeFrontMatter {
        title: Option<String>,
        name: Option<String>,
        headline: Option<String>,
        photo: Option<String>,
        contacts: Vec<ResumeContact>,
        pdf: ResumePdfOptions,
    }

    fn valid_asset_name(name: &str, exts: &[&str]) -> bool {
        !name.is_empty()
            && name.len() <= 100
            && !name.starts_with('.')
            && !name.contains("..")
            && name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
            && name
                .rsplit_once('.')
                .is_some_and(|(_, ext)| exts.contains(&ext.to_ascii_lowercase().as_str()))
    }

    fn push_text(out: &mut Vec<ResumeInline>, s: &str) {
        if s.is_empty() {
            return;
        }
        if let Some(ResumeInline::Text { text }) = out.last_mut() {
            text.push_str(s);
        } else {
            out.push(ResumeInline::Text {
                text: s.to_string(),
            });
        }
    }

    fn parse_inlines<'a>(node: &'a AstNode<'a>) -> Vec<ResumeInline> {
        let mut out = Vec::new();
        for child in node.children() {
            match &child.data.borrow().value {
                NodeValue::Text(s) => push_text(&mut out, s),
                NodeValue::SoftBreak => push_text(&mut out, " "),
                NodeValue::LineBreak => out.push(ResumeInline::Break),
                NodeValue::Code(c) => out.push(ResumeInline::Code {
                    text: c.literal.clone(),
                }),
                NodeValue::Math(m) => push_text(&mut out, &m.literal),
                NodeValue::Strong => out.push(ResumeInline::Strong {
                    items: parse_inlines(child),
                }),
                NodeValue::Emph => out.push(ResumeInline::Emph {
                    items: parse_inlines(child),
                }),
                NodeValue::Link(link) => {
                    let items = parse_inlines(child);
                    if let Some(url) = safe_resume_url(&link.url) {
                        out.push(ResumeInline::Link { url, items });
                    } else {
                        for item in items {
                            match item {
                                ResumeInline::Text { text } => push_text(&mut out, &text),
                                other => out.push(other),
                            }
                        }
                    }
                }
                NodeValue::Image(..) => {
                    for item in parse_inlines(child) {
                        match item {
                            ResumeInline::Text { text } => push_text(&mut out, &text),
                            other => out.push(other),
                        }
                    }
                }
                NodeValue::HtmlInline(..) => {}
                _ => {
                    for item in parse_inlines(child) {
                        match item {
                            ResumeInline::Text { text } => push_text(&mut out, &text),
                            other => out.push(other),
                        }
                    }
                }
            }
        }
        out
    }

    fn plain_text<'a>(node: &'a AstNode<'a>) -> String {
        parse_inlines(node)
            .into_iter()
            .map(|item| match item {
                ResumeInline::Text { text } | ResumeInline::Code { text } => text,
                ResumeInline::Strong { items }
                | ResumeInline::Emph { items }
                | ResumeInline::Link { items, .. } => items
                    .into_iter()
                    .map(|i| match i {
                        ResumeInline::Text { text } | ResumeInline::Code { text } => text,
                        _ => String::new(),
                    })
                    .collect::<String>(),
                ResumeInline::Break => " ".to_string(),
            })
            .collect::<String>()
            .trim()
            .to_string()
    }

    fn split_entry_heading(text: &str) -> (String, Option<String>) {
        let parts = text.rsplit_once('|').or_else(|| text.rsplit_once('｜'));
        match parts {
            Some((title, date)) if !date.trim().is_empty() => {
                (title.trim().to_string(), Some(date.trim().to_string()))
            }
            _ => (text.trim().to_string(), None),
        }
    }

    fn parse_non_heading_blocks<'a>(node: &'a AstNode<'a>) -> Result<Vec<ResumeBlock>> {
        match &node.data.borrow().value {
            NodeValue::Paragraph => Ok(vec![ResumeBlock::Paragraph {
                inlines: parse_inlines(node),
            }]),
            NodeValue::List(list) => {
                let ordered = list.list_type == ListType::Ordered;
                let mut items = Vec::new();
                for item in node.children() {
                    let mut item_blocks = Vec::new();
                    for child in item.children() {
                        item_blocks.extend(parse_non_heading_blocks(child)?);
                    }
                    items.push(item_blocks);
                }
                Ok(vec![ResumeBlock::List { ordered, items }])
            }
            NodeValue::CodeBlock(cb) => Ok(vec![ResumeBlock::Paragraph {
                inlines: vec![ResumeInline::Code {
                    text: cb.literal.trim_end().to_string(),
                }],
            }]),
            NodeValue::BlockQuote => {
                let mut out = Vec::new();
                for child in node.children() {
                    out.extend(parse_non_heading_blocks(child)?);
                }
                Ok(out)
            }
            NodeValue::ThematicBreak | NodeValue::HtmlBlock(..) => Ok(Vec::new()),
            other => bail!("简历正文包含不支持的块级元素：{other:?}，请使用段落、列表或 ### 条目"),
        }
    }

    pub fn parse_resume(raw: &str) -> Result<ResumeDoc> {
        let parsed = Matter::<YAML>::new().parse(raw);
        let fm: ResumeFrontMatter = parsed
            .data
            .as_ref()
            .map(|d| {
                d.deserialize()
                    .map_err(|e| anyhow!("front matter YAML 解析失败：{e}"))
            })
            .transpose()?
            .unwrap_or_default();

        let name = fm
            .name
            .or(fm.title)
            .unwrap_or_else(|| "简历".to_string())
            .trim()
            .to_string();
        let headline = fm
            .headline
            .map(|h| h.trim().to_string())
            .filter(|h| !h.is_empty());
        if let Some(photo) = &fm.photo {
            if !valid_asset_name(photo, &["png", "jpg", "jpeg"]) {
                bail!("photo 必须是 resume/figures/ 下的 png/jpg 文件名，不能包含路径：{photo}");
            }
        }
        for c in &fm.contacts {
            if c.text.trim().is_empty() {
                bail!("contacts 中存在空 text");
            }
            if !valid_asset_name(&c.icon, &["svg", "png"]) {
                bail!(
                    "contact icon 必须是 resume/figures/ 下的 svg/png 文件名：{}",
                    c.icon
                );
            }
        }
        let pdf = fm.pdf;
        for (label, value, min, max) in [
            ("pdf.size_pt", pdf.size_pt, 8.0, 14.0),
            ("pdf.top_cm", pdf.top_cm, 0.3, 5.0),
            ("pdf.bottom_cm", pdf.bottom_cm, 0.3, 5.0),
            ("pdf.left_cm", pdf.left_cm, 0.3, 5.0),
            ("pdf.right_cm", pdf.right_cm, 0.3, 5.0),
        ] {
            if !value.is_finite() || !(min..=max).contains(&value) {
                bail!("{label} 超出合理范围（{min}..={max}）：{value}");
            }
        }

        let arena = Arena::new();
        let mut opts = comrak::Options::default();
        opts.extension.table = true;
        opts.extension.math_dollars = true;
        let root = comrak::parse_document(&arena, &parsed.content, &opts);
        let mut sections: Vec<ResumeSection> = Vec::new();

        for node in root.children() {
            if let NodeValue::Heading(h) = &node.data.borrow().value {
                let heading_text = plain_text(node);
                if heading_text.is_empty() {
                    bail!("标题不能为空");
                }
                if h.level <= 2 {
                    sections.push(ResumeSection {
                        icon: section_icon(&heading_text).map(str::to_string),
                        title: heading_text,
                        blocks: Vec::new(),
                    });
                } else {
                    if sections.is_empty() {
                        sections.push(ResumeSection {
                            title: "个人简介".to_string(),
                            icon: None,
                            blocks: Vec::new(),
                        });
                    }
                    let (title, date) = split_entry_heading(&heading_text);
                    sections
                        .last_mut()
                        .unwrap()
                        .blocks
                        .push(ResumeBlock::Entry {
                            title,
                            date,
                            blocks: Vec::new(),
                        });
                }
            } else {
                let blocks = parse_non_heading_blocks(node)?;
                if sections.is_empty() && blocks.is_empty() {
                    continue;
                }
                if sections.is_empty() {
                    sections.push(ResumeSection {
                        title: "个人简介".to_string(),
                        icon: None,
                        blocks: Vec::new(),
                    });
                }
                let section = sections.last_mut().unwrap();
                for b in blocks {
                    let attach_to_entry = !matches!(b, ResumeBlock::Entry { .. })
                        && matches!(section.blocks.last(), Some(ResumeBlock::Entry { .. }));
                    if attach_to_entry {
                        if let Some(ResumeBlock::Entry { blocks, .. }) = section.blocks.last_mut() {
                            blocks.push(b);
                        }
                    } else {
                        section.blocks.push(b);
                    }
                }
            }
        }

        let contacts = fm
            .contacts
            .into_iter()
            .map(|c| ResumeContact {
                icon: c.icon,
                text: c.text.trim().to_string(),
                url: c.url.and_then(|u| safe_resume_url(&u)),
            })
            .collect();

        Ok(ResumeDoc {
            name,
            headline,
            photo: fm.photo,
            contacts,
            pdf,
            sections,
        })
    }
}

#[cfg(feature = "ssr")]
pub use parser::parse_resume;

#[cfg(all(test, feature = "ssr"))]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"---
title: 简历
name: 周海鹏
headline: 内核 / 虚拟化工程师
contacts:
  - icon: fa-envelope.svg
    text: test@example.com
    url: mailto:test@example.com
  - icon: fa-github.svg
    text: evil
    url: javascript:alert(1)
pdf:
  size_pt: 10.5
  page_break_before: ["实习经历"]
---

## 教育背景

### 某大学 · 硕士 | 2022.09 - 2025.06
研究方向 **安全** & *C#*，含特殊符号 [链接](https://example.com/a?b=1&c=2)。

- 第一项
  - 子项
- 第二项 `code`

### 无日期条目
普通段落
"#;

    #[test]
    fn parses_sections_entries_and_nested_lists() {
        let doc = parse_resume(SAMPLE).unwrap();
        assert_eq!(doc.name, "周海鹏");
        assert_eq!(doc.headline.as_deref(), Some("内核 / 虚拟化工程师"));
        assert_eq!(doc.pdf.page_break_before, vec!["实习经历".to_string()]);
        assert_eq!(doc.contacts.len(), 2);
        assert_eq!(
            doc.contacts[0].url.as_deref(),
            Some("mailto:test@example.com")
        );
        assert_eq!(doc.contacts[1].url, None);
        assert_eq!(doc.sections.len(), 1);
        assert_eq!(
            doc.sections[0].icon.as_deref(),
            Some("fa-graduation-cap.svg")
        );
        assert_eq!(doc.sections[0].blocks.len(), 2);
        let ResumeBlock::Entry {
            title,
            date,
            blocks,
        } = &doc.sections[0].blocks[0]
        else {
            panic!("expected entry");
        };
        assert_eq!(title, "某大学 · 硕士");
        assert_eq!(date.as_deref(), Some("2022.09 - 2025.06"));
        assert_eq!(blocks.len(), 2);
        assert!(
            matches!(&blocks[1], ResumeBlock::List { items, .. } if items.len() == 2 && items[0].len() == 2)
        );

        let json = serde_json::to_string(&doc).unwrap();
        assert!(json.contains("安全"));
        assert!(json.contains("C#"));
    }

    #[test]
    fn rejects_traversal_icons_and_bad_pdf_sizes() {
        let bad_icon = SAMPLE.replace("fa-envelope.svg", "../secret.png");
        assert!(parse_resume(&bad_icon).is_err());
        let bad_photo =
            format!("{SAMPLE}\n").replace("name: 周海鹏", "name: 周海鹏\nphoto: ../../a.jpg");
        assert!(parse_resume(&bad_photo).is_err());
        let bad_size = SAMPLE.replace("size_pt: 10.5", "size_pt: 50");
        assert!(parse_resume(&bad_size).is_err());
    }

    #[test]
    fn blank_or_missing_headline_is_none() {
        let blank =
            parse_resume(&SAMPLE.replace("headline: 内核 / 虚拟化工程师", "headline: \"  \""))
                .unwrap();
        assert_eq!(blank.headline, None);
        let missing = parse_resume("## 项目\n\n正文").unwrap();
        assert_eq!(missing.headline, None);
    }

    #[test]
    fn unsafe_inline_link_keeps_text_without_link() {
        let doc = parse_resume("## 项目\n\n[点击](javascript:alert(1)) 和 [正常](/path)").unwrap();
        let ResumeBlock::Paragraph { inlines } = &doc.sections[0].blocks[0] else {
            panic!("expected paragraph");
        };
        assert!(matches!(&inlines[0], ResumeInline::Text { text } if text == "点击 和 "));
        assert!(matches!(&inlines[1], ResumeInline::Link { url, .. } if url == "/path"));
        assert_eq!(
            safe_resume_url("https://example.com"),
            Some("https://example.com".into())
        );
        assert_eq!(safe_resume_url("//evil.example"), None);
    }
}
