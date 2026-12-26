//! What the translator writes as text: a value as one line of Datom, the
//! body of a post, plain and as the HTML his client shows, and the request
//! that carries his words to Flow.

use crate::Markdown;
use crate::{
    Content, Deliver_Data, DeliveryContext, Post_Data, PostRelation, Shown_Data, Thread_Data,
    ThreadPurpose, Written_Data,
};
use datom_codec::{Actualizing as _, Budget, Datomizable, Potential, Variantizing as _};
use protos::{Compactable as _, Protosizable as _, ReaderBudget};
use pulldown_cmark::{Event, Parser, Tag, TagEnd};
use serde_json::{Value, json};
use signal_communication_nexus::Text;

use crate::generated::flow::{Context, FlowLiving, FlowTaking, MatrixReply};
use crate::picturing::Png;

/// A value as Datom text on one line, quoted as the codec quotes it.
pub trait Compacting {
    fn compact_text(&self) -> String;
}

impl<Value: Datomizable> Compacting for Value {
    fn compact_text(&self) -> String {
        self.datomize(Vec::new()).protosize().compact()
    }
}

/// What is written as the living reads it: under its subject where it has
/// one, or alone. No post names the faculty: his reply goes back to the
/// faculty the Nexus records.
pub trait PostBody {
    /// The plain body: the subject, then the text as it was written,
    /// Markdown and all.
    fn body(&self) -> String;

    /// The body his client shows: the subject in bold, then the text's
    /// Markdown as HTML. The subject is written as Markdown's own events, so
    /// it is escaped as any text is.
    fn formatted_body(&self) -> String;
}

impl PostBody for Written_Data {
    fn body(&self) -> String {
        match &self.subject_option {
            Some(subject) if self.text.0.is_empty() => subject.0.clone(),
            Some(subject) => format!("{}\n\n{}", subject.0, self.text.0),
            None => self.text.0.clone(),
        }
    }

    fn formatted_body(&self) -> String {
        let heading = self.subject_option.iter().flat_map(|subject| {
            [
                Event::Start(Tag::Paragraph),
                Event::Start(Tag::Strong),
                Event::Text(subject.0.as_str().into()),
                Event::End(TagEnd::Strong),
                Event::End(TagEnd::Paragraph),
            ]
        });
        html(heading, &self.text.0)
    }
}

/// The HTML his client shows: the events written before the text, then the
/// text's Markdown.
fn html<'text>(before: impl Iterator<Item = Event<'text>>, text: &'text str) -> String {
    let mut html = String::new();
    pulldown_cmark::html::push_html(
        &mut html,
        before.chain(Parser::new_ext(text, Markdown::options())),
    );
    html
}

/// The Matrix relationship of a message sent in an existing thread. A
/// continuation names its reply target only for compatibility; a direct
/// reply names an event the client should render as the message answered.
pub trait ThreadRelation {
    fn relation(&self) -> Value;
}

impl ThreadRelation for Thread_Data {
    fn relation(&self) -> Value {
        json!({
            "rel_type": "m.thread",
            "event_id": self.thread_root.0,
            "is_falling_back": self.thread_purpose == ThreadPurpose::Continuation,
            "m.in_reply_to": { "event_id": self.reply_to.0 },
        })
    }
}

/// The content of one Matrix room message, apart from its destination room.
/// A thread changes the relationship only; it never changes that destination.
pub trait MessageContent {
    fn content(&self) -> Value;
}

impl MessageContent for Post_Data {
    fn content(&self) -> Value {
        let mut content = self.content.content();
        content["m.mentions"] = match &self.living_option {
            Some(living) => json!({ "user_ids": [living.0] }),
            None => json!({}),
        };
        if let PostRelation::Thread(thread) = &self.post_relation {
            content["m.relates_to"] = thread.relation();
        }
        content
    }
}

/// Matrix reads a picture's body as its caption when the file name differs
/// from it.
impl MessageContent for Content {
    fn content(&self) -> Value {
        match self {
            Content::Written(written) => json!({
                "msgtype": "m.text",
                "body": written.body(),
                "format": "org.matrix.custom.html",
                "formatted_body": written.formatted_body(),
            }),
            Content::Shown(Shown_Data { picture, caption }) => json!({
                "msgtype": "m.image",
                "body": caption.0,
                "filename": format!("{}.{}", caption.0, Png::EXTENSION),
                "url": picture.content_uri.0,
                "info": {
                    "mimetype": Png::MIME_TYPE,
                    "w": picture.width.0,
                    "h": picture.height.0,
                    "size": picture.size.0,
                },
            }),
        }
    }
}

/// The one argument the Flow program is run with:
/// A Living request whose context is the exact form of its selected route.
/// Flow's Living has no place for what he sent beside his words: it follows
/// them as a datom of its own, on a line of its own.
pub trait FlowRequest {
    fn flow_request(&self) -> String;
}

impl FlowRequest for Deliver_Data {
    fn flow_request(&self) -> String {
        let context = match self.delivery_context {
            DeliveryContext::SubjectOnly => self.subject.0.clone(),
            DeliveryContext::ShortReference => MatrixReply {
                message_reference: self.message_reference.clone(),
                subject_option: (!self.subject.0.trim().is_empty()).then(|| self.subject.clone()),
            }
            .datomize(vec![1])
            .named_variant(Vec::new(), stringify!(MatrixReply))
            .protosize()
            .compact(),
        };
        let attachment = self.attachment_option.iter().map(|attachment| {
            attachment
                .datomize(vec![1])
                .named_variant(Vec::new(), stringify!(Attachment))
                .protosize()
                .compact()
        });
        let words = (!self.text.0.is_empty()).then(|| self.text.0.clone());
        let living = FlowLiving {
            context: Context(context),
            text: Text(
                words
                    .into_iter()
                    .chain(attachment)
                    .collect::<Vec<_>>()
                    .join("\n"),
            ),
        };
        format!(
            "Send.{{ {} Living.{} }}",
            self.faculty.compact_text(),
            living.compact_text()
        )
    }
}

/// Whether an answer of the Flow program's is Flow's taking of the request.
pub trait FlowAnswer {
    fn is_taking(&self) -> bool;
}

impl FlowAnswer for str {
    fn is_taking(&self) -> bool {
        let mut unbounded = Budget {
            remaining: i64::MAX,
            reader: ReaderBudget::try_from(i64::MAX as usize).expect("Protos takes i64::MAX"),
            depth: 0,
            maximum_depth: i64::MAX,
        };
        Potential::<FlowTaking>::from(self)
            .actualize(&mut unbounded)
            .is_ok()
    }
}
