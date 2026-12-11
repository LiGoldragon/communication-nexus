//! The figures of a thing communicated. Its text is Markdown: each fenced
//! block whose language is Mermaid's is a chart, drawn as a picture, and
//! each Markdown image is a picture the text names. Each figure keeps the
//! bytes of the text it is written in, so that the text is cut around it.

use std::ops::Range;
use std::path::Path;

use pulldown_cmark::{CodeBlockKind, Event, Options, Parser, Tag, TagEnd};
use signal_communication_nexus::{FilePath, Text};

use crate::emission::{Caption, Chart};

/// Markdown as the Nexus reads it and its translator writes it.
pub struct Markdown;

impl Markdown {
    /// The language a fenced block names to be a Mermaid chart.
    pub const CHART_LANGUAGE: &'static str = "mermaid";

    /// What is read beyond CommonMark: tables, strikethrough and task lists.
    pub fn options() -> Options {
        Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS
    }

    /// What the Nexus reads a text with: the options, and the YAML front
    /// matter a file may open with, which holds no figure and which a file
    /// communicated leaves out.
    pub fn reading_options() -> Options {
        Self::options() | Options::ENABLE_YAML_STYLE_METADATA_BLOCKS
    }
}

/// Where a Markdown image says its picture is: a URL, or a path on this
/// machine.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Destination(pub String);

impl Destination {
    /// The file the destination names on this machine, a relative path
    /// taken from `directory`; none for a URL.
    pub fn local(&self, directory: &Path) -> Option<FilePath> {
        if self.is_url() {
            return None;
        }
        Some(FilePath(
            directory.join(&self.0).to_string_lossy().into_owned(),
        ))
    }

    /// Whether it begins with a scheme: a letter, then letters, digits,
    /// `+`, `-` or `.`, then a colon. A single letter is a drive, not a
    /// scheme.
    fn is_url(&self) -> bool {
        self.0.split_once(':').is_some_and(|(scheme, _)| {
            scheme.len() > 1
                && scheme.starts_with(|first: char| first.is_ascii_alphabetic())
                && scheme
                    .chars()
                    .all(|next| next.is_ascii_alphanumeric() || matches!(next, '+' | '-' | '.'))
        })
    }
}

/// A figure written in the Markdown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Figure {
    /// A Mermaid chart, as written.
    Chart(Chart),
    /// A Markdown image: where its picture is, and its alternative text.
    Image(Destination, Caption),
}

impl Figure {
    /// The text written inside the figure, added to it: a chart's lines, an
    /// image's alternative text.
    fn extend(&mut self, written: &str) {
        match self {
            Figure::Chart(chart) => chart.0.push_str(written),
            Figure::Image(_, caption) => caption.0.push_str(written),
        }
    }
}

/// A figure, and the bytes of the text it is written in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Placed {
    pub span: Range<usize>,
    pub figure: Figure,
}

/// A text parted into what is read and what is drawn.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Figures {
    /// The text without its charts.
    pub text: Text,
    /// Each chart, in the order written.
    pub charts: Vec<Chart>,
}

pub trait Figuring {
    /// Every figure, in the order written.
    fn placed(&self) -> Vec<Placed>;

    /// The text without its charts, and the charts in order. An image stays
    /// in the text.
    fn figures(&self) -> Figures;
}

impl Figuring for Text {
    fn placed(&self) -> Vec<Placed> {
        let mut placed = Vec::new();
        let mut open: Option<Placed> = None;
        for (event, span) in
            Parser::new_ext(&self.0, Markdown::reading_options()).into_offset_iter()
        {
            match event {
                Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(info)))
                    if info.split_whitespace().next() == Some(Markdown::CHART_LANGUAGE) =>
                {
                    open = Some(Placed {
                        span,
                        figure: Figure::Chart(Chart(String::new())),
                    });
                }
                Event::Start(Tag::Image { dest_url, .. }) if open.is_none() => {
                    open = Some(Placed {
                        span,
                        figure: Figure::Image(
                            Destination(dest_url.into_string()),
                            Caption(String::new()),
                        ),
                    });
                }
                Event::Text(written) | Event::Code(written) => {
                    if let Some(open) = open.as_mut() {
                        open.figure.extend(&written);
                    }
                }
                Event::End(TagEnd::CodeBlock | TagEnd::Image) => {
                    placed.extend(open.take());
                }
                _ => {}
            }
        }
        placed
    }

    fn figures(&self) -> Figures {
        let mut text = String::new();
        let mut charts = Vec::new();
        let mut copied = 0;
        for placed in self.placed() {
            if let Figure::Chart(chart) = placed.figure {
                text.push_str(&self.0[copied..placed.span.start]);
                copied = placed.span.end;
                charts.push(chart);
            }
        }
        text.push_str(&self.0[copied..]);
        Figures {
            text: Text(text),
            charts,
        }
    }
}
