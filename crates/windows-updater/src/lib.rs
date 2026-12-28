//! Minimal legacy restart support is always available. The untrusted updater
//! candidate is opt-in at compile time and remains blocked at runtime.

#[cfg(target_os = "windows")]
use std::io::{self, BufRead, Read, Write};
#[cfg(target_os = "windows")]
use std::sync::mpsc;
#[cfg(target_os = "windows")]
use std::time::Duration;

#[cfg(target_os = "windows")]
const RELAUNCH_TIMEOUT: Duration = Duration::from_secs(15);

#[cfg(feature = "windows-update-candidate")]
mod candidate;
#[cfg(feature = "windows-update-candidate")]
pub use candidate::{InstalledUpdater, PreviousUpdateResult, take_previous_update_result};

#[cfg(any(target_os = "windows", test))]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum RelaunchStatus {
    Ready,
    Present,
    Visible,
}

#[cfg(any(target_os = "windows", test))]
impl RelaunchStatus {
    fn line(self) -> &'static str {
        match self {
            Self::Ready => "READY",
            Self::Present => "PRESENT",
            Self::Visible => "VISIBLE",
        }
    }

    fn parse(line: &str) -> Option<Self> {
        Some(match line.trim_end_matches(['\r', '\n']) {
            "READY" => Self::Ready,
            "PRESENT" => Self::Present,
            "VISIBLE" => Self::Visible,
            _ => return None,
        })
    }
}

/// Completes the restart handshake expected by the released updater helper.
/// The legacy helper receives its final acknowledgement before normal startup
/// so it cannot terminate a slow first launch while users migrate to NSIS-owned
/// updates.
#[cfg(target_os = "windows")]
pub fn wait_for_updated_restart() -> Result<(), String> {
    io::stdout()
        .write_all(format!("{}\n", RelaunchStatus::Ready.line()).as_bytes())
        .and_then(|()| io::stdout().flush())
        .map_err(|error| format!("could not report Rufin restart readiness: {error}"))?;
    let (sender, receiver) = mpsc::channel();
    let _reader = std::thread::spawn(move || {
        let mut line = String::new();
        let result = io::stdin()
            .lock()
            .take(64)
            .read_line(&mut line)
            .map(|_| line);
        let _ = sender.send(result);
    });
    let permission = receiver
        .recv_timeout(RELAUNCH_TIMEOUT)
        .map_err(|_| "the update helper did not grant window presentation".to_owned())?
        .map_err(|error| format!("could not read the update helper response: {error}"))?;
    if RelaunchStatus::parse(&permission) != Some(RelaunchStatus::Present) {
        return Err("the update helper sent an invalid presentation response".to_owned());
    }
    io::stdout()
        .write_all(format!("{}\n", RelaunchStatus::Visible.line()).as_bytes())
        .and_then(|()| io::stdout().flush())
        .map_err(|error| format!("could not complete the legacy update restart: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relaunch_protocol_accepts_only_owned_status_messages() {
        assert_eq!(RelaunchStatus::Ready.line(), "READY");
        assert_eq!(RelaunchStatus::Present.line(), "PRESENT");
        assert_eq!(RelaunchStatus::Visible.line(), "VISIBLE");
        assert_eq!(
            RelaunchStatus::parse("READY\r\n"),
            Some(RelaunchStatus::Ready)
        );
        assert_eq!(
            RelaunchStatus::parse("PRESENT\n"),
            Some(RelaunchStatus::Present)
        );
        assert_eq!(
            RelaunchStatus::parse("VISIBLE"),
            Some(RelaunchStatus::Visible)
        );
        assert_eq!(RelaunchStatus::parse("ready"), None);
        assert_eq!(RelaunchStatus::parse("VISIBLE extra"), None);
    }
}
