//! The ntfy notifications.
//!
//! A notification gives only the restic command, the host name and the type of the failure. It gives no
//! secret, no path and no restic output (SECURITY.md).

use anyhow::{Context as _, Result};
use ureq::Agent;
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

use crate::context::Context;
use crate::secrets;

/// The priorities of ntfy. serpula uses only some of them.
#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Priority {
    /// No vibration or sound. The notification is under the fold in "Other notifications".
    Min = 1,
    /// No vibration or sound. The notification shows only in the notification drawer.
    Low = 2,
    /// Short default vibration and sound.
    Default = 3,
    /// Long vibration burst, default sound with a pop-over notification.
    High = 4,
    /// Very long vibration bursts, default sound with a pop-over notification.
    Max = 5,
}

/// An HTTPS agent that uses the TLS library and the certificates of the operating system.
pub fn agent() -> Agent {
    Agent::config_builder()
        .tls_config(
            TlsConfig::builder()
                .provider(TlsProvider::NativeTls)
                .root_certs(RootCerts::PlatformVerifier)
                .build(),
        )
        .build()
        .into()
}

pub fn failure_title(ctx: &Context, subcommand: &str) -> String {
    format!("serpula: restic {subcommand} failed on {}", ctx.host_name)
}

pub fn notify(
    agent: &Agent,
    ctx: &Context,
    priority: Priority,
    title: &str,
    message: &str,
) -> Result<()> {
    let topic = secrets::ntfy_topic(ctx)?;
    agent
        .post(&format!("https://{}/{topic}", ctx.ntfy_server))
        .header("Content-Type", "text/plain; charset=utf-8")
        .header("X-Title", title)
        .header("X-Priority", (priority as u8).to_string())
        .send(message)
        .context("Cannot send the notification")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::context::test_macos;

    #[test]
    fn priority_values() {
        assert_eq!(Priority::Min as u8, 1);
        assert_eq!(Priority::Default as u8, 3);
        assert_eq!(Priority::Max as u8, 5);
    }

    #[test]
    fn title_has_only_the_command_and_the_host() {
        assert_eq!(
            failure_title(&test_macos(), "backup"),
            "serpula: restic backup failed on host"
        );
    }
}
