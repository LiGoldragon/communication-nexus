//! What the translator writes as text: a value as one line of Datom, the
//! body of a post, plain and as the HTML his client shows, and the request
//! that carries his words to Flow.

use crate::Markdown;
use crate::{
    Deliver_Data, DeliveryContext, Extend_Data, Post_Data, PostRelation, Show_Data, Thread_Data,
    ThreadPurpose,
};
use datom_codec::{Datomizable, Variantizing as _};
use protos::{Compactable as _, Protosizable as _};
use pulldown_cmark::{Event, Parser, Tag, TagEnd};
use serde_json::{Value, json};
use signal_communication_nexus::MatrixThread as SignalMatrixThread;

use crate::generated::flow::{Context, FlowLiving, MatrixReply};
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

/// A thing communicated as the living reads it. The root of a thread is
/// headed by its subject; a post inside a thread is its text alone. No post
/// names the faculty: his reply goes back to the faculty the Nexus records.
pub trait PostBody {
    /// The plain body: for a root its subject, then the text as it was
    /// written, Markdown and all.
    fn body(&self) -> String;

    /// The body his client shows: for a root its subject in bold, then the
    /// text's Markdown as HTML. The subject is written as Markdown's own
    /// events, so it is escaped as any text is.
    fn formatted_body(&self) -> String;
}

impl PostBody for Post_Data {
    fn body(&self) -> String {
        match heading(self) {
            Some(subject) if self.text.0.is_empty() => subject.to_owned(),
            Some(subject) => format!("{subject}\n\n{}", self.text.0),
            None => self.text.0.clone(),
        }
    }

    fn formatted_body(&self) -> String {
        let heading = match heading(self) {
            Some(subject) => vec![
                Event::Start(Tag::Paragraph),
                Event::Start(Tag::Strong),
                Event::Text(subject.into()),
                Event::End(TagEnd::Strong),
                Event::End(TagEnd::Paragraph),
            ],
            None => Vec::new(),
        };
        html(heading, &self.text.0)
    }
}

fn heading(post: &Post_Data) -> Option<&str> {
    (matches!(post.post_relation, PostRelation::Standalone) && !post.subject.0.trim().is_empty())
        .then_some(post.subject.0.as_str())
}

/// The HTML his client shows: the events written before the text, then the
/// text's Markdown.
fn html<'text>(before: Vec<Event<'text>>, text: &'text str) -> String {
    let mut html = String::new();
    pulldown_cmark::html::push_html(
        &mut html,
        before
            .into_iter()
            .chain(Parser::new_ext(text, Markdown::options())),
    );
    html
}

/// The Matrix relationship of a message sent in an existing thread. A
/// continuation names its reply target only for compatibility; a direct
/// reply names an event the client should render as the message answered.
pub trait ThreadRelation {
    fn relation(&self) -> Value;
}

impl ThreadRelation for SignalMatrixThread {
    fn relation(&self) -> Value {
        Thread_Data::targeted(self, ThreadPurpose::Continuation).relation()
    }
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

fn relate(content: &mut Value, matrix_thread: Option<&SignalMatrixThread>) {
    if let (Some(content), Some(matrix_thread)) = (content.as_object_mut(), matrix_thread) {
        content.insert("m.relates_to".into(), matrix_thread.relation());
    }
}

impl MessageContent for Post_Data {
    fn content(&self) -> Value {
        let mentions = match &self.post_relation {
            PostRelation::Thread(thread) if thread.thread_purpose == ThreadPurpose::DirectReply => {
                json!({})
            }
            _ => json!({ "user_ids": [self.living.0] }),
        };
        let mut content = json!({
            "msgtype": "m.text",
            "body": self.body(),
            "format": "org.matrix.custom.html",
            "formatted_body": self.formatted_body(),
            "m.mentions": mentions,
        });
        if let PostRelation::Thread(thread) = &self.post_relation {
            content["m.relates_to"] = thread.relation();
        }
        content
    }
}

/// A part of a file inside its thread: its text alone, mentioning no one,
/// since only the thread's root pings him.
impl MessageContent for Extend_Data {
    fn content(&self) -> Value {
        let mut content = json!({
            "msgtype": "m.text",
            "body": self.text.0,
            "format": "org.matrix.custom.html",
            "formatted_body": html(Vec::new(), &self.text.0),
            "m.mentions": {},
        });
        relate(&mut content, Some(&self.matrix_thread));
        content
    }
}

impl MessageContent for Show_Data {
    fn content(&self) -> Value {
        let mut content = json!({
            "msgtype": "m.image",
            "body": self.caption.0,
            "filename": format!("{}.{}", self.caption.0, Png::EXTENSION),
            "url": self.picture.content_uri.0,
            "info": {
                "mimetype": Png::MIME_TYPE,
                "w": self.picture.width.0,
                "h": self.picture.height.0,
                "size": self.picture.size.0,
            },
            "m.mentions": {},
        });
        relate(&mut content, self.matrix_thread_option.as_ref());
        content
    }
}

/// The one argument the Flow program is run with:
/// A Living request whose context is the exact form of its selected route.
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
        let living = FlowLiving {
            context: Context(context),
            text: self.text.clone(),
        };
        format!(
            "Send.{{ {} Living.{} }}",
            self.faculty.compact_text(),
            living.compact_text()
        )
    }
}
