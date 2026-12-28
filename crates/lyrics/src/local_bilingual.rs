//! FREEQUENCY's local, loss-checked bilingual TTML profile.
//! The original stays in the standard TTML body; translation documents live in namespaced
//! metadata so ordinary TTML readers don't display two languages as one lyric timeline.

use std::{collections::HashSet, fmt::Write, path::PathBuf};

use roxmltree::Node;

use crate::{LyricsBundle, LyricsDocument, LyricsLine, LyricsOrigin, LyricsRole, LocalLyricsInput};

const TTML_NS: &str = "http://www.w3.org/ns/ttml";
const XML_NS: &str = "http://www.w3.org/XML/1998/namespace";
const PROFILE_NS: &str = "urn:freequency:lyrics:1";
pub const LOCAL_BILINGUAL_MAX_BYTES: usize = 2 * 1024 * 1024;
const MAX_DOCUMENTS: usize = 16;

/// Reserved marker: unsupported or corrupt versions must not fall back to a mono TTML parse.
pub(crate) fn is_bilingual_profile(content: &str) -> bool {
    content.trim_start_matches('\u{feff}').trim_start().starts_with('<')
        && content.contains(PROFILE_NS)
}

pub fn local_bilingual_path(input: &LocalLyricsInput) -> Option<PathBuf> {
    if input.cue_track {
        let title = input.title.as_str();
        if title.is_empty() || matches!(title, "." | "..") || title.contains(['/', '\\', ':', '\0']) {
            return None;
        }
        return Some(input.audio_path.parent()?.join(format!("{title}.freequency.ttml")));
    }
    input.audio_path.file_stem()?;
    Some(input.audio_path.with_extension("freequency.ttml"))
}

fn language_valid(language: &str) -> bool {
    crate::local_translation_language(language).as_deref() == Some(language)
}

fn document_supported(document: &LyricsDocument) -> bool {
    document.offset_millis == 0
        && document.label.is_none()
        && document.subtitle_file.is_none()
        && document.agents.is_empty()
        && document.language.as_deref().is_none_or(language_valid)
        && document.lines.iter().any(crate::lyric_line_has_text)
        && document.lines.iter().all(|line| {
            line.cue_lines.is_empty()
                && line.start_millis.zip(line.end_millis).is_none_or(|(start, end)| end >= start)
        })
}

fn valid_documents(documents: &[LyricsDocument]) -> bool {
    if !(2..=MAX_DOCUMENTS).contains(&documents.len())
        || documents[0].role != LyricsRole::Original
        || !document_supported(&documents[0])
    {
        return false;
    }
    let mut languages = HashSet::new();
    documents[1..].iter().all(|document| {
        document.role == LyricsRole::Translation
            && document_supported(document)
            && document.language.as_deref().is_some_and(|language| languages.insert(language))
    })
}

fn push_xml_text(output: &mut String, text: &str) -> Option<()> {
    if text.len() > LOCAL_BILINGUAL_MAX_BYTES.saturating_sub(output.len()) {
        return None;
    }
    for ch in text.chars() {
        match ch {
            '&' => output.push_str("&amp;"),
            '<' => output.push_str("&lt;"),
            '>' => output.push_str("&gt;"),
            // Preserve CR instead of XML's normal newline conversion.
            '\r' => output.push_str("&#13;"),
            '\t' | '\n' => output.push(ch),
            ch if ch < ' ' || matches!(ch, '\u{fffe}' | '\u{ffff}') => return None,
            ch => output.push(ch),
        }
        if output.len() > LOCAL_BILINGUAL_MAX_BYTES {
            return None;
        }
    }
    Some(())
}

fn write_document_attributes(output: &mut String, document: &LyricsDocument) -> Option<()> {
    if let Some(language) = &document.language {
        write!(output, " xml:lang=\"{language}\"").ok()?;
    }
    if let Some(length) = document.length_millis {
        write!(output, " fq:length-millis=\"{length}\"").ok()?;
    }
    Some(())
}

fn write_lines(output: &mut String, tag: &str, lines: &[LyricsLine]) -> Option<()> {
    for line in lines {
        write!(output, "<{tag}").ok()?;
        if let Some(start) = line.start_millis {
            write!(output, " begin=\"{start}ms\"").ok()?;
        }
        if let Some(end) = line.end_millis {
            write!(output, " end=\"{end}ms\"").ok()?;
        }
        output.push('>');
        push_xml_text(output, &line.text)?;
        writeln!(output, "</{tag}>").ok()?;
    }
    Some(())
}

/// Loss-checked output for sidecars and the private embedded bilingual tag.
/// Rich/unsupported documents are rejected, never flattened or silently rewritten.
pub fn local_bilingual_ttml(bundle: &LyricsBundle) -> Option<String> {
    let documents = bundle.documents();
    if !valid_documents(documents) {
        return None;
    }
    let mut output = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<tt xmlns=\"{TTML_NS}\" xmlns:fq=\"{PROFILE_NS}\" fq:version=\"1\" xml:space=\"preserve\""
    );
    write_document_attributes(&mut output, &documents[0])?;
    output.push_str(">\n<head><metadata>\n");
    for translation in &documents[1..] {
        output.push_str("<fq:document");
        write_document_attributes(&mut output, translation)?;
        output.push_str(">\n");
        write_lines(&mut output, "fq:line", &translation.lines)?;
        output.push_str("</fq:document>\n");
    }
    output.push_str("</metadata></head>\n<body><div>\n");
    write_lines(&mut output, "p", &documents[0].lines)?;
    output.push_str("</div></body>\n</tt>\n");
    if output.len() > LOCAL_BILINGUAL_MAX_BYTES {
        return None;
    }
    let round_trip = parse_local_bilingual_ttml(bundle.origin.clone(), &output)?;
    (round_trip.documents() == documents).then_some(output)
}

fn time(node: Node<'_, '_>, attribute: &str) -> Option<Option<u64>> {
    match node.attribute(attribute) {
        None => Some(None),
        Some(value) => Some(Some(value.strip_suffix("ms")?.parse().ok()?)),
    }
}

fn attributes_allowed(node: Node<'_, '_>, allowed: &[(Option<&str>, &str)]) -> bool {
    node.attributes().all(|attribute| allowed.contains(&(attribute.namespace(), attribute.name())))
}

fn container_content(node: Node<'_, '_>) -> bool {
    node.children().all(|child| child.is_element()
        || (child.is_text() && child.text().is_none_or(|text| text.trim().is_empty())))
}

fn read_lines(parent: Node<'_, '_>, ns: &str, tag: &str) -> Option<Vec<LyricsLine>> {
    if !container_content(parent) {
        return None;
    }
    parent.children().filter(Node::is_element).map(|node| {
        if !node.has_tag_name((ns, tag))
            || !attributes_allowed(node, &[(None, "begin"), (None, "end")])
            || node.children().any(|child| !child.is_text()) {
            return None;
        }
        let text = node.children().filter(Node::is_text)
            .filter_map(|child| child.text()).collect::<String>();
        Some(LyricsLine {
            text,
            start_millis: time(node, "begin")?,
            end_millis: time(node, "end")?,
            cue_lines: Vec::new(),
        })
    }).collect()
}

fn read_document(
    attributes: Node<'_, '_>,
    role: LyricsRole,
    lines: Vec<LyricsLine>,
) -> Option<LyricsDocument> {
    let length_millis = match attributes.attribute((PROFILE_NS, "length-millis")) {
        Some(value) => Some(value.parse().ok()?),
        None => None,
    };
    Some(LyricsDocument {
        role,
        language: attributes.attribute((XML_NS, "lang")).map(str::to_owned),
        offset_millis: 0,
        length_millis,
        label: None,
        subtitle_file: None,
        lines,
        agents: Vec::new(),
    })
}

fn only_child<'a, 'input>(
    parent: Node<'a, 'input>,
    ns: &str,
    tag: &str,
) -> Option<Node<'a, 'input>> {
    let mut children = parent.children().filter(|node| node.has_tag_name((ns, tag)));
    let first = children.next()?;
    children.next().is_none().then_some(first)
}

/// Read the exact profile, not arbitrary metadata pretending to be a bilingual document.
pub fn parse_local_bilingual_ttml(origin: LyricsOrigin, content: &str) -> Option<LyricsBundle> {
    if content.len() > LOCAL_BILINGUAL_MAX_BYTES || !is_bilingual_profile(content) {
        return None;
    }
    let xml = roxmltree::Document::parse(content.trim_start_matches('\u{feff}')).ok()?;
    let root = xml.root_element();
    if !root.has_tag_name((TTML_NS, "tt"))
        || root.attribute((PROFILE_NS, "version")) != Some("1")
        || !attributes_allowed(root, &[
            (Some(PROFILE_NS), "version"), (Some(PROFILE_NS), "length-millis"),
            (Some(XML_NS), "lang"), (Some(XML_NS), "space"),
        ])
        || !container_content(root)
    {
        return None;
    }
    let body = only_child(root, TTML_NS, "body")?;
    let div = only_child(body, TTML_NS, "div")?;
    let head = only_child(root, TTML_NS, "head")?;
    let metadata = only_child(head, TTML_NS, "metadata")?;
    if root.children().filter(Node::is_element).count() != 2
        || body.children().filter(Node::is_element).count() != 1
        || head.children().filter(Node::is_element).count() != 1
        || [body, div, head, metadata].iter().any(|node| {
            !attributes_allowed(*node, &[]) || !container_content(*node)
        })
    {
        return None;
    }
    let original = read_document(root, LyricsRole::Original, read_lines(div, TTML_NS, "p")?)?;
    let mut documents = vec![original];
    for node in metadata.children().filter(Node::is_element) {
        if !node.has_tag_name((PROFILE_NS, "document")) || documents.len() >= MAX_DOCUMENTS
            || !attributes_allowed(node, &[(Some(XML_NS), "lang"), (Some(PROFILE_NS), "length-millis")])
        {
            return None;
        }
        documents.push(read_document(
            node, LyricsRole::Translation, read_lines(node, PROFILE_NS, "line")?,
        )?);
    }
    valid_documents(&documents).then(|| LyricsBundle::from_documents(origin, documents))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pair() -> LyricsBundle {
        let original = crate::lyrics_from_edited_text("[00:01.000]A & B < C\n[00:02.000]\n[00:03.000]Outro")
            .unwrap().documents()[0].clone();
        let translation = crate::local_translation_document(&original, "[00:01.500]Um\n[00:04.000]Dois", "pt").unwrap();
        LyricsBundle::from_documents(LyricsOrigin::Local, vec![original, translation])
    }

    #[test]
    fn freequency_local_lyrics_bilingual_ttml_round_trips_independent_times_and_text() {
        let mut bundle = pair();
        bundle.documents_mut()[0].length_millis = Some(10_000);
        bundle.documents_mut()[0].lines[0].end_millis = Some(1_999);
        bundle.documents_mut()[1].lines[0].text = "  & < > \r português\n  ".into();
        let output = local_bilingual_ttml(&bundle).unwrap();
        assert_eq!(parse_local_bilingual_ttml(LyricsOrigin::Local, &output), Some(bundle.clone()));
        assert_eq!(crate::lyrics_from_edited_text(&output), Some(bundle));
        assert!(output.contains("<p begin=\"1000ms\" end=\"1999ms\">"));
        assert!(output.contains("<fq:line begin=\"1500ms\">"));
    }

    #[test]
    fn freequency_local_lyrics_bilingual_profile_refuses_loss_and_invalid_versions() {
        let bundle = pair();
        let mut duplicate = bundle.clone();
        duplicate.documents_mut().push(bundle.documents()[1].clone());
        assert!(local_bilingual_ttml(&duplicate).is_none());
        let mono = LyricsBundle::from_documents(LyricsOrigin::Local, vec![bundle.documents()[0].clone()]);
        assert!(local_bilingual_ttml(&mono).is_none());
        let mut rich = bundle.clone();
        rich.documents_mut()[0] = crate::lyrics_from_edited_text("[00:01.000]<00:01.000>Word <00:02.000>timing")
            .unwrap().documents()[0].clone();
        assert!(rich.documents()[0].has_word_timing());
        assert!(local_bilingual_ttml(&rich).is_none());
        let output = local_bilingual_ttml(&bundle).unwrap();
        assert!(crate::lyrics_from_edited_text(&output.replace("fq:version=\"1\"", "fq:version=\"2\"")).is_none());
        assert!(crate::lyrics_from_edited_text(&output.replace("begin=\"1500ms\"", "begin=\"bad\"")).is_none());
    }

    #[test]
    fn freequency_local_lyrics_bilingual_sidecar_wins_only_when_valid() {
        let directory = tempfile::tempdir().unwrap();
        let audio = directory.path().join("Track.flac");
        let input = LocalLyricsInput { audio_path: audio.clone(), title: "Track".into(), cue_track: false };
        std::fs::write(audio.with_extension("lrc"), "[00:01.000]Existing lyrics").unwrap();
        let path = local_bilingual_path(&input).unwrap();
        assert_eq!(path, audio.with_extension("freequency.ttml"));
        std::fs::write(&path, local_bilingual_ttml(&pair()).unwrap()).unwrap();
        assert_eq!(crate::local_file_lyrics(&input, || None), Some(pair()));
        std::fs::write(&path, "not a bilingual file").unwrap();
        let fallback = crate::local_file_lyrics(&input, || None).unwrap();
        assert_eq!(fallback.documents()[0].lines[0].text, "Existing lyrics");
        assert_eq!(fallback.documents().len(), 1);
    }
    #[test]
    fn freequency_local_lyrics_embedded_pair_precedes_mono_sidecar_but_not_reserved_pair() {
        let directory = tempfile::tempdir().unwrap();
        let input = LocalLyricsInput {
            audio_path: directory.path().join("Track.flac"),
            title: "Track".into(),
            cue_track: false,
        };
        std::fs::write(input.audio_path.with_extension("lrc"), "[00:01.000]Old").unwrap();
        let embedded = pair();
        assert_eq!(crate::local_file_lyrics(&input, || Some(embedded.clone())), Some(embedded.clone()));
        let mut local = pair();
        local.documents_mut()[1].lines[0].text = "Different".into();
        std::fs::write(local_bilingual_path(&input).unwrap(), local_bilingual_ttml(&local).unwrap()).unwrap();
        assert_eq!(crate::local_file_lyrics(&input, || Some(embedded)), Some(local));
    }

}
