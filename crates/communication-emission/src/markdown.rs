//! Markdown as the Nexus reads it and its translator writes it: one set of
//! options for both ends, so that what the Nexus cuts is what he is shown.

use pulldown_cmark::Options;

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
