//! In-process rooms.
//!
//! Each member has a bounded queue. A member that cannot keep up is removed, so
//! that one slow connection never makes the server hoard messages for it.
//! A room exists exactly as long as somebody is in it.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

use tokio::sync::mpsc;
use uuid::Uuid;

/// Messages a member may fall behind by before it is disconnected.
const BUFFER: usize = 512;

pub struct Hub<T> {
    state: Arc<Mutex<State<T>>>,
}

struct State<T> {
    rooms: HashMap<Uuid, HashMap<u64, mpsc::Sender<T>>>,
    /// Members that have joined and not yet left, including removed ones.
    present: HashMap<Uuid, usize>,
    next_member: u64,
}

impl<T> Clone for Hub<T> {
    fn clone(&self) -> Self {
        Self {
            state: Arc::clone(&self.state),
        }
    }
}

impl<T> Default for Hub<T> {
    fn default() -> Self {
        Self {
            state: Arc::new(Mutex::new(State {
                rooms: HashMap::new(),
                present: HashMap::new(),
                next_member: 0,
            })),
        }
    }
}

/// One connection's place in a room. Dropping it leaves the room.
pub struct Member<T> {
    hub: Hub<T>,
    room: Uuid,
    id: u64,
    messages: mpsc::Receiver<T>,
}

impl<T: Clone> Hub<T> {
    pub fn join(&self, room: Uuid) -> Member<T> {
        let (sender, messages) = mpsc::channel(BUFFER);
        let mut state = self.lock();
        let id = state.next_member;
        state.next_member += 1;
        state.rooms.entry(room).or_default().insert(id, sender);
        *state.present.entry(room).or_default() += 1;
        drop(state);
        Member {
            hub: self.clone(),
            room,
            id,
            messages,
        }
    }

    /// Queues `message` for everyone in the room.
    pub fn broadcast(&self, room: Uuid, message: T) {
        if let Some(peers) = self.lock().rooms.get_mut(&room) {
            // Sending fails when a queue is full or closed; drop that member.
            peers.retain(|_, peer| peer.try_send(message.clone()).is_ok());
        }
    }

    pub fn room_count(&self) -> usize {
        self.lock().rooms.len()
    }
}

impl<T> Hub<T> {
    fn lock(&self) -> MutexGuard<'_, State<T>> {
        // The maps stay consistent even if a holder panicked.
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl<T> Member<T> {
    /// Tells this member's own messages apart from those of others.
    pub fn id(&self) -> u64 {
        self.id
    }

    /// The next message, or `None` once this member has been removed for
    /// falling behind.
    pub async fn recv(&mut self) -> Option<T> {
        self.messages.recv().await
    }
}

impl<T> Drop for Member<T> {
    fn drop(&mut self) {
        let mut state = self.hub.lock();
        if let Some(peers) = state.rooms.get_mut(&self.room) {
            peers.remove(&self.id);
        }
        if let Some(present) = state.present.get_mut(&self.room) {
            *present -= 1;
            if *present == 0 {
                state.present.remove(&self.room);
                state.rooms.remove(&self.room);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROOM: Uuid = Uuid::from_u128(1);

    #[tokio::test]
    async fn broadcast_reaches_every_member_of_the_room_only() {
        let hub = Hub::default();
        let mut first = hub.join(ROOM);
        let mut second = hub.join(ROOM);
        let mut elsewhere = hub.join(Uuid::from_u128(2));

        hub.broadcast(ROOM, 7);

        assert_eq!(first.recv().await, Some(7));
        assert_eq!(second.recv().await, Some(7));
        assert!(elsewhere.messages.try_recv().is_err());
    }

    #[tokio::test]
    async fn broadcast_removes_a_member_that_falls_behind() {
        let hub = Hub::default();
        let mut slow = hub.join(ROOM);

        for number in 0..=BUFFER {
            hub.broadcast(ROOM, number);
        }

        for number in 0..BUFFER {
            assert_eq!(slow.recv().await, Some(number));
        }
        assert_eq!(slow.recv().await, None);
    }

    #[test]
    fn room_is_forgotten_when_the_last_member_leaves() {
        let hub = Hub::<u8>::default();
        let first = hub.join(ROOM);
        let second = hub.join(ROOM);
        drop(first);
        assert_eq!(hub.room_count(), 1);
        drop(second);
        assert_eq!(hub.room_count(), 0);
    }
}
