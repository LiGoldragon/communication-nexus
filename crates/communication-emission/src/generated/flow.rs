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
pub struct FlowLiving {
    pub context: Context,
    pub text: signal_communication_nexus::Text,
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
#[rkyv(derive(PartialEq, Eq, PartialOrd, Ord))]
pub struct Context(pub alloc::string::String);
#[cfg(feature = "datom")]
#[rustfmt::skip]
impl datom_codec::Keying for Context {
    fn as_word(&self) -> &str {
        datom_codec::Keying::as_word(&self.0)
    }
    fn from_word(word: &str) -> Self {
        Self(datom_codec::Keying::from_word(word))
    }
}
#[rustfmt::skip]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "datom",
    derive(datom_codec::Datomizable, datom_codec::Compositional)
)]
pub struct MatrixReply {
    pub message_reference: signal_communication_nexus::MessageReference,
    pub subject_option: core::option::Option<signal_communication_nexus::Subject>,
}
#[rustfmt::skip]
pub const DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
    ::signal::ContractDigest(8169240147613438133i64),
    &[::signal_communication_nexus::DIGEST],
);
