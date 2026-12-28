use serde::Serialize;
use sysinfo::Disks;

#[derive(Debug, Serialize)]
pub struct DiskInfo {
    mount: String,
    name: String,
    total: u64,
    free: u64,
    removable: bool,
}

/// Drives with a known size, one entry per mount point.
fn read_disks() -> Result<Vec<DiskInfo>, String> {
    let mut disks: Vec<DiskInfo> = Disks::new_with_refreshed_list()
        .map_err(|e| e.to_string())?
        .iter()
        .filter(|d| d.total_space() > 0)
        .map(|d| DiskInfo {
            mount: d.mount_point().to_string_lossy().into_owned(),
            name: d.name().to_string_lossy().into_owned(),
            total: d.total_space(),
            free: d.available_space(),
            removable: d.is_removable(),
        })
        .collect();
    disks.sort_by(|a, b| a.mount.cmp(&b.mount));
    disks.dedup_by(|a, b| a.mount == b.mount);
    Ok(disks)
}

// Async so that a slow network or sleeping drive does not freeze the window.
#[tauri::command(async)]
pub fn list_disks() -> Result<Vec<DiskInfo>, String> {
    read_disks()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disks_are_consistent_and_unique() {
        let disks = read_disks().unwrap();
        for d in &disks {
            assert!(d.total > 0);
            assert!(d.free <= d.total, "{d:?}");
            assert!(!d.mount.is_empty());
        }
        for pair in disks.windows(2) {
            assert!(pair[0].mount < pair[1].mount);
        }
    }
}
