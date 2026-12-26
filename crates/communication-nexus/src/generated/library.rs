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
pub struct ReadyConfiguration {
    pub credential: meta_signal_communication_nexus::Credential,
    pub living: meta_signal_communication_nexus::Living,
    pub device: meta_signal_communication_nexus::Device,
    pub listening: meta_signal_communication_nexus::Listening,
    pub call_timeout: meta_signal_communication_nexus::CallTimeout,
    pub pause: meta_signal_communication_nexus::Pause,
    pub choosing: meta_signal_communication_nexus::Choosing,
    pub unthreaded: meta_signal_communication_nexus::Unthreaded,
}
#[rustfmt::skip]
pub const DIGEST: ::signal::ContractDigest = ::signal::Handshake::composed(
    ::signal::ContractDigest(-8811862414844673644i64),
    &[::meta_signal_communication_nexus::DIGEST],
);
