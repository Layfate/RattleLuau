//! Loads and saves the players' profiles.

use roblox::*;
use shared::Profile;
use std::collections::HashMap;

const TRIES: u32 = 3;

pub struct Saves {
    store: DataStore,
    /// By user id. A player is only in here once their data has loaded, so
    /// that a failed load never overwrites what they had.
    profiles: HashMap<i64, Profile>,
}

fn key(user: i64) -> String {
    format!("player_{user}")
}

/// Tries a few times, since data stores fail now and then.
fn retry<T, F: FnMut() -> Result<T, String>>(mut attempt: F) -> Result<T, String> {
    let mut tries = 1;
    loop {
        match attempt() {
            Err(_) if tries < TRIES => {
                task::wait(tries as f64);
                tries += 1;
            }
            result => return result,
        }
    }
}

/// What is saved for a player, or a new profile. This waits for Roblox, so it
/// doesn't borrow the [`Saves`].
pub fn load(store: &DataStore, user: i64) -> Result<Profile, String> {
    retry(|| store.get_async::<Profile>(&key(user))).map(Option::unwrap_or_default)
}

pub fn save(store: &DataStore, user: i64, profile: &Profile) {
    if let Err(why) = retry(|| store.set_async(&key(user), profile)) {
        warn(&format!("couldn't save {}: {why}", key(user)));
    }
}

impl Saves {
    pub fn new() -> Saves {
        Saves { store: DataStoreService::service().get_data_store("Profiles"), profiles: HashMap::new() }
    }

    pub fn store(&self) -> DataStore {
        self.store
    }

    pub fn add(&mut self, user: i64, profile: Profile) {
        self.profiles.insert(user, profile);
    }

    pub fn remove(&mut self, user: i64) -> Option<Profile> {
        self.profiles.remove(&user)
    }

    pub fn get(&mut self, user: i64) -> Option<&mut Profile> {
        self.profiles.get_mut(&user)
    }

    pub fn users(&self) -> Vec<i64> {
        self.profiles.keys().copied().collect()
    }
}
