//! The Thinking Machine names Matrix messages by their issued event-ID prefixes.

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

/// The first four letters of the event ID after its `$`. A collision
/// lengthens the new spelling, never one already issued for another post; an
/// ID with no spelling left is its own.
pub(crate) fn shortest_reference(
    event: &ReplyTo,
    mut held: impl FnMut(&str) -> bool,
) -> MessageReference {
    const MINIMUM_PREFIX: usize = 4;
    let hash = event.0.strip_prefix('$').unwrap_or(&event.0);
    let prefix = (MINIMUM_PREFIX..=hash.len())
        .filter_map(|width| hash.get(..width))
        .find(|prefix| !held(prefix));
    MessageReference(prefix.unwrap_or(&event.0).to_owned())
}
