//! The charts of a thing communicated. Its text is Markdown, and each fenced
//! block whose language is Mermaid's is a chart, drawn as a picture and
//! posted after the text; the text the living reads is the rest.

use pulldown_cmark::{CodeBlockKind, Event, Options, Parser, Tag, TagEnd};
use signal_communication_nexus::Text;

use crate::emission::Chart;

/// Markdown as the Nexus reads it and its translator writes it.
pub struct Markdown;

impl Markdown {
    /// The language a fenced block names to be a Mermaid chart.
    pub const CHART_LANGUAGE: &'static str = "mermaid";

    /// What is read beyond CommonMark: tables, strikethrough and task lists.
    pub fn options() -> Options {
        Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS
    }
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
    fn figures(&self) -> Figures;
}

impl Figuring for Text {
    fn figures(&self) -> Figures {
        let source = &self.0;
        let mut text = String::new();
        let mut charts = Vec::new();
        let mut copied = 0;
        let mut chart: Option<String> = None;
        for (event, range) in Parser::new_ext(source, Markdown::options()).into_offset_iter() {
            match event {
                Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(info)))
                    if info.split_whitespace().next() == Some(Markdown::CHART_LANGUAGE) =>
                {
                    text.push_str(&source[copied..range.start]);
                    copied = range.end;
                    chart = Some(String::new());
                }
                Event::Text(written) => {
                    if let Some(lines) = chart.as_mut() {
                        lines.push_str(&written);
                    }
                }
                Event::End(TagEnd::CodeBlock) => {
                    if let Some(lines) = chart.take() {
                        charts.push(Chart(lines));
                    }
                }
                _ => {}
            }
        }
        text.push_str(&source[copied..]);
        Figures {
            text: Text(text),
            charts,
        }
    }
}
