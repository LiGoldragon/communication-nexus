//! What the translator writes as text: a value as one line of Datom, the
//! body of a post, plain and as the HTML his client shows, and the request
//! that carries his words to Flow.

use crate::Markdown;
use crate::{Deliver_Data, DeliveryContext, Extend_Data, Post_Data, Show_Data, Writing};
use datom_codec::Datomizable;
use protos::{Compactable as _, Protosizable as _};
use pulldown_cmark::{Event, Parser, Tag, TagEnd};
use serde_json::{Value, json};
use signal_communication_nexus::MatrixThread as SignalMatrixThread;

use crate::generated::flow::{
    Context, FlowContext, FlowLiving, MatrixEdit_Data, MatrixMessage_Data, MatrixMessageEdit_Data,
    MatrixThread_Data,
};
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
        match self.matrix_thread_option {
            None => format!("{}\n\n{}", self.subject.0, self.text.0),
            Some(_) => self.text.0.clone(),
        }
    }

    fn formatted_body(&self) -> String {
        let heading = match self.matrix_thread_option {
            None => vec![
                Event::Start(Tag::Paragraph),
                Event::Start(Tag::Strong),
                Event::Text(self.subject.0.as_str().into()),
                Event::End(TagEnd::Strong),
                Event::End(TagEnd::Paragraph),
            ],
            Some(_) => Vec::new(),
        };
        html(heading, &self.text.0)
    }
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

/// The Matrix relationship of a message sent in an existing thread: the
/// thread alone. Every event in a thread names its canonical root; the event
/// it answers is named only as the reply fallback for a client that shows no
/// threads, marked as a fallback, so a client with threads draws no quote.
pub trait ThreadRelation {
    fn relation(&self) -> Value;
}

impl ThreadRelation for SignalMatrixThread {
    fn relation(&self) -> Value {
        json!({
            "rel_type": "m.thread",
            "event_id": self.thread_root.0,
            "is_falling_back": true,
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
        let mut content = json!({
            "msgtype": "m.text",
            "body": self.body(),
            "format": "org.matrix.custom.html",
            "formatted_body": self.formatted_body(),
            "m.mentions": { "user_ids": [self.living.0] },
        });
        relate(&mut content, self.matrix_thread_option.as_ref());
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
        let context = match (&self.delivery_context, &self.writing) {
            (DeliveryContext::Referenced, Writing::Written) => {
                FlowContext::MatrixMessage(MatrixMessage_Data {
                    message_reference: self.message_reference.clone(),
                    subject: self.subject.clone(),
                })
            }
            (DeliveryContext::Referenced, Writing::Edited) => {
                FlowContext::MatrixMessageEdit(MatrixMessageEdit_Data {
                    message_reference: self.message_reference.clone(),
                    subject: self.subject.clone(),
                })
            }
            (DeliveryContext::Legacy(thread), Writing::Written) => {
                FlowContext::MatrixThread(MatrixThread_Data {
                    matrix_thread: thread.clone(),
                    subject: self.subject.clone(),
                })
            }
            (DeliveryContext::Legacy(thread), Writing::Edited) => {
                FlowContext::MatrixEdit(MatrixEdit_Data {
                    matrix_thread: thread.clone(),
                    subject: self.subject.clone(),
                })
            }
        };
        let living = FlowLiving {
            context: Context(context.compact_text()),
            text: self.text.clone(),
        };
        format!(
            "Send.{{ {} Living.{} }}",
            self.faculty.compact_text(),
            living.compact_text()
        )
    }
}
