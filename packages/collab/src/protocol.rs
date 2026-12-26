//! The few operations the server performs on Yjs updates.

use std::collections::HashMap;

use yrs::{
    block::ClientID,
    sync::{awareness::AwarenessUpdateEntry, AwarenessUpdate, Message, SyncMessage},
    updates::{decoder::Decode, encoder::Encode},
    Doc, ReadTxn, StateVector, Text, Transact, Update,
};

/// An update that changes nothing.
const EMPTY_UPDATE: [u8; 2] = [0, 0];
/// The client id of content the server creates itself.
const SEED_CLIENT: u64 = 1;

/// One update with the same effect as all of `updates`.
pub fn merge(updates: &[Vec<u8>]) -> Result<Vec<u8>, yrs::encoding::read::Error> {
    if updates.is_empty() {
        return Ok(EMPTY_UPDATE.to_vec());
    }
    yrs::merge_updates_v1(updates)
}

/// The update that puts `content` into the shared text `name`.
///
/// The same input always gives the same update, so seeding twice does not
/// repeat the content.
pub fn seed_text(name: &str, content: &str) -> Vec<u8> {
    let doc = Doc::with_client_id(SEED_CLIENT);
    let text = doc.get_or_insert_text(name);
    text.insert(&mut doc.transact_mut(), 0, content);
    let txn = doc.transact();
    txn.encode_state_as_update_v1(&StateVector::default())
}

pub(crate) fn is_empty(update: &[u8]) -> bool {
    update == EMPTY_UPDATE
}

pub(crate) fn is_valid(update: &[u8]) -> bool {
    Update::decode_v1(update).is_ok()
}

/// Asks the other side for everything `state` lacks.
pub(crate) fn sync_step_1(state: &[u8]) -> Result<Vec<u8>, yrs::encoding::read::Error> {
    let vector = yrs::encode_state_vector_from_update_v1(state)?;
    let vector = StateVector::decode_v1(&vector)?;
    Ok(Message::Sync(SyncMessage::SyncStep1(vector)).encode_v1())
}

/// Answers a step 1 with what its sender lacks.
pub(crate) fn sync_step_2(
    state: &[u8],
    theirs: &StateVector,
) -> Result<Vec<u8>, yrs::encoding::read::Error> {
    let difference = yrs::diff_updates_v1(state, &theirs.encode_v1())?;
    Ok(Message::Sync(SyncMessage::SyncStep2(difference)).encode_v1())
}

/// The type of the server's "your change is stored" message. Every update or
/// sync reply from a client is answered with one, in order.
const SAVED: u8 = 100;

pub(crate) fn saved_message() -> Vec<u8> {
    Message::Custom(SAVED, Vec::new()).encode_v1()
}

pub(crate) fn update_message(update: Vec<u8>) -> Vec<u8> {
    Message::Sync(SyncMessage::Update(update)).encode_v1()
}

pub(crate) fn awareness_query() -> Vec<u8> {
    Message::AwarenessQuery.encode_v1()
}

/// The client behind a connection, as its presence messages describe it.
pub(crate) struct Presence {
    client: ClientID,
    clock: u32,
}

impl Presence {
    /// A client's first presence message is about itself alone; later ones may
    /// repeat what it knows about others, so only its own entry is followed.
    pub(crate) fn note(presence: &mut Option<Self>, update: &AwarenessUpdate) {
        match presence {
            Some(own) => {
                if let Some(entry) = update.clients.get(&own.client) {
                    own.clock = entry.clock;
                }
            }
            None if update.clients.len() == 1 => {
                *presence = update.clients.iter().next().map(|(client, entry)| Self {
                    client: *client,
                    clock: entry.clock,
                });
            }
            None => {}
        }
    }

    /// The message telling others that this client is gone. It carries the
    /// last clock seen, so it never outranks a newer connection of the client.
    pub(crate) fn removal(&self) -> Vec<u8> {
        let entry = AwarenessUpdateEntry {
            clock: self.clock,
            json: "null".into(),
        };
        Message::Awareness(AwarenessUpdate {
            clients: HashMap::from([(self.client, entry)]),
        })
        .encode_v1()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use yrs::GetString;

    fn presence_of(clients: &[(u64, u32)]) -> AwarenessUpdate {
        AwarenessUpdate {
            clients: clients
                .iter()
                .map(|&(client, clock)| {
                    let entry = AwarenessUpdateEntry {
                        clock,
                        json: "{}".into(),
                    };
                    (ClientID::new(client), entry)
                })
                .collect(),
        }
    }

    #[test]
    fn removal_names_only_the_connection_itself() {
        let mut presence = None;
        Presence::note(&mut presence, &presence_of(&[(10, 1)]));
        Presence::note(&mut presence, &presence_of(&[(10, 4), (20, 9)]));

        let removal = presence.expect("presence").removal();

        match Message::decode_v1(&removal).expect("message") {
            Message::Awareness(update) => {
                assert_eq!(update.clients.len(), 1);
                let entry = &update.clients[&ClientID::new(10)];
                assert_eq!((entry.clock, entry.json.as_ref()), (4, "null"));
            }
            other => panic!("unexpected {other:?}"),
        }
    }

    fn read(update: &[u8]) -> String {
        let doc = Doc::new();
        let text = doc.get_or_insert_text("t");
        doc.transact_mut()
            .apply_update(Update::decode_v1(update).expect("update"))
            .expect("apply");
        let txn = doc.transact();
        text.get_string(&txn)
    }

    /// The update `client` makes by typing `content` into an empty text.
    fn typed(client: u64, content: &str) -> Vec<u8> {
        let doc = Doc::with_client_id(client);
        let text = doc.get_or_insert_text("t");
        text.insert(&mut doc.transact_mut(), 0, content);
        let txn = doc.transact();
        txn.encode_state_as_update_v1(&StateVector::default())
    }

    #[test]
    fn merge_keeps_what_two_people_typed() {
        let merged = merge(&[typed(10, "first "), typed(20, "second ")]).expect("merge");
        let text = read(&merged);
        assert!(
            text.contains("first ") && text.contains("second "),
            "{text}"
        );
    }

    #[test]
    fn seeding_twice_does_not_repeat_the_content() {
        let seed = seed_text("t", "hello");
        assert_eq!(seed, seed_text("t", "hello"));
        let merged = merge(&[seed.clone(), seed]).expect("merge");
        assert_eq!(read(&merged), "hello");
    }

    #[test]
    fn merge_of_nothing_is_an_empty_update() {
        let merged = merge(&[]).expect("merge");
        assert!(is_empty(&merged));
        assert!(is_valid(&merged));
    }

    #[test]
    fn step_2_answers_with_what_is_missing() {
        let state = typed(10, "abc");
        let reply = sync_step_2(&state, &StateVector::default()).expect("reply");
        match Message::decode_v1(&reply).expect("message") {
            Message::Sync(SyncMessage::SyncStep2(update)) => assert_eq!(read(&update), "abc"),
            other => panic!("unexpected {other:?}"),
        }
    }
}
