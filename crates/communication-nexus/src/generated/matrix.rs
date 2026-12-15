#![allow(
    dead_code,
    non_camel_case_types,
    non_snake_case,
    unused_extern_crates,
    clippy::type_complexity
)]
#[rustfmt::skip]
extern crate alloc;
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct Root {
    pub event_id: signal_communication_nexus::EventId,
    pub faculty: signal_communication_nexus::Faculty,
    pub subject: signal_communication_nexus::Subject,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct InboxSequence(pub i64);
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct InboxRecord {
    pub message_reference: signal_communication_nexus::MessageReference,
    pub faculty: signal_communication_nexus::Faculty,
    pub subject: signal_communication_nexus::Subject,
    pub text: signal_communication_nexus::Text,
    pub inbox_sequence: InboxSequence,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub enum ReplyReadback {
    AwaitingReadback,
    ReadBack,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct RecordedReplyBeforePurpose {
    pub message_reference: signal_communication_nexus::MessageReference,
    pub in_reply_to_reference: signal_communication_nexus::InReplyToReference,
    pub inbox_sequence: InboxSequence,
    pub reply_readback: ReplyReadback,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct RecordedReply {
    pub message_reference: signal_communication_nexus::MessageReference,
    pub in_reply_to_reference: signal_communication_nexus::InReplyToReference,
    pub inbox_sequence: InboxSequence,
    pub reply_readback: ReplyReadback,
    pub thread_purpose: communication_emission::ThreadPurpose,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct ReferencedMessage {
    pub message_reference: signal_communication_nexus::MessageReference,
    pub matrix_thread: signal_communication_nexus::MatrixThread,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct Chat {
    pub room_id: communication_emission::RoomId,
    pub batch_option: core::option::Option<communication_emission::Batch>,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct StoredConfiguration {
    pub configuration: meta_signal_communication_nexus::Configuration,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct PendingIntakeCalls(
    pub alloc::vec::Vec<meta_signal_communication_nexus::IntakeCall>,
);
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct StoredIntake {
    pub intake_mode: meta_signal_communication_nexus::IntakeMode,
    pub intake_call_id: meta_signal_communication_nexus::IntakeCallId,
    pub pending_intake_calls: PendingIntakeCalls,
    pub intake_continuity: meta_signal_communication_nexus::IntakeContinuity,
    pub quarantined_messages: meta_signal_communication_nexus::QuarantinedMessages,
}
