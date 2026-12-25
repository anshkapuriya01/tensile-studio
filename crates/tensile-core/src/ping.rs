//! Install count: tells Tensile Cloud that this copy exists, so its maker knows how many are in use. It sends a random
//! id made for this copy, the app version and the OS, and nothing else. Settings > Updates turns it off.
use std::path::Path;
use std::time::Duration;

/// The id kept in `file`, made on first use (and remade if the file holds something else).
fn install_id(file: &Path) -> std::io::Result<String> {
    if let Some(id) = std::fs::read_to_string(file).ok().and_then(|t| uuid::Uuid::parse_str(t.trim()).ok()) {
        return Ok(id.to_string());
    }
    let id = uuid::Uuid::new_v4().to_string();
    std::fs::write(file, &id)?;
    Ok(id)
}

/// Best effort: offline or a server problem is ignored, and the next check tries again.
pub async fn send() {
    // Without a saved id every launch would count as a new install, so nothing is sent then.
    let Ok(id) = install_id(&crate::paths::app_support().join("install-id")) else { return };
    let body = serde_json::json!({ "id": id, "version": crate::updates::current_version(), "os": std::env::consts::OS });
    let Ok(client) = reqwest::Client::builder().timeout(Duration::from_secs(15)).build() else { return };
    let _ = client.post(format!("{}/api/ping", crate::cloud::base_url())).json(&body).send().await;
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_install_id_is_made_once_and_repairs_itself() {
        let file = crate::paths::testenv::tmp("ping").join("install-id");
        let id = super::install_id(&file).unwrap();
        assert_eq!(super::install_id(&file).unwrap(), id);
        std::fs::write(&file, "junk").unwrap();
        let again = super::install_id(&file).unwrap();
        assert_ne!(again, id);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), again);
    }
}
