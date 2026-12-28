//! Temporary files, caches and logs.

mod find;

use crate::clean::{bin, log_path, record};
use crate::projects::Rating;
use find::{Bases, Found, Rule, Text, RULES};
use serde::Serialize;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::SystemTime;
use tauri::{AppHandle, Manager};

/// What the window was last shown. It can only ask to remove these.
#[derive(Default)]
pub struct Listing(Mutex<Shown>);

#[derive(Default)]
struct Shown {
    next_id: u64,
    groups: Vec<Listed>,
}

struct Listed {
    id: u64,
    rule: &'static Rule,
    paths: HashSet<PathBuf>,
}

#[derive(Serialize)]
pub struct Group {
    id: u64,
    name: &'static Text,
    note: &'static Text,
    days: u64,
    rating: Rating,
    size: u64,
    entries: Vec<EntryView>,
}

#[derive(Serialize)]
struct EntryView {
    path: String,
    size: u64,
}

#[derive(Debug, Default, PartialEq, Serialize)]
pub struct Outcome {
    moved: u64,
    /// Entries still in place, usually because a program uses them.
    left: usize,
}

fn publish(listing: &Listing, found: Vec<(&'static Rule, Vec<Found>)>) -> Vec<Group> {
    let mut shown = listing.0.lock().unwrap();
    shown.groups.clear();
    let mut groups: Vec<Group> = found
        .into_iter()
        .map(|(rule, entries)| {
            let id = shown.next_id;
            shown.next_id += 1;
            shown.groups.push(Listed {
                id,
                rule,
                paths: entries.iter().map(|e| e.path.clone()).collect(),
            });
            Group {
                id,
                name: &rule.name,
                note: &rule.note,
                days: rule.days,
                rating: rule.rating,
                size: entries.iter().map(|e| e.size).sum(),
                entries: entries
                    .into_iter()
                    .map(|e| EntryView {
                        path: e.path.to_string_lossy().into(),
                        size: e.size,
                    })
                    .collect(),
            }
        })
        .collect();
    groups.sort_by_key(|g| std::cmp::Reverse(g.size));
    groups
}

/// Looks for the files again and moves only those that were shown and still qualify.
fn remove(listing: &Listing, bases: &Bases, log: &Path, ids: &[u64], now: SystemTime) -> Outcome {
    let mut outcome = Outcome::default();
    for id in ids {
        let group = {
            let mut shown = listing.0.lock().unwrap();
            let index = shown.groups.iter().position(|g| g.id == *id);
            index.map(|i| shown.groups.remove(i))
        };
        let Some(group) = group else { continue };
        for entry in group.rule.find(bases, now) {
            if !group.paths.contains(&entry.path) {
                continue;
            }
            match bin::recycle(&entry.path) {
                Ok(()) => {
                    outcome.moved += entry.size;
                    record(log, &entry.path, entry.size);
                }
                Err(e) => {
                    eprintln!("could not recycle {}: {e}", entry.path.display());
                    outcome.left += 1;
                }
            }
        }
    }
    outcome
}

#[tauri::command]
pub async fn find_junk(app: AppHandle) -> Result<Vec<Group>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let found = find::find_all(&RULES, &Bases::from_env(), SystemTime::now());
        publish(&app.state::<Listing>(), found)
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn remove_junk(app: AppHandle, ids: Vec<u64>) -> Result<Outcome, String> {
    let log = log_path(&app)?;
    tauri::async_runtime::spawn_blocking(move || {
        let listing = app.state::<Listing>();
        remove(&listing, &Bases::from_env(), &log, &ids, SystemTime::now())
    })
    .await
    .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests;
