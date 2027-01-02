//! Plain text for AI with legacy OLE/MathType equations spliced in as TeX.
//! `plain_text` drops OLE pictures entirely; their `.wmf` preview (and the OLE
//! payload) embed the TeX source MathType was given, right after a
//! "TeX Input Language" marker — recover it instead of leaving a silent hole.

use wordcraft_doc::graphic::Embedded;
use wordcraft_doc::{Block, Blocks, Document, InlineObject, Paragraph};

const OBJ: char = '\u{FFFC}';
const PLACEHOLDER: &str = "(công thức)";

/// `Document::plain_text(Body)` equivalent, except an OLE equation becomes `$tex$`.
pub fn plain_text_with_ole(doc: &Document) -> String {
    let mut out = String::new();
    walk_blocks(&doc.body, doc, &mut out, 0);
    out
}

fn walk_blocks(blocks: &Blocks, doc: &Document, out: &mut String, depth: usize) {
    if depth > 16 {
        return;
    }
    for block in blocks {
        match &**block {
            Block::Para(p) => {
                out.push_str(&para_text(p, doc));
                out.push('\n');
            }
            Block::Table(t) => {
                for row in &t.rows {
                    let mut cells = Vec::new();
                    for c in &row.cells {
                        let mut s = String::new();
                        walk_blocks(&c.blocks, doc, &mut s, depth + 1);
                        cells.push(s.trim_end_matches('\n').replace('\n', " "));
                    }
                    out.push_str(&cells.join("\t"));
                    out.push('\n');
                }
            }
        }
    }
}

fn para_text(p: &Paragraph, doc: &Document) -> String {
    let mut out = String::with_capacity(p.text.len());
    let mut k = 0;
    for c in p.text.chars() {
        if c == OBJ {
            if let Some(o) = p.objects.get(k) {
                out.push_str(&object_text(o, doc));
            }
            k += 1;
        } else {
            out.push(c);
        }
    }
    out
}

fn object_text(o: &InlineObject, doc: &Document) -> String {
    if let InlineObject::Image {
        media,
        ole: Some(emb),
        ..
    } = o
    {
        return match ole_tex(media, emb, doc) {
            Some(tex) => format!("${tex}$"),
            None => PLACEHOLDER.to_string(),
        };
    }
    o.plain_text().to_string()
}

fn ole_tex(media: &str, emb: &Embedded, doc: &Document) -> Option<String> {
    if let Some(bytes) = doc.media.get(media)
        && let Some(tex) = tex_from_preview(bytes)
    {
        return Some(tex);
    }
    for r in &emb.refs {
        if let Some(bytes) = doc.passthrough.get(&r.target)
            && let Some(tex) = tex_from_preview(bytes)
        {
            return Some(tex);
        }
    }
    None
}

/// The TeX MathType stored in a preview/payload: the balanced `{...}` block after the
/// `TeX Input Language` marker, else the longest balanced block in the bytes.
fn tex_from_preview(bytes: &[u8]) -> Option<String> {
    let marker = b"TeX Input Language";
    let after = bytes
        .windows(marker.len())
        .position(|w| w == marker)
        .map(|i| i + marker.len())
        .unwrap_or(0);
    balanced_from(bytes, after)
        .map(|(s, e)| inner(bytes, s, e))
        .filter(|t| !t.is_empty())
        .or_else(|| longest_balanced(bytes))
}

fn inner(bytes: &[u8], s: usize, e: usize) -> String {
    String::from_utf8_lossy(&bytes[s..e]).trim().to_string()
}

fn longest_balanced(bytes: &[u8]) -> Option<String> {
    let mut best: Option<(usize, usize)> = None;
    let mut pos = 0;
    while let Some((s, e)) = balanced_from(bytes, pos) {
        if best.is_none_or(|(bs, be)| e - s > be - bs) {
            best = Some((s, e));
        }
        pos = e + 1;
        if pos >= bytes.len() {
            break;
        }
    }
    best.map(|(s, e)| inner(bytes, s, e))
        .filter(|t| !t.is_empty())
}

/// Inner range of the first balanced `{...}` at or after `from` (escapes honoured).
fn balanced_from(bytes: &[u8], from: usize) -> Option<(usize, usize)> {
    let start = bytes[from..]
        .iter()
        .position(|&b| b == b'{')
        .map(|i| from + i)?;
    let mut depth = 0usize;
    let mut i = start;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => i += 1,
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return Some((start + 1, i));
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use wordcraft_doc::graphic::EmbeddedRef;

    fn preview(tex: &str) -> Arc<Vec<u8>> {
        let mut v = b"\x01\x00junk TeX Input Language junk\x00".to_vec();
        v.extend_from_slice(format!("{{{tex}}}").as_bytes());
        v.extend_from_slice(b"\x00tail");
        Arc::new(v)
    }

    #[test]
    fn extracts_tex_after_marker_with_nested_braces() {
        let bytes = preview(r"-\frac{17}{20}");
        assert_eq!(tex_from_preview(&bytes).as_deref(), Some(r"-\frac{17}{20}"));
    }

    #[test]
    fn falls_back_to_longest_balanced_without_marker() {
        let bytes = b"xx{a}yy{longer content here}zz";
        assert_eq!(
            tex_from_preview(bytes).as_deref(),
            Some("longer content here")
        );
    }

    #[test]
    fn escaped_brace_does_not_close() {
        let bytes = b"TeX Input Language {a \\{ b}";
        assert_eq!(tex_from_preview(bytes).as_deref(), Some(r"a \{ b"));
    }

    #[test]
    fn splices_ole_equation_into_paragraph_text() {
        let mut doc = Document::default();
        let mut p = Paragraph::new();
        p.text = format!("Trước{OBJ}Sau");
        p.objects = vec![InlineObject::Image {
            media: "eq1".to_string(),
            w: 0.0,
            h: 0.0,
            alt: String::new(),
            float: Default::default(),
            crop: [0.0; 4],
            fx: Default::default(),
            ole: Some(Arc::new(Embedded {
                xml: String::new(),
                refs: vec![EmbeddedRef {
                    id: "r1".to_string(),
                    kind: String::new(),
                    target: "embeddings/oleObject1.bin".to_string(),
                    external: false,
                }],
            })),
        }];
        doc.media.insert("eq1".to_string(), preview("y = ax^3"));
        doc.body = vec![Arc::new(Block::Para(p))];
        assert_eq!(plain_text_with_ole(&doc), "Trước$y = ax^3$Sau\n");
    }

    #[test]
    fn placeholder_when_no_tex_anywhere() {
        let mut doc = Document::default();
        let mut p = Paragraph::new();
        p.text = format!("A{OBJ}B");
        p.objects = vec![InlineObject::Image {
            media: "eq1".to_string(),
            w: 0.0,
            h: 0.0,
            alt: String::new(),
            float: Default::default(),
            crop: [0.0; 4],
            fx: Default::default(),
            ole: Some(Arc::new(Embedded {
                xml: String::new(),
                refs: Vec::new(),
            })),
        }];
        doc.media
            .insert("eq1".to_string(), Arc::new(b"no braces here".to_vec()));
        doc.body = vec![Arc::new(Block::Para(p))];
        assert_eq!(plain_text_with_ole(&doc), "A(công thức)B\n");
    }
}
