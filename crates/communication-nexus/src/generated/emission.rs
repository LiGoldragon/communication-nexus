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
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "datom", derive(datom_codec::Datomizable, datom_codec::Composing))]
pub struct Homeserver(pub alloc::string::String);
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "datom", derive(datom_codec::Datomizable, datom_codec::Composing))]
pub struct UserId(pub alloc::string::String);
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "datom", derive(datom_codec::Datomizable, datom_codec::Composing))]
pub struct AccessToken(pub alloc::string::String);
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "datom", derive(datom_codec::Datomizable, datom_codec::Composing))]
pub struct RoomId(pub alloc::string::String);
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(feature = "datom", derive(datom_codec::Datomizable, datom_codec::Composing))]
pub struct Batch(pub alloc::string::String);
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "datom", derive(datom_codec::Datomizable, datom_codec::Composing))]
pub struct Session {
    pub homeserver: Homeserver,
    pub user_id: UserId,
    pub access_token: AccessToken,
    pub device: meta_signal_communication_nexus::Device,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "datom", derive(datom_codec::Datomizable, datom_codec::Composing))]
pub enum Place {
    InThread(signal_communication_nexus::EventId),
    Replying(signal_communication_nexus::EventId),
    Unthreaded,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "datom", derive(datom_codec::Datomizable, datom_codec::Composing))]
pub struct Words {
    pub event_id: signal_communication_nexus::EventId,
    pub user_id: UserId,
    pub place: Place,
    pub text: signal_communication_nexus::Text,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "datom", derive(datom_codec::Datomizable, datom_codec::Composing))]
pub struct SignIn_Data {
    pub secret_reader: meta_signal_communication_nexus::SecretReader,
    pub credential: meta_signal_communication_nexus::Credential,
    pub device: meta_signal_communication_nexus::Device,
    pub call_timeout: meta_signal_communication_nexus::CallTimeout,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "datom", derive(datom_codec::Datomizable, datom_codec::Composing))]
pub struct OpenRoom_Data {
    pub session: Session,
    pub living: meta_signal_communication_nexus::Living,
    pub call_timeout: meta_signal_communication_nexus::CallTimeout,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "datom", derive(datom_codec::Datomizable, datom_codec::Composing))]
pub struct Post_Data {
    pub session: Session,
    pub room_id: RoomId,
    pub living: meta_signal_communication_nexus::Living,
    pub faculty: signal_communication_nexus::Faculty,
    pub subject: signal_communication_nexus::Subject,
    pub text: signal_communication_nexus::Text,
    pub call_timeout: meta_signal_communication_nexus::CallTimeout,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "datom", derive(datom_codec::Datomizable, datom_codec::Composing))]
pub struct Listen_Data {
    pub session: Session,
    pub room_id: RoomId,
    pub batch_option: core::option::Option<Batch>,
    pub listening: meta_signal_communication_nexus::Listening,
    pub call_timeout: meta_signal_communication_nexus::CallTimeout,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "datom", derive(datom_codec::Datomizable, datom_codec::Composing))]
pub struct Deliver_Data {
    pub flow_program: meta_signal_communication_nexus::FlowProgram,
    pub faculty: signal_communication_nexus::Faculty,
    pub subject: signal_communication_nexus::Subject,
    pub text: signal_communication_nexus::Text,
    pub call_timeout: meta_signal_communication_nexus::CallTimeout,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "datom", derive(datom_codec::Datomizable, datom_codec::Composing))]
pub enum Emission {
    SignIn(SignIn_Data),
    OpenRoom(OpenRoom_Data),
    Post(Post_Data),
    Listen(Listen_Data),
    Deliver(Deliver_Data),
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "datom", derive(datom_codec::Datomizable, datom_codec::Composing))]
pub enum Signing_Data {
    SignedIn(Session),
    Unsigned(signal_communication_nexus::Failure),
    LaneFailed(nexus_exchange::LaneFailure),
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "datom", derive(datom_codec::Datomizable, datom_codec::Composing))]
pub enum Opening_Data {
    Opened(RoomId),
    Unopened(signal_communication_nexus::Failure),
    LaneFailed(nexus_exchange::LaneFailure),
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "datom", derive(datom_codec::Datomizable, datom_codec::Composing))]
pub enum Posting_Data {
    Posted(signal_communication_nexus::EventId),
    Unposted(signal_communication_nexus::Failure),
    LaneFailed(nexus_exchange::LaneFailure),
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "datom", derive(datom_codec::Datomizable, datom_codec::Composing))]
pub struct Hearing_Data_Heard_Data {
    pub words_vector: alloc::vec::Vec<Words>,
    pub batch: Batch,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "datom", derive(datom_codec::Datomizable, datom_codec::Composing))]
pub enum Hearing_Data {
    Heard(Hearing_Data_Heard_Data),
    Unheard(signal_communication_nexus::Failure),
    LaneFailed(nexus_exchange::LaneFailure),
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "datom", derive(datom_codec::Datomizable, datom_codec::Composing))]
pub enum Delivering_Data {
    Delivered,
    Undelivered(signal_communication_nexus::Diagnostic),
    LaneFailed(nexus_exchange::LaneFailure),
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "datom", derive(datom_codec::Datomizable, datom_codec::Composing))]
pub enum Outcome {
    Signing(Signing_Data),
    Opening(Opening_Data),
    Posting(Posting_Data),
    Hearing(Hearing_Data),
    Delivering(Delivering_Data),
    LaneFailed(nexus_exchange::LaneFailure),
}
#[rustfmt::skip]
pub trait Emitted {
    type Outcome;
}
#[rustfmt::skip]
pub trait Emittable<Translator>: Emitted {
    fn emit(&self, translator: &Translator) -> Self::Outcome;
}
#[rustfmt::skip]
impl Emitted for SignIn_Data {
    type Outcome = Signing_Data;
}
#[rustfmt::skip]
impl Emitted for OpenRoom_Data {
    type Outcome = Opening_Data;
}
#[rustfmt::skip]
impl Emitted for Post_Data {
    type Outcome = Posting_Data;
}
#[rustfmt::skip]
impl Emitted for Listen_Data {
    type Outcome = Hearing_Data;
}
#[rustfmt::skip]
impl Emitted for Deliver_Data {
    type Outcome = Delivering_Data;
}
