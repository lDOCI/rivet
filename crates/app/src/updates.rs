//! Only probe the universal update. Older ARM-only archives are unsafe for AD5X.
use serde_json::Value;

pub fn asset(arch: &str) -> Option<&'static str> {
    match arch {
        "arm" | "mips" => Some("rivet-ff.zip"),
        _ => None,
    }
}
fn request(manifest: &Value, updater: &Value, arch: &str) -> Option<String> {
    let expected = asset(arch)?;
    if !matches!(
        manifest["asset_name"].as_str(),
        Some("rivet-ff.zip" | "rivet-ad5m.zip")
    ) || !manifest["project_owner"]
        .as_str()?
        .eq_ignore_ascii_case("lDOCI")
        || manifest["project_name"].as_str() != Some("rivet")
        || updater["is_valid"].as_bool() == Some(false)
        || updater["warnings"]
            .as_array()
            .is_some_and(|w| !w.is_empty())
    {
        return None;
    }
    if arch == "mips" && manifest["target"].as_str() != Some("universal") {
        return None;
    }
    if updater["owner"]
        .as_str()
        .is_some_and(|s| !s.eq_ignore_ascii_case("lDOCI"))
        || updater["repo_name"].as_str().is_some_and(|s| s != "rivet")
    {
        return None;
    }
    let tag = updater["remote_version"].as_str()?;
    if tag.is_empty()
        || tag.len() > 80
        || !tag
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
    {
        return None;
    }
    Some(format!(
        "https://github.com/lDOCI/rivet/releases/download/{tag}/{expected}"
    ))
}
fn compatible(
    manifest: &Value,
    updater: &Value,
    arch: &str,
    exists: impl FnOnce(&str) -> bool,
) -> bool {
    request(manifest, updater, arch).is_some_and(|url| exists(&url))
}
pub async fn available(updater: &Value) -> bool {
    let manifest = std::env::current_exe()
        .ok()
        .and_then(|p| std::fs::read(p.parent()?.join("release_info.json")).ok())
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
        .unwrap_or_default();
    let updater = updater.clone();
    tokio::task::spawn_blocking(move || {
        compatible(&manifest, &updater, std::env::consts::ARCH, |url| {
            std::process::Command::new("curl")
                .args([
                    "--fail",
                    "--silent",
                    "--location",
                    "--head",
                    "--connect-timeout",
                    "3",
                    "--max-time",
                    "8",
                    url,
                ])
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status()
                .is_ok_and(|s| s.success())
        })
    })
    .await
    .unwrap_or(false)
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn mips_update_enables_itself_when_the_matching_asset_appears() {
        let manifest = json!({"project_owner":"lDOCI","project_name":"rivet","asset_name":"rivet-ff.zip","target":"universal"});
        let updater = json!({"is_valid":true,"remote_version":"v0.1.23-alpha","owner":"lDOCI","repo_name":"rivet"});
        assert!(!compatible(&manifest, &updater, "mips", |_| false));
        assert!(compatible(&manifest, &updater, "mips", |url| url
            .ends_with("/v0.1.23-alpha/rivet-ff.zip")));
        assert!(compatible(&manifest, &updater, "arm", |_| true));
        let arm =
            json!({"project_owner":"lDOCI","project_name":"rivet","asset_name":"rivet-ff.zip"});
        assert!(compatible(&arm, &updater, "arm", |_| true));
        assert!(!compatible(&arm, &updater, "mips", |_| panic!(
            "must not probe the ARM asset for MIPS"
        )));
    }
    #[test]
    fn old_manifest_moves_to_the_universal_name() {
        let old =
            json!({"project_owner":"lDOCI","project_name":"rivet","asset_name":"rivet-ad5m.zip"});
        let next = json!({"remote_version":"v0.1.23-alpha"});
        assert!(compatible(&old, &next, "arm", |url| url.ends_with("/rivet-ff.zip")));
        assert!(!compatible(&old, &next, "mips", |_| true));
        assert!(!compatible(&old, &next, "x86_64", |_| true));
    }
    #[test]
    fn invalid_or_unknown_updaters_never_fall_back_to_another_archive() {
        let manifest = json!({"project_owner":"lDOCI","project_name":"rivet","asset_name":"rivet-ff.zip","target":"universal"});
        for updater in [
            json!({"is_valid":false,"remote_version":"v9"}),
            json!({"remote_version":"../../other"}),
            json!({"remote_version":"v9","warnings":["invalid"]}),
        ] {
            assert!(!compatible(&manifest, &updater, "mips", |_| panic!(
                "invalid update"
            )));
        }
        assert!(!compatible(
            &Value::Null,
            &json!({"remote_version":"v9"}),
            "mips",
            |_| true
        ));
    }
}
