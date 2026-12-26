use tokio::sync::broadcast;
use uuid::Uuid;

/// Someone lost access to an item. `user` is `None` when the item is gone for
/// everyone.
#[derive(Debug, Clone, Copy)]
pub struct Revocation {
    pub item: Uuid,
    pub user: Option<Uuid>,
}

impl Revocation {
    fn applies_to(&self, item: Uuid, user: Uuid) -> bool {
        self.item == item && self.user.is_none_or(|revoked| revoked == user)
    }
}

/// Tells open sockets to close as soon as access is taken away.
#[derive(Clone)]
pub struct Revocations(broadcast::Sender<Revocation>);

impl Default for Revocations {
    fn default() -> Self {
        Self(broadcast::channel(256).0)
    }
}

impl Revocations {
    pub fn revoke(&self, item: Uuid, user: Option<Uuid>) {
        // Sending fails only when no socket is open.
        let _ = self.0.send(Revocation { item, user });
    }

    /// Subscribe before checking access, so that a removal made in between is
    /// not missed.
    pub fn watch(&self, item: Uuid, user: Uuid) -> impl std::future::Future<Output = ()> {
        let mut receiver = self.0.subscribe();
        async move {
            loop {
                match receiver.recv().await {
                    Ok(revocation) if revocation.applies_to(item, user) => return,
                    Ok(_) => {}
                    // Missed messages may have included ours: disconnect, the
                    // client reconnects and access is checked again.
                    Err(_) => return,
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn revocation_for_one_user_spares_the_others() {
        let item = Uuid::from_u128(1);
        let removed = Uuid::from_u128(2);
        let revocation = Revocation {
            item,
            user: Some(removed),
        };
        assert!(revocation.applies_to(item, removed));
        assert!(!revocation.applies_to(item, Uuid::from_u128(3)));
    }

    #[test]
    fn revocation_of_an_item_applies_to_everyone_on_it() {
        let item = Uuid::from_u128(1);
        let revocation = Revocation { item, user: None };
        assert!(revocation.applies_to(item, Uuid::from_u128(3)));
        assert!(!revocation.applies_to(Uuid::from_u128(9), Uuid::from_u128(3)));
    }
}
