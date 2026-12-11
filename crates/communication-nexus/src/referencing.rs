//! The Thinking Machine names Matrix messages by issued references, not by
//! guessing how much of an event ID to copy.

use signal_communication_nexus::{
    EventId, MatrixThread, MessageReference, ReplyTo, ThreadRoom, ThreadRoot,
};

use crate::emission::RoomId;

/// The exact room, thread root, and event to answer. A new root is its own
/// reply target.
pub(crate) fn message_at(
    room: &RoomId,
    root: Option<&ThreadRoot>,
    event: &EventId,
) -> MatrixThread {
    MatrixThread {
        thread_room: ThreadRoom(room.0.clone()),
        thread_root: root.cloned().unwrap_or_else(|| ThreadRoot(event.0.clone())),
        reply_to: ReplyTo(event.0.clone()),
    }
}

/// The starting slot for a target in the reference space. Each field is
/// length-delimited so distinct tuples cannot have the same hash input.
pub(crate) fn reference_slot(thread: &MatrixThread) -> u32 {
    let mut hash = blake3::Hasher::new();
    for part in [
        &thread.thread_room.0,
        &thread.thread_root.0,
        &thread.reply_to.0,
    ] {
        hash.update(&(part.len() as u64).to_le_bytes());
        hash.update(part.as_bytes());
    }
    let hash = hash.finalize();
    u32::from_le_bytes(hash.as_bytes().first_chunk().copied().unwrap())
}

/// A reference always has one width and spelling. There are no prefix
/// matches; a collision takes the next free slot, not another name for the
/// first target.
pub(crate) fn message_reference(slot: u32) -> MessageReference {
    MessageReference(format!("m{slot:08x}"))
}
