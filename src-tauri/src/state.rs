//! What the commands share while the app runs.

use crate::store::Store;
use std::sync::{Mutex, MutexGuard};
use tokio_util::sync::CancellationToken;

pub struct App {
    pub client: reqwest::Client,
    store: Mutex<Store>,
    /// Set while a download is running.
    running: Mutex<Option<CancellationToken>>,
}

impl App {
    pub fn new(client: reqwest::Client, store: Store) -> Self {
        Self {
            client,
            store: Mutex::new(store),
            running: Mutex::new(None),
        }
    }

    pub fn store(&self) -> MutexGuard<'_, Store> {
        lock(&self.store)
    }

    /// Only one download runs at a time. Pair with `end_download`.
    pub fn begin_download(&self) -> Result<CancellationToken, String> {
        let mut running = lock(&self.running);
        if running.is_some() {
            return Err("Un téléchargement est déjà en cours.".into());
        }
        Ok(running.insert(CancellationToken::new()).clone())
    }

    pub fn end_download(&self) {
        *lock(&self.running) = None;
    }

    pub fn cancel_download(&self) {
        if let Some(cancel) = lock(&self.running).as_ref() {
            cancel.cancel();
        }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}
