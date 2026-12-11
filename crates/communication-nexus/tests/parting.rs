//! A file's Markdown cut into its parts, in order.

use communication_nexus::Figuring as _;
use communication_nexus::emission::{Caption, Chart};
use communication_nexus::{FrontMatter as _, Part, Parting as _};
use signal_communication_nexus::{FilePath, Text};

fn file() -> FilePath {
    FilePath("/home/li/notes/sequence.md".into())
}

fn written(text: &str) -> Part {
    Part::Written(Text(text.into()))
}

#[test]
fn a_file_is_cut_at_each_chart_and_each_local_picture() {
    let text = Text(
        "Read **the steps**.\n\n```mermaid\nflowchart LR\n  read --> draw\n```\n\nBetween the two pictures.\n\n![The reference pixel](assets/pixel.png)\n\nThat is _everything_.\n"
            .into(),
    );
    assert_eq!(
        text.parts(&file()),
        vec![
            written("Read **the steps**."),
            Part::Charted(Chart("flowchart LR\n  read --> draw\n".into())),
            written("Between the two pictures."),
            Part::Pictured(
                FilePath("/home/li/notes/assets/pixel.png".into()),
                Caption("The reference pixel".into())
            ),
            written("That is _everything_."),
        ]
    );
}

#[test]
fn an_absolute_picture_is_read_where_it_is() {
    let text = Text("![A chart](/srv/pictures/chart.png)".into());
    assert_eq!(
        text.parts(&file()),
        vec![Part::Pictured(
            FilePath("/srv/pictures/chart.png".into()),
            Caption("A chart".into())
        )]
    );
}

#[test]
fn a_picture_at_a_url_stays_in_the_text() {
    let text = Text("See ![a logo](https://example.org/logo.png) here.\n".into());
    assert_eq!(
        text.parts(&file()),
        vec![written("See ![a logo](https://example.org/logo.png) here.")]
    );
}

#[test]
fn a_picture_inside_a_paragraph_cuts_it() {
    let text = Text("Before ![the `pixel`](pixel.png) after.\n".into());
    assert_eq!(
        text.parts(&file()),
        vec![
            written("Before"),
            Part::Pictured(
                FilePath("/home/li/notes/pixel.png".into()),
                Caption("the pixel".into())
            ),
            written(" after."),
        ]
    );
}

#[test]
fn a_file_of_text_alone_is_one_part_and_whitespace_is_none() {
    assert_eq!(
        Text("Only words.\n".into()).parts(&file()),
        vec![written("Only words.")]
    );
    assert_eq!(Text("\n\n".into()).parts(&file()), vec![]);
}

#[test]
fn other_code_blocks_stay_in_the_text() {
    let text = Text("```rust\nfn main() {}\n```\n".into());
    assert_eq!(
        text.parts(&file()),
        vec![written("```rust\nfn main() {}\n```")]
    );
}

#[test]
fn a_communication_keeps_its_images_and_loses_its_charts() {
    let figures =
        Text("One.\n\n```mermaid\nflowchart LR\n  a --> b\n```\n\n![x](x.png)\n".into()).figures();
    assert_eq!(figures.text, Text("One.\n\n\n\n![x](x.png)\n".into()));
    assert_eq!(
        figures.charts,
        vec![Chart("flowchart LR\n  a --> b\n".into())]
    );
}

#[test]
fn a_file_opening_with_front_matter_leaves_it_out() {
    let text = Text(
        "---\nmodule: vision:messaging-nexus:0\ndescription: So that a thread and he reach each other.\n---\n\n```mermaid\nflowchart TB\n  a --> b\n```\n\nThe sketch.\n"
            .into(),
    );
    assert_eq!(
        text.parts(&file()),
        vec![
            Part::Charted(Chart("flowchart TB\n  a --> b\n".into())),
            written("The sketch."),
        ]
    );
}

#[test]
fn front_matter_may_close_with_three_dots() {
    let text = Text("---\ntitle: Steps\n...\nRead them.\n".into());
    assert!(text.front_matter().is_some());
    assert_eq!(text.parts(&file()), vec![written("Read them.")]);
}

#[test]
fn a_rule_after_the_opening_stays_in_the_text() {
    let text = Text("Before.\n\n---\n\nAfter.\n---\n".into());
    assert_eq!(text.front_matter(), None);
    assert_eq!(
        text.parts(&file()),
        vec![written("Before.\n\n---\n\nAfter.\n---")]
    );
}

#[test]
fn an_opening_rule_with_no_closing_line_is_no_front_matter() {
    let text = Text("---\nmodule: vision:steps:0\n\nRead them.\n".into());
    assert_eq!(text.front_matter(), None);
    assert_eq!(
        text.parts(&file()),
        vec![written("---\nmodule: vision:steps:0\n\nRead them.")]
    );
}

#[test]
fn front_matter_holds_no_figure() {
    let text = Text("---\npicture: ![a](a.png)\n---\n![b](b.png)\n".into());
    assert_eq!(
        text.parts(&file()),
        vec![Part::Pictured(
            FilePath("/home/li/notes/b.png".into()),
            Caption("b".into())
        )]
    );
}
