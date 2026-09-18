use encoding_rs::GBK;
use std::{
    collections::{HashMap, HashSet},
    fs::File,
    io::{Read, Seek},
    path::{Path, PathBuf},
};
use zip::ZipArchive;

#[derive(Clone, Debug)]
pub struct Chapter {
    pub title: String,
    pub paragraph: usize,
    pub depth: usize,
}

#[derive(Clone, Debug)]
pub struct BookDocument {
    pub title: String,
    pub path: PathBuf,
    pub paragraphs: Vec<BookBlock>,
    pub chapters: Vec<Chapter>,
    pub link_targets: HashMap<String, usize>,
}

#[derive(Clone, Debug)]
pub enum BookBlock {
    Text {
        value: String,
        role: TextRole,
        styles: Vec<InlineStyleSpan>,
        links: Vec<LinkSpan>,
    },
    Image {
        bytes: Vec<u8>,
        alt: String,
    },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InlineStyle {
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
    pub superscript: bool,
    pub subscript: bool,
}

#[derive(Clone, Debug, Default)]
pub struct InlineStyleSpan {
    pub start: usize,
    pub end: usize,
    pub style: InlineStyle,
}

#[derive(Clone, Debug, Default)]
pub struct LinkSpan {
    pub start: usize,
    pub end: usize,
    pub target: String,
    pub footnote: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TextRole {
    #[default]
    Normal,
    ActTitle,
    SceneTitle,
    Dialogue {
        speaker_end: usize,
    },
    StageDirection,
    CastHeading,
    CastEntry,
    Verse,
}

fn text_block(value: impl Into<String>) -> BookBlock {
    BookBlock::Text {
        value: value.into(),
        role: TextRole::Normal,
        styles: Vec::new(),
        links: Vec::new(),
    }
}

pub fn load_book(path: &Path) -> Result<BookDocument, String> {
    match path
        .extension()
        .and_then(|value| value.to_str())
        .map(str::to_ascii_lowercase)
    {
        Some(extension) if extension == "txt" => load_txt(path),
        Some(extension) if extension == "epub" => load_epub(path),
        _ => Err("目前仅支持 EPUB 和 TXT".into()),
    }
}

fn title_from_path(path: &Path) -> String {
    path.file_stem()
        .map(|value| value.to_string_lossy().into_owned())
        .unwrap_or_else(|| "未命名书籍".into())
}

fn decode_text(bytes: &[u8]) -> String {
    if bytes.starts_with(&[0xff, 0xfe]) {
        let words: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
            .collect();
        return String::from_utf16_lossy(&words);
    }
    if bytes.starts_with(&[0xfe, 0xff]) {
        let words: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|pair| u16::from_be_bytes([pair[0], pair[1]]))
            .collect();
        return String::from_utf16_lossy(&words);
    }
    let utf8 = bytes.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(bytes);
    if let Ok(text) = std::str::from_utf8(utf8) {
        return text.to_owned();
    }
    let (text, _, _) = GBK.decode(bytes);
    text.into_owned()
}

fn normalize_text_paragraphs(text: &str) -> Vec<String> {
    let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
    let mut result = Vec::new();
    let mut pending = String::new();
    for line in normalized.lines() {
        let line = line.trim_matches([' ', '\t', '\u{3000}']);
        if line.is_empty() {
            if !pending.is_empty() {
                result.push(std::mem::take(&mut pending));
            }
            if !result.is_empty() && result.last().is_some_and(|value| !value.is_empty()) {
                result.push(String::new());
            }
        } else {
            if !pending.is_empty() {
                pending.push(' ');
            }
            pending.push_str(line);
        }
    }
    if !pending.is_empty() {
        result.push(pending);
    }
    if result.is_empty() && !normalized.trim().is_empty() {
        result.push(normalized.trim().to_owned());
    }
    result
}

fn drama_lines(text: &str) -> Vec<String> {
    text.replace("\r\n", "\n")
        .replace('\r', "\n")
        .lines()
        .map(|line| line.trim_matches([' ', '\t', '\u{3000}']).to_owned())
        .collect()
}

fn act_or_scene_title(value: &str) -> Option<TextRole> {
    let value = value.trim();
    let upper = value.to_ascii_uppercase();
    let short = value.chars().count() <= 40;
    if short
        && ((value.starts_with('第') && value.contains(['幕', '折']))
            || upper.starts_with("ACT ")
            || upper == "ACT")
    {
        Some(TextRole::ActTitle)
    } else if short
        && ((value.starts_with('第') && value.contains(['场', '景']))
            || upper.starts_with("SCENE ")
            || upper == "SCENE")
    {
        Some(TextRole::SceneTitle)
    } else {
        None
    }
}

fn is_cast_heading(value: &str) -> bool {
    matches!(
        value.trim(),
        "剧中人物" | "人物表" | "出场人物" | "登场人物" | "角色表"
    ) || matches!(
        value.trim().to_ascii_lowercase().as_str(),
        "dramatis personae" | "characters" | "cast"
    )
}

fn is_stage_direction(value: &str) -> bool {
    let value = value.trim();
    if value.chars().count() > 120 {
        return false;
    }
    (value.starts_with('（') && value.ends_with('）'))
        || (value.starts_with('(') && value.ends_with(')'))
        || (value.starts_with('【') && value.ends_with('】'))
        || (value.starts_with('[') && value.ends_with(']'))
        || value.starts_with("舞台说明")
        || value.starts_with("场景：")
        || value.starts_with("地点：")
        || value.starts_with("时间：")
}

fn clean_speaker(value: &str) -> Option<String> {
    let value = value.trim_matches([' ', '\t', '\u{3000}', '：', ':', '—', '-']);
    let count = value.chars().count();
    if count == 0
        || count > 14
        || value
            .chars()
            .any(|ch| "，。！？；,.!?;“”\"()（）[]【】".contains(ch))
    {
        return None;
    }
    if value.ends_with(['说', '问', '道', '答']) {
        return None;
    }
    Some(value.to_owned())
}

fn dialogue_candidate(value: &str) -> Option<(String, usize)> {
    let value = value.trim();
    for delimiter in ['：', ':'] {
        if let Some(index) = value.find(delimiter) {
            let speaker = clean_speaker(&value[..index])?;
            if value[index + delimiter.len_utf8()..].trim().is_empty() {
                return None;
            }
            let speaker_end = value[..index + delimiter.len_utf8()].encode_utf16().count();
            return Some((speaker, speaker_end));
        }
    }
    let mut whitespace_start = None;
    let mut whitespace_end = None;
    for (index, ch) in value.char_indices() {
        if ch.is_whitespace() || ch == '\u{3000}' {
            whitespace_start.get_or_insert(index);
            whitespace_end = Some(index + ch.len_utf8());
        } else if whitespace_start.is_some() {
            break;
        }
    }
    let (start, end) = (whitespace_start?, whitespace_end?);
    let speaker = clean_speaker(&value[..start])?;
    if value[end..].trim().is_empty() {
        return None;
    }
    Some((speaker, value[..end].encode_utf16().count()))
}

/// Classify one logical document/chapter. It deliberately requires repeated
/// speaker structure, so an occasional “某人说：” in a novel cannot activate
/// drama layout.
fn classify_drama(blocks: &mut [BookBlock]) -> bool {
    let mut candidates = Vec::new();
    let mut frequencies: HashMap<String, usize> = HashMap::new();
    let mut explicit_structure = 0usize;
    for (index, block) in blocks.iter().enumerate() {
        let BookBlock::Text { value, role, .. } = block else {
            continue;
        };
        if *role != TextRole::Normal {
            explicit_structure += 3;
            continue;
        }
        if act_or_scene_title(value).is_some() {
            explicit_structure += 2;
        }
        if is_cast_heading(value) {
            explicit_structure += 2;
        }
        if let Some((speaker, end)) = dialogue_candidate(value) {
            *frequencies.entry(speaker.clone()).or_default() += 1;
            candidates.push((index, speaker, end));
        }
    }
    let repeated: Vec<_> = candidates
        .iter()
        .filter(|(_, speaker, _)| frequencies.get(speaker).copied().unwrap_or(0) >= 2)
        .cloned()
        .collect();
    let distinct = repeated
        .iter()
        .map(|(_, speaker, _)| speaker)
        .collect::<HashSet<_>>()
        .len();
    let is_drama = (repeated.len() >= 4 && distinct >= 2)
        || (explicit_structure >= 2 && repeated.len() >= 2)
        || explicit_structure >= 6;
    if !is_drama {
        return false;
    }

    let mut in_cast = false;
    let repeated_indices: HashMap<usize, usize> = repeated
        .into_iter()
        .map(|(index, _, end)| (index, end))
        .collect();
    for (index, block) in blocks.iter_mut().enumerate() {
        let BookBlock::Text { value, role, .. } = block else {
            continue;
        };
        if *role != TextRole::Normal {
            continue;
        }
        if let Some(title_role) = act_or_scene_title(value) {
            *role = title_role;
            in_cast = false;
        } else if is_cast_heading(value) {
            *role = TextRole::CastHeading;
            in_cast = true;
        } else if let Some(&speaker_end) = repeated_indices.get(&index) {
            *role = TextRole::Dialogue { speaker_end };
            in_cast = false;
        } else if is_stage_direction(value) {
            *role = TextRole::StageDirection;
        } else if in_cast && !value.trim().is_empty() {
            *role = TextRole::CastEntry;
        }
    }
    true
}

fn load_txt(path: &Path) -> Result<BookDocument, String> {
    let bytes = std::fs::read(path).map_err(|error| format!("无法读取 TXT：{error}"))?;
    let decoded = decode_text(&bytes);
    let raw_lines = drama_lines(&decoded);
    let mut drama_blocks: Vec<BookBlock> = raw_lines.iter().cloned().map(text_block).collect();
    let detected_drama = classify_drama(&mut drama_blocks);
    let mut paragraphs = if detected_drama {
        drama_blocks
    } else {
        normalize_text_paragraphs(&decoded)
            .into_iter()
            .map(text_block)
            .collect()
    };
    if paragraphs.is_empty() {
        return Err("TXT 没有可阅读内容".into());
    }
    let mut chapters: Vec<Chapter> = paragraphs
        .iter()
        .enumerate()
        .filter_map(|(paragraph, block)| match block {
            BookBlock::Text { value, role, .. }
                if looks_like_heading(value)
                    || matches!(role, TextRole::ActTitle | TextRole::SceneTitle) =>
            {
                Some(Chapter {
                    title: value.trim().to_owned(),
                    paragraph,
                    depth: usize::from(matches!(role, TextRole::SceneTitle)),
                })
            }
            _ => None,
        })
        .collect();
    if chapters.is_empty() {
        chapters.push(Chapter {
            title: "正文".into(),
            paragraph: 0,
            depth: 0,
        });
    }
    Ok(BookDocument {
        title: title_from_path(path),
        path: path.to_owned(),
        paragraphs: std::mem::take(&mut paragraphs),
        chapters,
        link_targets: HashMap::new(),
    })
}

fn looks_like_heading(value: &str) -> bool {
    let value = value.trim();
    let count = value.chars().count();
    if count == 0 || count > 40 || value.ends_with(['。', '！', '？', '；', '，']) {
        return false;
    }
    if matches!(
        value,
        "序" | "序言" | "前言" | "引言" | "楔子" | "后记" | "尾声" | "附录"
    ) {
        return true;
    }
    if let Some(rest) = value.strip_prefix('第') {
        return ["章", "回", "节", "卷", "篇", "部"].iter().any(|marker| {
            rest.find(marker)
                .is_some_and(|index| index > 0 && index <= 12)
        });
    }
    false
}

fn zip_read<R: Read + Seek>(archive: &mut ZipArchive<R>, name: &str) -> Option<Vec<u8>> {
    let normalized = name.replace('\\', "/");
    let mut file = archive.by_name(&normalized).ok()?;
    let mut bytes = Vec::with_capacity(file.size() as usize);
    file.read_to_end(&mut bytes).ok()?;
    Some(bytes)
}

fn attribute(tag: &str, name: &str) -> Option<String> {
    let lower = tag.to_ascii_lowercase();
    let mut cursor = 0;
    while let Some(found) = lower[cursor..].find(name) {
        let start = cursor + found;
        let before = lower[..start].chars().next_back();
        let after = start + name.len();
        if before.is_none_or(|value| value.is_ascii_whitespace() || value == '<') {
            let rest = &tag[after..];
            let rest = rest.trim_start();
            if let Some(rest) = rest.strip_prefix('=') {
                let rest = rest.trim_start();
                let quote = rest.chars().next()?;
                if quote == '"' || quote == '\'' {
                    let value = &rest[quote.len_utf8()..];
                    return value.find(quote).map(|end| decode_entities(&value[..end]));
                }
            }
        }
        cursor = after;
    }
    None
}

fn tags<'a>(document: &'a str, name: &str) -> impl Iterator<Item = &'a str> {
    let needle = format!("<{name}");
    let lower = document.to_ascii_lowercase();
    let mut positions = Vec::new();
    let mut cursor = 0;
    while let Some(found) = lower[cursor..].find(&needle) {
        let start = cursor + found;
        if let Some(end) = document[start..].find('>') {
            positions.push((start, start + end + 1));
            cursor = start + end + 1;
        } else {
            break;
        }
    }
    positions
        .into_iter()
        .map(|(start, end)| &document[start..end])
}

fn parent_path(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(parent, _)| parent)
}

fn resolve_path(base: &str, reference: &str) -> String {
    let reference = reference
        .split('#')
        .next()
        .unwrap_or(reference)
        .replace('\\', "/");
    let combined = if base.is_empty() {
        reference
    } else {
        format!("{base}/{reference}")
    };
    let mut parts = Vec::new();
    for part in combined.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            value => parts.push(value),
        }
    }
    parts.join("/")
}

fn decode_entities(value: &str) -> String {
    let mut output = String::with_capacity(value.len());
    let mut rest = value;
    while let Some(index) = rest.find('&') {
        output.push_str(&rest[..index]);
        rest = &rest[index..];
        let Some(end) = rest.find(';') else {
            output.push_str(rest);
            return output;
        };
        let entity = &rest[1..end];
        let decoded = match entity {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            "nbsp" => Some(' '),
            value if value.starts_with("#x") || value.starts_with("#X") => {
                u32::from_str_radix(&value[2..], 16)
                    .ok()
                    .and_then(char::from_u32)
            }
            value if value.starts_with('#') => value[1..].parse().ok().and_then(char::from_u32),
            _ => None,
        };
        if let Some(character) = decoded {
            output.push(character);
        } else {
            output.push_str(&rest[..=end]);
        }
        rest = &rest[end + 1..];
    }
    output.push_str(rest);
    output
}

enum HtmlPiece {
    Text {
        value: String,
        role: TextRole,
        styles: Vec<InlineStyleSpan>,
        links: Vec<LinkSpan>,
    },
    Image {
        source: String,
        alt: String,
    },
}

#[derive(Default)]
struct HtmlTextBuilder {
    value: String,
    role: TextRole,
    styles: Vec<InlineStyleSpan>,
    links: Vec<LinkSpan>,
    space_pending: bool,
}

fn append_html_text(
    builder: &mut HtmlTextBuilder,
    raw: &str,
    style: InlineStyle,
    link: Option<(&str, bool)>,
) {
    let decoded = decode_entities(raw);
    let leading_space = decoded.chars().next().is_some_and(char::is_whitespace);
    let trailing_space = decoded.chars().next_back().is_some_and(char::is_whitespace);
    let compact = decoded.split_whitespace().collect::<Vec<_>>().join(" ");
    if compact.is_empty() {
        builder.space_pending |= leading_space || trailing_space;
        return;
    }
    if !builder.value.is_empty() && (builder.space_pending || leading_space) {
        builder.value.push(' ');
    }
    let start = builder.value.encode_utf16().count();
    builder.value.push_str(&compact);
    let end = builder.value.encode_utf16().count();
    if style != InlineStyle::default() {
        builder.styles.push(InlineStyleSpan { start, end, style });
    }
    if let Some((target, footnote)) = link {
        builder.links.push(LinkSpan {
            start,
            end,
            target: target.to_owned(),
            footnote,
        });
    }
    builder.space_pending = trailing_space;
}

fn finish_html_text(builder: &mut HtmlTextBuilder, pieces: &mut Vec<HtmlPiece>, allow_empty: bool) {
    if !builder.value.is_empty() || allow_empty {
        // Many Chinese EPUB generators omit epub:type="noteref" entirely and
        // emit only a short linked marker such as [1], ① or *.
        for link in &mut builder.links {
            if link.footnote || !link.target.contains('#') { continue; }
            let marker = builder.value.encode_utf16().skip(link.start)
                .take(link.end.saturating_sub(link.start)).collect::<Vec<_>>();
            let marker = String::from_utf16_lossy(&marker);
            let compact = marker.trim_matches(|character: char| {
                character.is_whitespace() || "[]【】()（）〔〕［］^*†‡".contains(character)
            });
            if marker.chars().count() <= 8
                && !compact.is_empty()
                && compact.chars().all(|character| character.is_ascii_digit()
                    || matches!(character, '①'..='⑳' | '一' | '二' | '三' | '四' | '五'
                        | '六' | '七' | '八' | '九' | '十'))
            {
                link.footnote = true;
            }
        }
        let role = if let TextRole::Dialogue { .. } = builder.role {
            TextRole::Dialogue {
                speaker_end: dialogue_candidate(&builder.value)
                    .map(|(_, end)| end)
                    .unwrap_or(0),
            }
        } else {
            builder.role
        };
        pieces.push(HtmlPiece::Text {
            value: std::mem::take(&mut builder.value),
            role,
            styles: std::mem::take(&mut builder.styles),
            links: std::mem::take(&mut builder.links),
        });
    }
    builder.role = TextRole::Normal;
    builder.space_pending = false;
}

fn semantic_text_role(tag: &str, name: &str) -> Option<TextRole> {
    let value = format!(
        "{} {} {}",
        attribute(tag, "epub:type").unwrap_or_default(),
        attribute(tag, "class").unwrap_or_default(),
        attribute(tag, "role").unwrap_or_default()
    )
    .to_ascii_lowercase()
    .replace(['_', '-'], " ");
    if value.contains("stage direction") || value.contains("stage") {
        Some(TextRole::StageDirection)
    } else if value.contains("dramatis personae") || value.contains("cast heading") {
        Some(TextRole::CastHeading)
    } else if value.contains("persona") || value.contains("character") {
        Some(TextRole::CastEntry)
    } else if value.contains("dialogue") || value.contains("speech") || value.contains("speaker") {
        Some(TextRole::Dialogue { speaker_end: 0 })
    } else if value.contains("verse") || value.contains("z3998:line") || name == "verse" {
        Some(TextRole::Verse)
    } else if value.split_whitespace().any(|part| part == "act") {
        Some(TextRole::ActTitle)
    } else if value.split_whitespace().any(|part| part == "scene") {
        Some(TextRole::SceneTitle)
    } else {
        None
    }
}

fn html_content(html: &str) -> (Vec<HtmlPiece>, HashMap<String, usize>) {
    let lower = html.to_ascii_lowercase();
    let html = lower
        .find("<body")
        .and_then(|start| {
            let content_start = start + lower[start..].find('>')? + 1;
            let content_end = lower[content_start..]
                .find("</body>")
                .map(|end| content_start + end)
                .unwrap_or(html.len());
            html.get(content_start..content_end)
        })
        .unwrap_or(html);
    let mut pieces = Vec::new();
    let mut anchors = HashMap::new();
    let mut builder = HtmlTextBuilder::default();
    let mut style = InlineStyle::default();
    let mut link: Option<(String, bool)> = None;
    let mut stack: Vec<(String, InlineStyle, Option<(String, bool)>)> = Vec::new();
    let mut hidden_depth = 0usize;
    let mut cursor = 0usize;
    while let Some(found) = html[cursor..].find('<') {
        let start = cursor + found;
        if hidden_depth == 0 {
            append_html_text(
                &mut builder,
                &html[cursor..start],
                style,
                link.as_ref().map(|(a, b)| (a.as_str(), *b)),
            );
        }
        let Some(relative_end) = html[start..].find('>') else {
            break;
        };
        let end = start + relative_end + 1;
        let tag = &html[start + 1..end - 1];
        let normalized = tag.trim().to_ascii_lowercase();
        let closing = normalized.starts_with('/');
        let self_closing = normalized.ends_with('/');
        let name = normalized
            .trim_start_matches('/')
            .trim_end_matches('/')
            .split_whitespace()
            .next()
            .unwrap_or("");

        if !closing && let Some(id) = attribute(tag, "id").or_else(|| attribute(tag, "name")) {
            anchors.entry(id).or_insert(pieces.len());
        }
        if matches!(name, "head" | "script" | "style") {
            if closing {
                hidden_depth = hidden_depth.saturating_sub(1);
            } else {
                hidden_depth += 1;
            }
            cursor = end;
            continue;
        }
        if hidden_depth > 0 {
            cursor = end;
            continue;
        }

        let block = matches!(
            name,
            "p" | "div" | "li" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "blockquote" | "section"
        );
        if block {
            if closing {
                let empty = name == "p" && builder.value.is_empty();
                finish_html_text(&mut builder, &mut pieces, empty);
            } else {
                finish_html_text(&mut builder, &mut pieces, false);
                builder.role = semantic_text_role(tag, name).unwrap_or(TextRole::Normal);
            }
        } else if name == "br" {
            finish_html_text(&mut builder, &mut pieces, false);
        } else if !closing && name == "img" {
            finish_html_text(&mut builder, &mut pieces, false);
            if let Some(source) = attribute(tag, "src") {
                pieces.push(HtmlPiece::Image {
                    source,
                    alt: attribute(tag, "alt").unwrap_or_default(),
                });
            }
        } else if closing {
            if let Some(position) = stack.iter().rposition(|(open, _, _)| open == name) {
                let (_, previous_style, previous_link) = stack.remove(position);
                style = previous_style;
                link = previous_link;
            }
        } else {
            stack.push((name.to_owned(), style, link.clone()));
            match name {
                "b" | "strong" => style.bold = true,
                "i" | "em" | "cite" => style.italic = true,
                "u" => style.underline = true,
                "s" | "strike" | "del" => style.strike = true,
                "sup" => style.superscript = true,
                "sub" => style.subscript = true,
                "a" => {
                    if let Some(href) = attribute(tag, "href") {
                        let kind = format!("{} {} {}",
                            attribute(tag, "epub:type").unwrap_or_default(),
                            attribute(tag, "role").unwrap_or_default(),
                            attribute(tag, "class").unwrap_or_default()).to_ascii_lowercase();
                        let target_hint = href.to_ascii_lowercase();
                        let fragment = target_hint.split('#').next_back().unwrap_or("");
                        link = Some((
                            href,
                            style.superscript
                                || kind.contains("noteref")
                                || kind.contains("footnote")
                                || kind.contains("doc-note")
                                || target_hint.contains("footnote")
                                || target_hint.contains("endnote")
                                || fragment.starts_with("ft")
                                || fragment.starts_with("_ftn")
                                || fragment.starts_with("note")
                                || fragment.starts_with("zhushi"),
                        ));
                    }
                }
                _ => {}
            }
            if self_closing {
                if let Some((_, old_style, old_link)) = stack.pop() {
                    style = old_style;
                    link = old_link;
                }
            }
        }
        cursor = end;
    }
    if hidden_depth == 0 {
        append_html_text(
            &mut builder,
            &html[cursor..],
            style,
            link.as_ref().map(|(a, b)| (a.as_str(), *b)),
        );
    }
    finish_html_text(&mut builder, &mut pieces, false);
    (pieces, anchors)
}

fn html_paragraphs(html: &str) -> Vec<String> {
    html_content(html)
        .0
        .into_iter()
        .filter_map(|piece| match piece {
            HtmlPiece::Text { value, .. } => Some(value),
            HtmlPiece::Image { .. } => None,
        })
        .collect()
}

fn chapter_title(html: &str, fallback: usize) -> String {
    let lower = html.to_ascii_lowercase();
    for name in ["h1", "h2", "h3", "title"] {
        let open = format!("<{name}");
        let close = format!("</{name}>");
        if let Some(start) = lower.find(&open)
            && let Some(open_end) = lower[start..].find('>')
        {
            let content_start = start + open_end + 1;
            if let Some(end) = lower[content_start..].find(&close) {
                let values = html_paragraphs(&html[content_start..content_start + end]);
                if let Some(value) = values.first() {
                    return value.clone();
                }
            }
        }
    }
    format!("第 {} 章", fallback + 1)
}

fn percent_decode(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut output = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%'
            && index + 2 < bytes.len()
            && let (Some(high), Some(low)) = (hex(bytes[index + 1]), hex(bytes[index + 2]))
        {
            output.push((high << 4) | low);
            index += 3;
        } else {
            output.push(bytes[index]);
            index += 1;
        }
    }
    String::from_utf8_lossy(&output).into_owned()
}

fn hex(value: u8) -> Option<u8> {
    match value {
        b'0'..=b'9' => Some(value - b'0'),
        b'a'..=b'f' => Some(value - b'a' + 10),
        b'A'..=b'F' => Some(value - b'A' + 10),
        _ => None,
    }
}

fn resolve_reference(base: &str, reference: &str) -> String {
    let reference = reference.split('?').next().unwrap_or(reference);
    let (path, fragment) = reference.split_once('#').unwrap_or((reference, ""));
    let mut result = resolve_path(base, &percent_decode(path));
    if !fragment.is_empty() {
        result.push('#');
        result.push_str(&percent_decode(fragment));
    }
    result
}

fn resolve_link_reference(document_path: &str, reference: &str) -> String {
    if reference.starts_with('#') {
        format!("{}{}", document_path, percent_decode(reference))
    } else {
        resolve_reference(parent_path(document_path), reference)
    }
}

fn nav_entries(document: &str, base: &str) -> Vec<(String, String, usize)> {
    let lower = document.to_ascii_lowercase();
    let mut entries = Vec::new();
    let mut cursor = 0;
    let mut depth = 0usize;
    while let Some(found) = lower[cursor..].find('<') {
        let start = cursor + found;
        let Some(relative_end) = lower[start..].find('>') else {
            break;
        };
        let end = start + relative_end + 1;
        let tag = &document[start..end];
        let normalized = tag[1..tag.len() - 1].trim().to_ascii_lowercase();
        let closing = normalized.starts_with('/');
        let name = normalized
            .trim_start_matches('/')
            .split_whitespace()
            .next()
            .unwrap_or("");
        if closing && matches!(name, "ol" | "ul") {
            depth = depth.saturating_sub(1);
        }
        if !closing && name == "a" {
            if let Some(href) = attribute(tag, "href")
                && let Some(close) = lower[end..].find("</a>")
            {
                let title = html_paragraphs(&document[end..end + close]).join(" ");
                if !title.trim().is_empty() {
                    entries.push((
                        title.trim().to_owned(),
                        resolve_reference(base, &href),
                        depth.saturating_sub(1),
                    ));
                }
                cursor = end + close + 4;
                continue;
            }
        }
        if !closing && matches!(name, "ol" | "ul") {
            depth += 1;
        }
        cursor = end;
    }
    entries
}

fn ncx_entries(document: &str, base: &str) -> Vec<(String, String, usize)> {
    let lower = document.to_ascii_lowercase();
    let mut entries = Vec::new();
    let mut labels: Vec<String> = Vec::new();
    let mut depth = 0usize;
    let mut cursor = 0;
    while let Some(found) = lower[cursor..].find('<') {
        let start = cursor + found;
        let Some(relative_end) = lower[start..].find('>') else {
            break;
        };
        let end = start + relative_end + 1;
        let tag = &document[start..end];
        let normalized = tag[1..tag.len() - 1].trim().to_ascii_lowercase();
        let closing = normalized.starts_with('/');
        let name = normalized
            .trim_start_matches('/')
            .split_whitespace()
            .next()
            .unwrap_or("");
        if closing && name == "navpoint" {
            depth = depth.saturating_sub(1);
            labels.truncate(depth + 1);
        } else if !closing && name == "navpoint" {
            if labels.len() <= depth {
                labels.resize(depth + 1, String::new());
            }
            labels[depth].clear();
            depth += 1;
        } else if !closing && name == "text" {
            if let Some(close) = lower[end..].find("</text>") {
                let title = html_paragraphs(&document[end..end + close]).join(" ");
                if depth > 0 {
                    if labels.len() < depth {
                        labels.resize(depth, String::new());
                    }
                    labels[depth - 1] = title;
                }
                cursor = end + close + 7;
                continue;
            }
        } else if !closing
            && name == "content"
            && let Some(source) = attribute(tag, "src")
        {
            let title = labels
                .get(depth.saturating_sub(1))
                .cloned()
                .unwrap_or_default();
            if !title.trim().is_empty() {
                entries.push((
                    title,
                    resolve_reference(base, &source),
                    depth.saturating_sub(1),
                ));
            }
        }
        cursor = end;
    }
    entries
}

fn load_epub(path: &Path) -> Result<BookDocument, String> {
    let file = File::open(path).map_err(|error| format!("无法打开 EPUB：{error}"))?;
    let mut archive = ZipArchive::new(file).map_err(|error| format!("EPUB ZIP 无效：{error}"))?;
    let container = zip_read(&mut archive, "META-INF/container.xml")
        .ok_or_else(|| "EPUB 缺少 META-INF/container.xml".to_string())?;
    let container = decode_text(&container);
    let rootfile = tags(&container, "rootfile")
        .find_map(|tag| attribute(tag, "full-path"))
        .ok_or_else(|| "EPUB 没有声明 OPF 路径".to_string())?;
    let opf = zip_read(&mut archive, &rootfile).ok_or_else(|| "无法读取 EPUB OPF".to_string())?;
    let opf = decode_text(&opf);
    let base = parent_path(&rootfile);
    let mut manifest = HashMap::new();
    for tag in tags(&opf, "item") {
        if tag.to_ascii_lowercase().starts_with("<itemref") {
            continue;
        }
        if let (Some(id), Some(href)) = (attribute(tag, "id"), attribute(tag, "href")) {
            let media = attribute(tag, "media-type").unwrap_or_default();
            let properties = attribute(tag, "properties").unwrap_or_default();
            manifest.insert(id, (href, media, properties));
        }
    }
    let mut paragraphs = Vec::new();
    let mut fallback_chapters = Vec::new();
    let mut locations = HashMap::new();
    let mut seen_images = HashSet::new();
    let cover_id = tags(&opf, "meta").find_map(|tag| {
        (attribute(tag, "name").as_deref() == Some("cover"))
            .then(|| attribute(tag, "content"))
            .flatten()
    });
    let cover_item = manifest
        .iter()
        .find(|(_, (_, _, properties))| {
            properties
                .split_whitespace()
                .any(|value| value == "cover-image")
        })
        .or_else(|| cover_id.as_ref().and_then(|id| manifest.get_key_value(id)));
    if let Some((_, (href, media, _))) = cover_item
        && media.starts_with("image/")
    {
        let cover_path = resolve_path(base, href);
        if let Some(bytes) = zip_read(&mut archive, &cover_path) {
            seen_images.insert(cover_path);
            paragraphs.push(BookBlock::Image {
                bytes,
                alt: "封面".into(),
            });
        }
    }
    for tag in tags(&opf, "itemref") {
        let Some(idref) = attribute(tag, "idref") else {
            continue;
        };
        let Some((href, media, properties)) = manifest.get(&idref) else {
            continue;
        };
        if properties.split_whitespace().any(|value| value == "nav") {
            continue;
        }
        if !(media.contains("html")
            || href.ends_with(".xhtml")
            || href.ends_with(".html")
            || href.ends_with(".htm"))
        {
            continue;
        }
        let full_path = resolve_path(base, href);
        let Some(bytes) = zip_read(&mut archive, &full_path) else {
            continue;
        };
        let html = decode_text(&bytes);
        let (content, anchors) = html_content(&html);
        if content.is_empty() {
            continue;
        }
        let start = paragraphs.len();
        let mut positions = Vec::with_capacity(content.len() + 1);
        let html_base = parent_path(&full_path);
        for piece in content {
            positions.push(paragraphs.len() - start);
            match piece {
                HtmlPiece::Text {
                    value,
                    role,
                    styles,
                    mut links,
                } => {
                    for link in &mut links {
                        link.target = resolve_link_reference(&full_path, &link.target);
                    }
                    paragraphs.push(BookBlock::Text {
                        value,
                        role,
                        styles,
                        links,
                    });
                }
                HtmlPiece::Image { source, alt } => {
                    if !source.starts_with("data:") {
                        let image_path = resolve_path(
                            html_base,
                            &percent_decode(source.split(['#', '?']).next().unwrap_or(&source)),
                        );
                        if seen_images.insert(image_path.clone())
                            && let Some(bytes) = zip_read(&mut archive, &image_path)
                        {
                            paragraphs.push(BookBlock::Image { bytes, alt });
                        } else if !alt.trim().is_empty() {
                            paragraphs.push(text_block(alt));
                        }
                    }
                }
            }
        }
        positions.push(paragraphs.len() - start);
        if paragraphs.len() == start {
            continue;
        }
        classify_drama(&mut paragraphs[start..]);
        locations.insert(full_path.clone(), start);
        for (anchor, offset) in anchors {
            let mapped = positions
                .get(offset)
                .copied()
                .unwrap_or_else(|| positions.last().copied().unwrap_or(0));
            locations.insert(
                format!("{full_path}#{anchor}"),
                start + mapped.min(paragraphs.len() - start - 1),
            );
        }
        fallback_chapters.push(Chapter {
            title: chapter_title(&html, fallback_chapters.len()),
            paragraph: start,
            depth: 0,
        });
    }
    if paragraphs.is_empty() {
        return Err("EPUB 的 OPF/spine 中没有可阅读正文".into());
    }
    let navigation_item = manifest
        .values()
        .find(|(_, _, properties)| properties.split_whitespace().any(|value| value == "nav"))
        .or_else(|| {
            manifest.values().find(|(href, media, _)| {
                media.contains("ncx") || href.to_ascii_lowercase().ends_with(".ncx")
            })
        })
        .cloned();
    let mut chapters = Vec::new();
    if let Some((href, media, properties)) = navigation_item {
        let full_path = resolve_path(base, &href);
        if let Some(bytes) = zip_read(&mut archive, &full_path) {
            let document = decode_text(&bytes);
            let nav_base = parent_path(&full_path);
            let entries = if properties.split_whitespace().any(|value| value == "nav")
                || media.contains("html")
            {
                nav_entries(&document, nav_base)
            } else {
                ncx_entries(&document, nav_base)
            };
            let mut seen = HashSet::new();
            for (title, target, depth) in entries {
                let paragraph = locations.get(&target).copied().or_else(|| {
                    target
                        .split_once('#')
                        .and_then(|(path, _)| locations.get(path).copied())
                });
                if let Some(paragraph) = paragraph
                    && seen.insert((paragraph, title.clone()))
                {
                    chapters.push(Chapter {
                        title,
                        paragraph,
                        depth: depth.min(8),
                    });
                }
            }
        }
    }
    if chapters.is_empty() {
        chapters = fallback_chapters;
    }
    Ok(BookDocument {
        title: title_from_path(path),
        path: path.to_owned(),
        paragraphs,
        chapters,
        link_targets: locations,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ignores_document_title_outside_body() {
        let html = r#"<html><head><title>第一章</title></head><body><h1>第一章</h1><p>正文内容</p></body></html>"#;
        let paragraphs = html_paragraphs(html);
        assert_eq!(paragraphs, vec!["第一章", "正文内容"]);
    }

    #[test]
    fn probe_epub_navigation_when_requested() {
        let Ok(path) = std::env::var("MOREAD_TEST_BOOK") else {
            return;
        };
        let book = load_book(Path::new(&path)).expect("test book should load");
        assert!(!book.paragraphs.is_empty());
        assert!(!book.chapters.is_empty());
        let images = book
            .paragraphs
            .iter()
            .filter(|block| matches!(block, BookBlock::Image { .. }))
            .count();
        let links = book.paragraphs.iter().filter_map(|block| match block {
            BookBlock::Text { links, .. } => Some(links),
            _ => None,
        }).flatten().collect::<Vec<_>>();
        let footnotes = links.iter().filter(|link| link.footnote).count();
        let resolved_footnotes = links.iter()
            .filter(|link| link.footnote && book.link_targets.contains_key(&link.target)).count();
        println!(
            "blocks={} images={} chapters={} footnotes={} resolved_footnotes={}",
            book.paragraphs.len(),
            images,
            book.chapters.len(),
            footnotes,
            resolved_footnotes,
        );
        let image_positions: Vec<_> = book
            .paragraphs
            .iter()
            .enumerate()
            .filter_map(|(index, block)| matches!(block, BookBlock::Image { .. }).then_some(index))
            .take(12)
            .collect();
        println!("image_positions={image_positions:?}");
        for chapter in book.chapters.iter().take(20) {
            println!(
                "{}{} -> {}",
                "  ".repeat(chapter.depth),
                chapter.title,
                chapter.paragraph
            );
        }
    }

    #[test]
    fn detects_repeated_speakers_as_drama_without_a_mode_switch() {
        let mut blocks = [
            "第一幕",
            "哈姆雷特：生存还是毁灭？",
            "奥菲利娅：殿下。",
            "哈姆雷特：且慢。",
            "奥菲利娅：我听着。",
            "（灯光渐暗）",
        ]
        .into_iter()
        .map(text_block)
        .collect::<Vec<_>>();
        assert!(classify_drama(&mut blocks));
        assert!(matches!(
            blocks[0],
            BookBlock::Text {
                role: TextRole::ActTitle,
                ..
            }
        ));
        assert!(matches!(
            blocks[1],
            BookBlock::Text {
                role: TextRole::Dialogue { .. },
                ..
            }
        ));
        assert!(matches!(
            blocks[5],
            BookBlock::Text {
                role: TextRole::StageDirection,
                ..
            }
        ));
    }

    #[test]
    fn ordinary_narration_does_not_become_drama() {
        let mut blocks = [
            "张三说：今天下雨。",
            "他撑开雨伞，沿着街道慢慢走去。",
            "路边的店铺已经关门。",
            "他没有停留。",
        ]
        .into_iter()
        .map(text_block)
        .collect::<Vec<_>>();
        assert!(!classify_drama(&mut blocks));
        assert!(blocks.iter().all(|block| matches!(
            block,
            BookBlock::Text {
                role: TextRole::Normal,
                ..
            }
        )));
    }

    #[test]
    fn preserves_epub_drama_semantics() {
        let html = r#"<body><h1 epub:type="act">第二幕</h1><p class="stage-direction">（雷声）</p><p class="speech">李尔王：吹吧，风啊！</p></body>"#;
        let pieces = html_content(html).0;
        assert!(matches!(
            pieces[0],
            HtmlPiece::Text {
                role: TextRole::ActTitle,
                ..
            }
        ));
        assert!(matches!(
            pieces[1],
            HtmlPiece::Text {
                role: TextRole::StageDirection,
                ..
            }
        ));
        assert!(
            matches!(pieces[2], HtmlPiece::Text { role: TextRole::Dialogue { speaker_end }, .. } if speaker_end > 0)
        );
    }

    #[test]
    fn preserves_inline_styles_and_footnote_links_without_adding_spaces() {
        let html = r##"<body><p>甲<strong>粗体</strong>，<em>斜体</em><a epub:type="noteref" href="#n1">[1]</a></p><aside id="n1">脚注正文</aside></body>"##;
        let (pieces, anchors) = html_content(html);
        let HtmlPiece::Text {
            value,
            styles,
            links,
            ..
        } = &pieces[0]
        else {
            panic!("text expected")
        };
        assert_eq!(value, "甲粗体，斜体[1]");
        assert!(styles.iter().any(|span| span.style.bold));
        assert!(styles.iter().any(|span| span.style.italic));
        assert!(
            links
                .iter()
                .any(|link| link.footnote && link.target == "#n1")
        );
        assert!(anchors.contains_key("n1"));
    }

    #[test]
    fn recognizes_calibre_fn_to_ft_footnotes_and_not_the_backlink() {
        let html = r##"<body><p>正文<a class="calibre8" href="#ft1" id="fn1">[1]</a></p><p><a class="calibre4" href="#fn1" id="ft1">[返回]</a>实际脚注内容</p></body>"##;
        let (pieces, anchors) = html_content(html);
        let HtmlPiece::Text { links: forward, .. } = &pieces[0] else { panic!("text expected") };
        let HtmlPiece::Text { links: backward, .. } = &pieces[1] else { panic!("text expected") };
        assert!(forward.iter().any(|link| link.footnote && link.target == "#ft1"));
        assert!(backward.iter().all(|link| !link.footnote));
        assert!(anchors.contains_key("fn1"));
        assert!(anchors.contains_key("ft1"));
    }
}
