//! Lab use cases. The composition root supplies the frozen numerical tables and archive.
pub mod classic;
pub mod content;
pub mod data;
pub mod equipment;
pub mod guides;
pub mod lab;
use chrono::DateTime;
use std::time::{SystemTime, UNIX_EPOCH};

/// Period boundaries use the archive's UTC+8 civil clock, never the host time zone.
pub fn archive_time(now: SystemTime) -> Option<String> {
    let secs = now.duration_since(UNIX_EPOCH).ok()?.as_secs();
    let local = i64::try_from(secs).ok()?.checked_add(8 * 3600)?;
    Some(
        DateTime::from_timestamp(local, 0)?
            .format("%Y-%m-%d %H:%M:%S")
            .to_string(),
    )
}

#[test]
fn archive_clock() {
    assert_eq!(
        archive_time(UNIX_EPOCH).as_deref(),
        Some("1970-01-01 08:00:00")
    );
}
