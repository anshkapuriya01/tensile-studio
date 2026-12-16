//! macOS Keychain, service "app.tensile.studio.api-keys" (shared with the Swift app).
//!
//! Generic passwords: account = provider or service id (e.g. "anthropic", "search.tavily"), data = UTF-8 key.
//! Unit tests of this crate use an in-memory store so they never touch (or prompt for) the real Keychain.
pub const SERVICE: &str = "app.tensile.studio.api-keys";

#[cfg(not(test))]
pub fn get(account: &str) -> Option<String> {
    let data = security_framework::passwords::get_generic_password(SERVICE, account).ok()?;
    String::from_utf8(data).ok()
}

/// Whether an entry exists, from its attributes only: the secret is not read, so macOS never asks for the password.
#[cfg(not(test))]
pub fn exists(account: &str) -> bool { exists_in_keychain(SERVICE, account) }

#[cfg_attr(test, allow(dead_code))]
fn exists_in_keychain(service: &str, account: &str) -> bool {
    use security_framework::item::{ItemClass, ItemSearchOptions};
    ItemSearchOptions::new().class(ItemClass::generic_password()).service(service).account(account).load_attributes(true)
        .search().map(|r| !r.is_empty()).unwrap_or(false)
}

/// None or "" deletes the entry. Returns true on success.
#[cfg(not(test))]
pub fn set(account: &str, value: Option<&str>) -> bool {
    let _ = security_framework::passwords::delete_generic_password(SERVICE, account);
    match value {
        None | Some("") => true,
        Some(v) => security_framework::passwords::set_generic_password(SERVICE, account, v.as_bytes()).is_ok(),
    }
}

#[cfg(test)]
static TEST_STORE: once_cell::sync::Lazy<parking_lot::Mutex<std::collections::HashMap<String, String>>> =
    once_cell::sync::Lazy::new(Default::default);

#[cfg(test)]
pub fn get(account: &str) -> Option<String> { TEST_STORE.lock().get(account).cloned() }

#[cfg(test)]
pub fn exists(account: &str) -> bool { TEST_STORE.lock().contains_key(account) }

#[cfg(test)]
pub fn set(account: &str, value: Option<&str>) -> bool {
    let mut s = TEST_STORE.lock();
    s.remove(account);
    if let Some(v) = value.filter(|v| !v.is_empty()) { s.insert(account.into(), v.into()); }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn set_get_delete() {
        assert!(set("test.account", Some("abc")));
        assert_eq!(get("test.account").as_deref(), Some("abc"));
        assert!(exists("test.account"));
        assert!(set("test.account", Some("")));
        assert_eq!(get("test.account"), None);
        assert!(!exists("test.account"));
    }

    /// Hits the real login Keychain with a throwaway account. Run with `cargo test -p tensile-core real_keychain -- --ignored`.
    #[test]
    #[ignore]
    fn real_keychain_round_trip() {
        use security_framework::passwords::*;
        let acct = "tensile-rs-selftest";
        let _ = delete_generic_password(SERVICE, acct);
        set_generic_password(SERVICE, acct, b"value-1").unwrap();
        set_generic_password(SERVICE, acct, b"value-2").unwrap();
        assert_eq!(get_generic_password(SERVICE, acct).unwrap(), b"value-2");
        assert!(super::exists_in_keychain(SERVICE, acct));
        delete_generic_password(SERVICE, acct).unwrap();
        assert!(get_generic_password(SERVICE, acct).is_err());
        assert!(!super::exists_in_keychain(SERVICE, acct));
    }
}
