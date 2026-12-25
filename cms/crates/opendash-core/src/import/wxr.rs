use std::collections::BTreeSet;

use super::{
    ActiveItem, ActiveTerm, MAX_WXR_BYTES, MAX_WXR_DEPTH, MAX_WXR_ITEMS, MAX_WXR_TERMS,
    WxrParseError, WxrParsedExport, attr_get, decode_xml_entities, finalize_item_into,
    finalize_term_into, find_tag_close, may_need_more_prefix, normalize_kebab_slug,
    parse_xml_start_tag, utf8_safe_split,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ParserMode {
    Text,
    Cdata,
    Comment,
    ProcessingInstruction,
}

#[derive(Debug, Clone)]
struct OpenTag {
    name: String,
    attrs: Vec<(String, String)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CaptureKind {
    None,
    ChannelTitle,
    ChannelLink,
    BaseSiteUrl,
    TermField,
    ItemField,
    ItemCategory,
    PostMetaKey,
    PostMetaVal,
}

/// Chunked pure-Rust WXR `1.0`–`1.2` XML parser with DTD/entity blocking.
pub struct WxrStreamParser {
    total_bytes: usize,
    item_count: usize,
    mode: ParserMode,
    carry: Vec<u8>,
    stack: Vec<OpenTag>,
    capture: CaptureKind,
    capture_tag: String,
    capture_buf: String,
    active_term: Option<ActiveTerm>,
    active_item: Option<ActiveItem>,
    seen_terms: BTreeSet<(String, String)>,
    seen_channel_element: bool,
    parsed: WxrParsedExport,
}

impl Default for WxrStreamParser {
    fn default() -> Self {
        Self::new()
    }
}

impl WxrStreamParser {
    pub fn new() -> Self {
        Self {
            total_bytes: 0,
            item_count: 0,
            mode: ParserMode::Text,
            carry: Vec::new(),
            stack: Vec::with_capacity(16),
            capture: CaptureKind::None,
            capture_tag: String::new(),
            capture_buf: String::new(),
            active_term: None,
            active_item: None,
            seen_terms: BTreeSet::new(),
            seen_channel_element: false,
            parsed: WxrParsedExport::default(),
        }
    }

    pub fn push_chunk(&mut self, chunk: &[u8]) -> Result<(), WxrParseError> {
        let next_total = self.total_bytes.saturating_add(chunk.len());
        if next_total > MAX_WXR_BYTES {
            return Err(WxrParseError::QuotaExceeded(
                "WXR file exceeds 64 MiB limit.",
            ));
        }
        let strip_bom = self.total_bytes == 0;
        self.total_bytes = next_total;
        let mut buf = std::mem::take(&mut self.carry);
        buf.extend_from_slice(chunk);
        if strip_bom && buf.starts_with(b"\xEF\xBB\xBF") {
            buf.drain(..3);
        }
        self.process_buffer(buf, false)
    }

    pub fn finish(mut self) -> Result<WxrParsedExport, WxrParseError> {
        let buf = std::mem::take(&mut self.carry);
        self.process_buffer(buf, true)?;
        if self.mode != ParserMode::Text || !self.stack.is_empty() || !self.seen_channel_element {
            return Err(WxrParseError::InvalidXml(
                "Truncated or missing WXR <channel> structure.".into(),
            ));
        }
        Ok(self.parsed)
    }

    fn process_buffer(&mut self, buf: Vec<u8>, eof: bool) -> Result<(), WxrParseError> {
        let mut pos = 0usize;
        while pos < buf.len() {
            match self.mode {
                ParserMode::Text => {
                    let Some(rel) = buf[pos..].iter().position(|&b| b == b'<') else {
                        let safe_end = pos
                            + if eof {
                                buf.len() - pos
                            } else {
                                utf8_safe_split(&buf[pos..])
                            };
                        if safe_end > pos {
                            self.append_text_bytes(&buf[pos..safe_end], false)?;
                        }
                        self.carry = buf[safe_end..].to_vec();
                        return Ok(());
                    };
                    if rel > 0 {
                        self.append_text_bytes(&buf[pos..pos + rel], false)?;
                    }
                    pos += rel;
                    let rem = &buf[pos..];
                    if !eof && rem.len() < 10 && may_need_more_prefix(rem) {
                        self.carry = rem.to_vec();
                        return Ok(());
                    }
                    if rem.starts_with(b"<![CDATA[") {
                        pos += 9;
                        self.mode = ParserMode::Cdata;
                    } else if rem.starts_with(b"<!--") {
                        pos += 4;
                        self.mode = ParserMode::Comment;
                    } else if rem.starts_with(b"<?") {
                        pos += 2;
                        self.mode = ParserMode::ProcessingInstruction;
                    } else if rem.starts_with(b"<!") {
                        return Err(WxrParseError::EntityForbidden);
                    } else if let Some(gt_rel) = find_tag_close(rem) {
                        let inner = std::str::from_utf8(&rem[1..gt_rel]).map_err(|_| {
                            WxrParseError::InvalidXml("Invalid UTF-8 inside XML tag.".into())
                        })?;
                        self.handle_tag(inner)?;
                        pos += gt_rel + 1;
                    } else if !eof {
                        self.carry = rem.to_vec();
                        return Ok(());
                    } else {
                        return Err(WxrParseError::InvalidXml("Unclosed XML tag.".into()));
                    }
                }
                ParserMode::Cdata => {
                    if let Some(rel) = buf[pos..].windows(3).position(|w| w == b"]]>") {
                        self.append_text_bytes(&buf[pos..pos + rel], true)?;
                        pos += rel + 3;
                        self.mode = ParserMode::Text;
                    } else if eof {
                        return Err(WxrParseError::InvalidXml(
                            "Unterminated CDATA section.".into(),
                        ));
                    } else {
                        let rem = &buf[pos..];
                        let keep = if rem.ends_with(b"]]") {
                            2
                        } else {
                            usize::from(rem.ends_with(b"]"))
                        };
                        let safe_end =
                            pos + utf8_safe_split(&rem[..rem.len().saturating_sub(keep)]);
                        if safe_end > pos {
                            self.append_text_bytes(&buf[pos..safe_end], true)?;
                        }
                        self.carry = buf[safe_end..].to_vec();
                        return Ok(());
                    }
                }
                ParserMode::Comment => {
                    if let Some(rel) = buf[pos..].windows(3).position(|w| w == b"-->") {
                        pos += rel + 3;
                        self.mode = ParserMode::Text;
                    } else if eof {
                        return Err(WxrParseError::InvalidXml(
                            "Unterminated XML comment.".into(),
                        ));
                    } else {
                        let rem = &buf[pos..];
                        self.carry = rem[rem.len().saturating_sub(2)..].to_vec();
                        return Ok(());
                    }
                }
                ParserMode::ProcessingInstruction => {
                    if let Some(rel) = buf[pos..].windows(2).position(|w| w == b"?>") {
                        pos += rel + 2;
                        self.mode = ParserMode::Text;
                    } else if eof {
                        return Err(WxrParseError::InvalidXml("Unterminated XML PI.".into()));
                    } else {
                        let rem = &buf[pos..];
                        self.carry = rem
                            [rem.len().saturating_sub(usize::from(rem.ends_with(b"?")))..]
                            .to_vec();
                        return Ok(());
                    }
                }
            }
        }
        Ok(())
    }

    fn append_text_bytes(&mut self, bytes: &[u8], is_cdata: bool) -> Result<(), WxrParseError> {
        if self.capture == CaptureKind::None {
            return Ok(());
        }
        let s = std::str::from_utf8(bytes)
            .map_err(|_| WxrParseError::InvalidXml("Invalid UTF-8 text in XML.".into()))?;
        let filtered: String = s
            .chars()
            .filter(|&c| c == '\t' || c == '\n' || c == '\r' || c >= ' ')
            .collect();
        if is_cdata || !filtered.contains('&') {
            self.capture_buf.push_str(&filtered);
        } else {
            self.capture_buf.push_str(&decode_xml_entities(&filtered));
        }
        Ok(())
    }

    fn handle_tag(&mut self, raw_inner: &str) -> Result<(), WxrParseError> {
        let trimmed = raw_inner.trim();
        if trimmed.is_empty() {
            return Err(WxrParseError::InvalidXml("Empty XML tag.".into()));
        }
        if let Some(close_name) = trimmed.strip_prefix('/') {
            let tag = close_name.trim();
            let top = self
                .stack
                .pop()
                .ok_or_else(|| WxrParseError::InvalidXml(format!("Unexpected </{tag}>.")))?;
            if top.name != tag {
                return Err(WxrParseError::InvalidXml(format!(
                    "Mismatched </{tag}> for <{}>.",
                    top.name
                )));
            }
            return self.on_end_element(&top);
        }
        let (self_closing, body) = match trimmed.strip_suffix('/') {
            Some(b) => (true, b.trim()),
            None => (false, trimmed),
        };
        let (name, attrs) = parse_xml_start_tag(body)?;
        if !self_closing && self.stack.len() >= MAX_WXR_DEPTH {
            return Err(WxrParseError::QuotaExceeded(
                "XML nesting exceeds 64 levels.",
            ));
        }
        let open = OpenTag { name, attrs };
        self.on_start_element(&open)?;
        if self_closing {
            self.on_end_element(&open)?;
        } else {
            self.stack.push(open);
        }
        Ok(())
    }

    fn on_start_element(&mut self, open: &OpenTag) -> Result<(), WxrParseError> {
        let depth = self.stack.len();
        let parent = self.stack.last().map(|t| t.name.as_str());
        if open.name == "channel" && parent == Some("rss") {
            self.seen_channel_element = true;
            return Ok(());
        }
        if parent == Some("channel") {
            match open.name.as_str() {
                "title" => self.begin_capture(CaptureKind::ChannelTitle, "title"),
                "link" => self.begin_capture(CaptureKind::ChannelLink, "link"),
                "wp:base_site_url" => {
                    self.begin_capture(CaptureKind::BaseSiteUrl, "wp:base_site_url")
                }
                "wp:category" | "wp:tag" | "wp:term" => {
                    if self.parsed.terms.len() >= MAX_WXR_TERMS {
                        return Err(WxrParseError::QuotaExceeded("WXR exceeds 5,000 terms."));
                    }
                    let tax = match open.name.as_str() {
                        "wp:category" => "category",
                        "wp:tag" => "tag",
                        _ => "",
                    };
                    self.active_term = Some(ActiveTerm {
                        taxonomy: tax.into(),
                        ..Default::default()
                    });
                }
                "item" => {
                    self.item_count += 1;
                    if self.item_count > MAX_WXR_ITEMS {
                        return Err(WxrParseError::QuotaExceeded("WXR exceeds 10,000 items."));
                    }
                    self.active_item = Some(ActiveItem::default());
                }
                _ => {}
            }
            return Ok(());
        }
        if self.active_term.is_some() && depth == 3 {
            self.begin_capture(CaptureKind::TermField, &open.name);
        } else if let Some(ref mut item) = self.active_item {
            if depth == 3 {
                match open.name.as_str() {
                    "wp:postmeta" => item.in_postmeta = true,
                    "category" => self.begin_capture(CaptureKind::ItemCategory, "category"),
                    other => self.begin_capture(CaptureKind::ItemField, other),
                }
            } else if depth == 4 && item.in_postmeta {
                match open.name.as_str() {
                    "wp:meta_key" => self.begin_capture(CaptureKind::PostMetaKey, "wp:meta_key"),
                    "wp:meta_value" => {
                        self.begin_capture(CaptureKind::PostMetaVal, "wp:meta_value")
                    }
                    _ => {}
                }
            }
        }
        Ok(())
    }

    fn on_end_element(&mut self, open: &OpenTag) -> Result<(), WxrParseError> {
        let text = std::mem::take(&mut self.capture_buf);
        let kind = std::mem::replace(&mut self.capture, CaptureKind::None);
        match kind {
            CaptureKind::ChannelTitle if open.name == self.capture_tag => {
                self.parsed.site_title = text.trim().to_owned();
            }
            CaptureKind::ChannelLink
                if open.name == self.capture_tag && !text.trim().is_empty() =>
            {
                self.parsed.site_link = Some(text.trim().to_owned());
            }
            CaptureKind::BaseSiteUrl
                if open.name == self.capture_tag && !text.trim().is_empty() =>
            {
                self.parsed.base_site_url = Some(text.trim().to_owned());
            }
            CaptureKind::TermField if open.name == self.capture_tag => {
                if let Some(ref mut term) = self.active_term {
                    let t = text.trim();
                    match open.name.as_str() {
                        "wp:term_id" => term.term_id = t.to_owned(),
                        "wp:term_taxonomy" => term.taxonomy = t.to_owned(),
                        "wp:category_nicename" | "wp:tag_slug" | "wp:term_slug" => {
                            term.slug = t.to_owned()
                        }
                        "wp:category_parent" | "wp:term_parent" if !t.is_empty() => {
                            term.parent = t.to_owned()
                        }
                        "wp:cat_name" | "wp:tag_name" | "wp:term_name" => term.name = t.to_owned(),
                        "wp:category_description"
                        | "wp:tag_description"
                        | "wp:term_description" => term.description = t.to_owned(),
                        _ => {}
                    }
                }
            }
            CaptureKind::PostMetaKey if open.name == "wp:meta_key" => {
                if let Some(ref mut item) = self.active_item {
                    item.meta_key = text;
                }
            }
            CaptureKind::PostMetaVal if open.name == "wp:meta_value" => {
                if let Some(ref mut item) = self.active_item {
                    item.meta_val = text;
                }
            }
            CaptureKind::ItemCategory if open.name == "category" => {
                if let Some(ref mut item) = self.active_item {
                    let domain = attr_get(&open.attrs, "domain");
                    let nicename = attr_get(&open.attrs, "nicename");
                    let label = text.trim().to_owned();
                    if matches!(domain, "category" | "post_tag")
                        && (!nicename.is_empty() || !label.is_empty())
                    {
                        let slug = if nicename.is_empty() {
                            normalize_kebab_slug(&label, "", "t-", 64)
                        } else {
                            normalize_kebab_slug(nicename, &label, "t-", 64)
                        };
                        let target = if domain == "category" {
                            &mut item.category_refs
                        } else {
                            &mut item.tag_refs
                        };
                        target.push((slug, label));
                    }
                }
            }
            CaptureKind::ItemField if open.name == self.capture_tag => {
                if let Some(ref mut item) = self.active_item {
                    let t = text.trim();
                    match open.name.as_str() {
                        "wp:post_id" => item.post_id = t.to_owned(),
                        "wp:post_type" => item.post_type = t.to_owned(),
                        "wp:status" => item.raw_status = t.to_owned(),
                        "title" => item.title = text,
                        "wp:post_name" => item.slug = t.to_owned(),
                        "link" => item.link = t.to_owned(),
                        "guid" => item.guid = t.to_owned(),
                        "wp:attachment_url" => item.attachment_url = t.to_owned(),
                        "content:encoded" => item.body_html = text,
                        "excerpt:encoded" => item.excerpt = text,
                        "wp:post_parent" => item.parent_post_id = t.to_owned(),
                        "wp:menu_order" => item.menu_order = t.to_owned(),
                        "wp:post_date_gmt" => item.post_date_gmt = t.to_owned(),
                        "wp:post_date" => item.post_date_local = t.to_owned(),
                        _ => {}
                    }
                }
            }
            _ => {}
        }
        match open.name.as_str() {
            "wp:category" | "wp:tag" | "wp:term" => {
                if let Some(term) = self.active_term.take() {
                    finalize_term_into(term, &mut self.seen_terms, &mut self.parsed);
                }
            }
            "wp:postmeta" => {
                if let Some(ref mut item) = self.active_item {
                    let (k, v) = (
                        std::mem::take(&mut item.meta_key),
                        std::mem::take(&mut item.meta_val),
                    );
                    if !k.is_empty() {
                        item.postmeta.push((k, v));
                    }
                    item.in_postmeta = false;
                }
            }
            "item" => {
                if let Some(item) = self.active_item.take() {
                    finalize_item_into(item, &mut self.seen_terms, &mut self.parsed);
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn begin_capture(&mut self, kind: CaptureKind, tag: &str) {
        self.capture = kind;
        self.capture_tag = tag.to_owned();
        self.capture_buf.clear();
    }
}

pub fn parse_wxr_bytes(bytes: &[u8]) -> Result<WxrParsedExport, WxrParseError> {
    let mut parser = WxrStreamParser::new();
    for chunk in bytes.chunks(64 * 1024) {
        parser.push_chunk(chunk)?;
    }
    parser.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_dtd_entity_declarations() {
        let evil =
            b"<?xml version=\"1.0\"?><!DOCTYPE rss [<!ENTITY x \"bomb\">]><rss><channel/></rss>";
        assert_eq!(
            parse_wxr_bytes(evil).unwrap_err(),
            WxrParseError::EntityForbidden
        );
    }

    #[test]
    fn stream_parses_bom_comments_cdata_terms_entries_and_ignored_types() {
        let xml = concat!(
            "\u{FEFF}<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n",
            "<!-- comment --><rss version=\"2.0\"><channel>\n",
            "<title><![CDATA[Tiếng Việt]]></title>\n",
            "<wp:base_site_url>https://old.example.com/blog</wp:base_site_url>\n",
            "<wp:category><wp:term_id>5</wp:term_id><wp:category_nicename>tin-tuc</wp:category_nicename><wp:cat_name><![CDATA[Tin tức]]></wp:cat_name></wp:category>\n",
            "<item><wp:post_id>99</wp:post_id><wp:post_type>attachment</wp:post_type><wp:attachment_url>https://old.example.com/img.png</wp:attachment_url></item>\n",
            "<item><wp:post_id>100</wp:post_id><wp:post_type>product</wp:post_type></item>\n",
            "<item><title>Bài &amp; 1</title><wp:post_id>101</wp:post_id><wp:post_type>post</wp:post_type><wp:status>publish</wp:status><wp:post_name>bai-1</wp:post_name><wp:post_date_gmt>2026-12-20 08:00:00</wp:post_date_gmt><category domain=\"category\" nicename=\"tin-tuc\"><![CDATA[Tin tức]]></category><content:encoded><![CDATA[<p>Hi</p>]]></content:encoded><wp:postmeta><wp:meta_key>_thumbnail_id</wp:meta_key><wp:meta_value>99</wp:meta_value></wp:postmeta></item>\n",
            "</channel></rss>"
        );
        let mut p = WxrStreamParser::new();
        for c in xml.as_bytes().chunks(7) {
            p.push_chunk(c).unwrap();
        }
        let parsed = p.finish().unwrap();
        assert_eq!(parsed.site_title, "Tiếng Việt");
        assert_eq!(parsed.terms.len(), 1);
        assert_eq!(parsed.attachments.len(), 1);
        assert_eq!(parsed.ignored_post_types.get("product"), Some(&1));
        assert_eq!(
            parsed.entries[0].post_date_gmt.as_deref(),
            Some("2026-12-20T08:00:00Z")
        );
        assert_eq!(
            parsed.entries[0].thumbnail_attachment_id.as_deref(),
            Some("99")
        );
    }
}
