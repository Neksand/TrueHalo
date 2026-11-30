//! Credential storage.
//!
//! Both backends expose the same small API, so the command layer never needs to
//! know which operating system it is running on.

pub const SERVICE_NAME: &str = "com.truehalo.desktop";

pub fn account_for(provider: &str) -> String {
    format!("provider:{}", provider.to_lowercase())
}

/// Windows and Linux both use the `keyring` crate, so their error type and
/// repair routine are shared instead of copied into each backend.
#[cfg(any(windows, target_os = "linux"))]
pub mod common {
    use super::keychain;
    use std::fmt;

    #[derive(Debug)]
    pub enum KeychainError {
        Store(String),
        NotFound,
    }

    impl fmt::Display for KeychainError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                KeychainError::Store(e) => write!(f, "Credential store error: {}", e),
                KeychainError::NotFound => {
                    write!(f, "Credential not found in the credential store")
                }
            }
        }
    }

    impl std::error::Error for KeychainError {}

    /// Rewrite every stored credential so it lives in the working store.
    pub fn repair_credentials(providers: &[&str]) -> Vec<(String, bool)> {
        providers
            .iter()
            .map(|provider| {
                let ok = match keychain::get_credential(provider) {
                    Ok(secret) => keychain::save_credential(provider, &secret).is_ok(),
                    Err(KeychainError::NotFound) => true,
                    Err(_) => false,
                };
                ((*provider).to_string(), ok)
            })
            .collect()
    }
}

#[cfg(target_os = "macos")]
pub mod keychain;

#[cfg(windows)]
#[path = "windows_store.rs"]
pub mod keychain;

#[cfg(target_os = "linux")]
#[path = "linux_store.rs"]
pub mod keychain;
