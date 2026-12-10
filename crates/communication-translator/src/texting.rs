//! What the translator writes as text: a value as one line of Datom, the
//! body of a post, and the request that carries his words to Flow.

use communication_nexus::emission::{Deliver_Data, Post_Data};
use datom_codec::Datomizable;
use protos::{Compactable as _, Protosizable as _};
use signal_communication_nexus::Target;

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

/// A target as Flow names a thread: its fields alone, with no variant
/// head, `{ Mind communication Opus }` or `{ Direction Code }`.
pub trait Addressing {
    fn address_text(&self) -> String;
}

impl Addressing for Target {
    fn address_text(&self) -> String {
        match self {
            Target::Address(address) => address.compact_text(),
            Target::Faculty(faculty) => faculty.compact_text(),
        }
    }
}

/// A thing communicated as the living reads it: its subject, the thread it
/// came from, then its text.
pub trait PostBody {
    fn body(&self) -> String;
}

impl PostBody for Post_Data {
    fn body(&self) -> String {
        format!(
            "{}\n{}\n\n{}",
            self.subject.0,
            self.target.compact_text(),
            self.text.0
        )
    }
}

/// The one argument the Flow program is run with:
/// `Send.{ <target> Living.{ <subject> <words> } }`.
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
            self.target.address_text(),
            living.compact_text()
        )
    }
}
