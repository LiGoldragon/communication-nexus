//! A file communicated as a thread: its Markdown cut, in the order written,
//! into the text he reads and the pictures placed between it. A chart is
//! drawn; an image whose destination is a path is read from that file,
//! a relative path from the file's own directory; an image whose
//! destination is a URL stays in the text as written. The front matter a
//! file opens with is the file's record of itself, not what he reads, and
//! is no part.

use std::ops::Range;
use std::path::Path;

use pulldown_cmark::{Event, MetadataBlockKind, Parser, Tag};
use signal_communication_nexus::{FilePath, Text};

use crate::emission::{Caption, Chart};
use crate::figuring::{Figure, Figuring as _, Markdown};

/// One part of a file, in its place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Part {
    /// Text between pictures, as written.
    Written(Text),
    /// A Mermaid chart, to be drawn.
    Charted(Chart),
    /// A picture read from a file, and its caption.
    Pictured(FilePath, Caption),
}

pub trait Parting {
    /// The parts of the text read from `file`, each piece of text without the
    /// blank lines around it. Text that is only whitespace is no part, and
    /// neither is the front matter the file opens with.
    fn parts(&self, file: &FilePath) -> Vec<Part>;
}

/// The YAML front matter a file may open with, as Markdown reads it: a first
/// line `---`, a line that is not blank after it, and a closing line `---`
/// or `...`. A file that opens with a rule and no closing line has none.
pub trait FrontMatter {
    /// The bytes it takes, its closing line included; none where the text
    /// opens with none.
    fn front_matter(&self) -> Option<Range<usize>>;
}

impl FrontMatter for Text {
    fn front_matter(&self) -> Option<Range<usize>> {
        Parser::new_ext(&self.0, Markdown::reading_options())
            .into_offset_iter()
            .next()
            .and_then(|(event, span)| {
                matches!(
                    event,
                    Event::Start(Tag::MetadataBlock(MetadataBlockKind::YamlStyle))
                )
                .then_some(span)
            })
    }
}

impl Parting for Text {
    fn parts(&self, file: &FilePath) -> Vec<Part> {
        let file = Path::new(&file.0);
        let directory = file.parent().unwrap_or(file);
        let mut parts = Vec::new();
        let mut copied = self
            .front_matter()
            .map_or(0, |front_matter| front_matter.end);
        let written = |parts: &mut Vec<Part>, text: &str| {
            if let Some(text) = text.bare() {
                parts.push(Part::Written(Text(text.to_owned())));
            }
        };
        for placed in self.placed() {
            let part = match placed.figure {
                Figure::Chart(chart) => Part::Charted(chart),
                Figure::Image(destination, caption) => match destination.local(directory) {
                    Some(path) => Part::Pictured(path, caption),
                    None => continue,
                },
            };
            written(&mut parts, &self.0[copied..placed.span.start]);
            copied = placed.span.end;
            parts.push(part);
        }
        written(&mut parts, &self.0[copied..]);
        parts
    }
}

/// A piece of text as it is posted: without the blank lines before it and
/// the whitespace after it. Its first line keeps its indent, which Markdown
/// reads. Text that is only whitespace is nothing.
trait Bare {
    fn bare(&self) -> Option<&str>;
}

impl Bare for str {
    fn bare(&self) -> Option<&str> {
        let first = self.find(|glyph: char| !glyph.is_whitespace())?;
        let line = self[..first].rfind('\n').map_or(0, |newline| newline + 1);
        Some(self[line..].trim_end())
    }
}
