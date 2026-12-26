//! Admission control for the compiler, which is slow and runs few at a time.

use std::{
    collections::HashSet,
    sync::{Arc, Mutex, PoisonError},
};

use ed_errors::AppError;
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use uuid::Uuid;

/// One compilation per user, so that nobody can fill the queue alone, and a
/// bounded number of users waiting.
#[derive(Clone)]
pub struct CompileQueue {
    workers: Arc<Semaphore>,
    users: Arc<Mutex<HashSet<Uuid>>>,
    max_users: usize,
}

/// Holds a worker until dropped.
#[derive(Debug)]
pub struct Slot {
    _worker: OwnedSemaphorePermit,
    _ticket: Ticket,
}

#[derive(Debug)]
struct Ticket {
    users: Arc<Mutex<HashSet<Uuid>>>,
    user: Uuid,
}

impl Drop for Ticket {
    fn drop(&mut self) {
        // The set stays usable even if a holder panicked.
        self.users
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&self.user);
    }
}

impl CompileQueue {
    pub fn new(workers: usize, max_users: usize) -> Self {
        Self {
            workers: Arc::new(Semaphore::new(workers)),
            users: Arc::default(),
            max_users,
        }
    }

    /// Waits for a worker, or fails at once if the user already has a request
    /// in the queue or the queue is full.
    pub async fn enter(&self, user: Uuid) -> Result<Slot, AppError> {
        let ticket = self.ticket(user)?;
        let worker = self
            .workers
            .clone()
            .acquire_owned()
            .await
            .map_err(|_| AppError::Internal("latex concurrency: semaphore closed".into()))?;
        Ok(Slot {
            _worker: worker,
            _ticket: ticket,
        })
    }

    fn ticket(&self, user: Uuid) -> Result<Ticket, AppError> {
        let mut users = self.users.lock().unwrap_or_else(PoisonError::into_inner);
        if users.contains(&user) {
            return Err(AppError::Busy(
                "you already have a compilation running".into(),
            ));
        }
        if users.len() >= self.max_users {
            return Err(AppError::Busy(
                "the compiler is busy; try again shortly".into(),
            ));
        }
        users.insert(user);
        Ok(Ticket {
            users: Arc::clone(&self.users),
            user,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALICE: Uuid = Uuid::from_u128(1);
    const BOB: Uuid = Uuid::from_u128(2);

    #[tokio::test]
    async fn enter_refuses_a_second_request_from_the_same_user() {
        let queue = CompileQueue::new(2, 8);
        let _first = queue.enter(ALICE).await.expect("slot");
        assert!(matches!(queue.enter(ALICE).await, Err(AppError::Busy(_))));
    }

    #[tokio::test]
    async fn enter_refuses_when_the_queue_is_full() {
        let queue = CompileQueue::new(1, 1);
        let _first = queue.enter(ALICE).await.expect("slot");
        assert!(matches!(queue.enter(BOB).await, Err(AppError::Busy(_))));
    }

    #[tokio::test]
    async fn dropping_a_slot_lets_the_user_compile_again() {
        let queue = CompileQueue::new(1, 8);
        drop(queue.enter(ALICE).await.expect("slot"));
        assert!(queue.enter(ALICE).await.is_ok());
    }
}
