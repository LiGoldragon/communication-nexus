//! What the translator writes as text: a value as one line of Datom, the
//! body of a post, plain and as the HTML his client shows, and the request
//! that carries his words to Flow.

use communication_nexus::Markdown;
use communication_nexus::emission::{Deliver_Data, Post_Data};
use datom_codec::Datomizable;
use protos::{Compactable as _, Protosizable as _};
use pulldown_cmark::{Event, Parser, Tag, TagEnd};

use crate::generated::flow::FlowLiving;

/// A value as Datom text on one line, quoted as the codec quotes it.
pub trait Compacting {
    fn compact_text(&self) -> String;
}

impl<Value: Datomizable> Compacting for Value {
    fn compact_text(&self) -> String {
        self.datomize(Vec::new()).protosize().compact()
    }
}

/// A thing communicated as the living reads it: its subject, the thread it
/// came from, then its text.
pub trait PostBody {
    /// The plain body: the text as it was written, Markdown and all.
    fn body(&self) -> String;

    /// The body his client shows: the subject in bold and the thread in
    /// code, then the text's Markdown as HTML. The subject and the thread
    /// are written as Markdown's own events, so they are escaped as any
    /// text is.
    fn formatted_body(&self) -> String;
}

impl PostBody for Post_Data {
    fn body(&self) -> String {
        format!(
            "{}\n{}\n\n{}",
            self.subject.0,
            self.faculty.compact_text(),
            self.text.0
        )
    }

    fn formatted_body(&self) -> String {
        let heading = [
            Event::Start(Tag::Paragraph),
            Event::Start(Tag::Strong),
            Event::Text(self.subject.0.as_str().into()),
            Event::End(TagEnd::Strong),
            Event::HardBreak,
            Event::Code(self.faculty.compact_text().into()),
            Event::End(TagEnd::Paragraph),
        ];
        let mut html = String::new();
        pulldown_cmark::html::push_html(
            &mut html,
            heading
                .into_iter()
                .chain(Parser::new_ext(&self.text.0, Markdown::options())),
        );
        html
    }
}

/// The one argument the Flow program is run with:
/// `Send.{ <faculty> Living.{ <subject> <words> } }`.
pub trait FlowRequest {
    fn flow_request(&self) -> String;
}

impl FlowRequest for Deliver_Data {
    fn flow_request(&self) -> String {
        let living = FlowLiving {
            subject: self.subject.clone(),
            text: self.text.clone(),
        };
        format!(
            "Send.{{ {} Living.{} }}",
            self.faculty.compact_text(),
            living.compact_text()
        )
    }
}
