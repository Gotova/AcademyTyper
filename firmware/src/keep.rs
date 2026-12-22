//! What the board remembers: the config and the profiles' progress, in RAM and on flash.
//!
//! Settings and the time zone are saved a few seconds after they last changed (the app sends them
//! whenever something changes). Wi-Fi, pairing and a reset are saved at once. Progress is saved at
//! most every [`PROGRESS_EVERY`]: the app sends it every few seconds while someone writes, and
//! flash sectors wear out; every PC keeps a full copy anyway.

use alloc::string::String;
use alloc::vec::Vec;
use desk_link::ProfileInfo;
use desk_store::{Config, Store};
use embassy_time::{Duration, Instant};
use log::{info, warn};
use progress::Progress;

use crate::flash::Storage;

const CONFIG_AFTER: Duration = Duration::from_secs(5);
pub const PROGRESS_EVERY: Duration = Duration::from_secs(10 * 60);

pub struct Keep<'d> {
    /// None when the flash has no storage partition: the board then forgets on restart.
    store: Option<Store<Storage<'d>>>,
    pub config: Config,
    config_changed: Option<Instant>,
    /// Profiles loaded or changed since the start: (name, progress, unsaved since).
    profiles: Vec<(String, Progress, Option<Instant>)>,
}

impl<'d> Keep<'d> {
    /// Reads what was kept; a new board gets `new_id` and saves it.
    pub fn open(storage: Option<(Storage<'d>, u32)>, new_id: u64) -> Self {
        let mut store = storage.map(|(flash, size)| Store::new(flash, size));
        let loaded = store.as_mut().and_then(|s| match s.load_config() {
            Ok(c) => c,
            Err(e) => {
                warn!("reading the config failed: {e:?}");
                None
            }
        });
        let mut keep = Self { store, config: Config::new(new_id), config_changed: None, profiles: Vec::new() };
        match loaded {
            Some(config) => keep.config = config,
            None => {
                info!("no config yet: a new board");
                keep.save_config();
            }
        }
        if keep.store.is_none() {
            warn!("no storage partition: nothing is kept over a restart");
        }
        keep
    }

    /// The whole flash, for program updates (None without a storage partition).
    pub fn flash(&mut self) -> Option<&mut esp_hal::flash::Flash<'d, esp_hal::Blocking>> {
        self.store.as_mut().map(|s| s.flash_mut().raw())
    }

    /// Changes the config; it is saved a few seconds after the last change.
    pub fn change(&mut self, f: impl FnOnce(&mut Config)) {
        let before = self.config.clone();
        f(&mut self.config);
        if self.config != before {
            self.config_changed = Some(Instant::now());
        }
    }

    /// Changes the config and saves it now. False if it couldn't be saved.
    pub fn change_now(&mut self, f: impl FnOnce(&mut Config)) -> bool {
        f(&mut self.config);
        self.save_config()
    }

    /// The board's copy of a profile (empty if it has none).
    pub fn progress(&mut self, profile: &str) -> &Progress {
        let i = self.load(profile);
        &self.profiles[i].1
    }

    /// Every profile the board keeps, with its words (for the setup on a new PC). Profiles not in
    /// RAM are read from flash for this and not kept, so asking costs no memory afterwards.
    pub fn profiles(&mut self) -> Vec<ProfileInfo> {
        let mut out: Vec<ProfileInfo> = Vec::new();
        let homes: Vec<(usize, String)> = self.config.homes.iter().enumerate().filter_map(|(i, h)| Some((i, h.clone()?))).collect();
        for (home, name) in homes {
            let words = match self.profiles.iter().find(|(n, _, _)| *n == name) {
                Some((_, p, _)) => p.lifetime(),
                None => match self.store.as_mut().map(|s| s.load_progress(home)) {
                    Some(Ok(Some((stored, p)))) if stored == name => p.lifetime(),
                    Some(Err(e)) => {
                        warn!("reading {name}'s progress failed: {e:?}");
                        0
                    }
                    _ => 0,
                },
            };
            out.push(ProfileInfo { name, words });
        }
        // Without a storage partition profiles only live in RAM (and have no home).
        if self.store.is_none() {
            out.extend(self.profiles.iter().map(|(name, p, _)| ProfileInfo { name: name.clone(), words: p.lifetime() }));
        }
        out
    }

    /// Takes in progress from the app. False if there is no room for another profile.
    pub fn merge(&mut self, profile: &str, theirs: &Progress) -> bool {
        let homes = self.store.as_ref().map_or(0, Store::homes);
        if self.store.is_some() && self.config.home_of(profile).is_none() {
            if self.config.claim_home(profile, homes).is_none() {
                return false;
            }
            self.save_config();
        }
        let i = self.load(profile);
        let (_, mine, changed) = &mut self.profiles[i];
        let before = mine.clone();
        mine.merge(theirs);
        if *mine != before && changed.is_none() {
            *changed = Some(Instant::now());
        }
        true
    }

    /// Saves what is due. Call about once a second.
    pub fn tick(&mut self) {
        if self.config_changed.is_some_and(|t| t.elapsed() >= CONFIG_AFTER) {
            self.save_config();
        }
        for i in 0..self.profiles.len() {
            if self.profiles[i].2.is_some_and(|t| t.elapsed() >= PROGRESS_EVERY) {
                self.save_progress(i);
            }
        }
    }

    /// Forgets a profile and its progress (settings → delete profile). False if the flash
    /// couldn't be changed.
    pub fn forget(&mut self, profile: &str) -> bool {
        self.profiles.retain(|(name, _, _)| name != profile);
        let Some(home) = self.config.free_home(profile) else { return true };
        info!("forgetting profile {profile}");
        let erased = match self.store.as_mut().map(|s| s.erase_home(home)) {
            Some(Err(e)) => {
                warn!("erasing {profile}'s progress failed: {e:?}");
                false
            }
            _ => true,
        };
        self.save_config() && erased
    }

    /// Forgets everything and becomes a new board with `new_id`.
    pub fn reset(&mut self, new_id: u64) -> bool {
        self.profiles.clear();
        self.config = Config::new(new_id);
        self.config_changed = None;
        let erased = match self.store.as_mut().map(Store::erase_all) {
            Some(Err(e)) => {
                warn!("erasing failed: {e:?}");
                false
            }
            _ => true,
        };
        erased && self.save_config()
    }

    fn load(&mut self, profile: &str) -> usize {
        if let Some(i) = self.profiles.iter().position(|(name, _, _)| name == profile) {
            return i;
        }
        let stored = match (self.store.as_mut(), self.config.home_of(profile)) {
            (Some(store), Some(home)) => match store.load_progress(home) {
                Ok(Some((name, p))) if name == profile => p,
                Ok(_) => Progress::default(),
                Err(e) => {
                    warn!("reading {profile}'s progress failed: {e:?}");
                    Progress::default()
                }
            },
            _ => Progress::default(),
        };
        self.profiles.push((profile.into(), stored, None));
        self.profiles.len() - 1
    }

    fn save_config(&mut self) -> bool {
        self.config_changed = None;
        let Some(store) = self.store.as_mut() else { return true };
        match store.save_config(&self.config) {
            Ok(()) => true,
            Err(e) => {
                warn!("saving the config failed: {e:?}");
                false
            }
        }
    }

    fn save_progress(&mut self, i: usize) {
        let (name, progress, changed) = &mut self.profiles[i];
        *changed = None;
        let (Some(store), Some(home)) = (self.store.as_mut(), self.config.home_of(name)) else { return };
        let started = Instant::now();
        match store.save_progress(home, name, progress) {
            Ok(()) => info!("saved {name}'s progress in {} ms", started.elapsed().as_millis()),
            Err(e) => warn!("saving {name}'s progress failed: {e:?}"),
        }
    }
}
