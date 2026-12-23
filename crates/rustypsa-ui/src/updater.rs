/// Strictly compares semver strings `(major, minor, patch)`, ignoring leading `'v'`
/// and optional pre-release suffixes. Returns `true` ONLY when `latest > current`.
/// Prevents older GitHub releases (e.g., `v1.5.2`) from ever showing as an update to `v1.6.1`.
pub fn is_version_newer(latest: &str, current: &str) -> bool {
    let parse = |s: &str| -> Option<(u64, u64, u64)> {
        let core = s.trim().trim_start_matches('v').trim_start_matches('V');
        let core = core.split(['-', '+']).next()?;
        let mut it = core.split('.');
        let maj = it.next()?.parse::<u64>().ok()?;
        let min = it.next().unwrap_or("0").parse::<u64>().ok()?;
        let pat = it.next().unwrap_or("0").parse::<u64>().ok()?;
        Some((maj, min, pat))
    };
    match (parse(latest), parse(current)) {
        (Some(l), Some(c)) => l > c,
        _ => false,
    }
}

pub fn parse_github_release_json(json_text: &str) -> Option<(String, Option<String>)> {
    let val: serde_json::Value = serde_json::from_str(json_text).ok()?;
    let tag = val.get("tag_name")?.as_str()?.trim().to_string();
    if tag.is_empty() {
        return None;
    }
    let want_substr = if cfg!(target_os = "windows") && cfg!(target_arch = "aarch64") {
        "windows-arm64-Setup"
    } else if cfg!(target_os = "windows") {
        "windows-x86_64-Setup"
    } else if cfg!(target_os = "macos") && cfg!(target_arch = "aarch64") {
        "macos-arm64"
    } else if cfg!(target_os = "macos") {
        "macos-x86_64"
    } else if cfg!(target_arch = "aarch64") {
        "linux-arm64"
    } else {
        "linux-x86_64"
    };
    let want_ext = if cfg!(target_os = "windows") {
        ".exe"
    } else if cfg!(target_os = "macos") {
        ".dmg"
    } else {
        ".tar.gz"
    };
    let asset_url = val
        .get("assets")
        .and_then(|a| a.as_array())
        .and_then(|arr| {
            arr.iter().find_map(|item| {
                let name = item.get("name")?.as_str()?;
                if name.contains(want_substr) && name.ends_with(want_ext) {
                    item.get("browser_download_url")?.as_str().map(String::from)
                } else {
                    None
                }
            })
        });
    Some((tag, asset_url))
}

pub fn parse_expected_sha256(sums_text: &str, asset_name: &str) -> Option<String> {
    for line in sums_text.lines() {
        let mut parts = line.split_whitespace();
        let (Some(hash), Some(file)) = (parts.next(), parts.next()) else { continue };
        let clean_file = file.trim_start_matches('*');
        if clean_file.eq_ignore_ascii_case(asset_name) && hash.len() == 64 && hash.chars().all(|c| c.is_ascii_hexdigit()) {
            return Some(hash.to_ascii_uppercase());
        }
    }
    None
}

pub fn verify_sha256_match(actual_hex: &str, expected_hex: &str) -> bool {
    let a = actual_hex.trim();
    let e = expected_hex.trim();
    a.len() == 64 && e.len() == 64 && a.eq_ignore_ascii_case(e)
}

#[cfg(test)]
mod update_verify_tests {
    use super::*;

    #[test]
    fn updater_refuses_altered_or_missing_sha256() {
        let good = "a3f5c8e1d2b4f6a7c9e0b1d2f3a4c5e6b7d8f9a0c1e2b3d4f5a6c7e8b9d0f1a2";
        let altered = "b3f5c8e1d2b4f6a7c9e0b1d2f3a4c5e6b7d8f9a0c1e2b3d4f5a6c7e8b9d0f1a2";
        let sums = format!("{good}  RustyPSA-windows-x86_64-Setup-v1.5.2.exe\n");
        let parsed = parse_expected_sha256(&sums, "RustyPSA-windows-x86_64-Setup-v1.5.2.exe").unwrap();
        assert!(verify_sha256_match(good, &parsed));
        assert!(!verify_sha256_match(altered, &parsed), "Altered installer hash must be refused");
        assert!(parse_expected_sha256(&sums, "other.exe").is_none());
    }

    #[test]
    fn updater_parses_github_release_json_properly() {
        let sample = r#"{
            "tag_name": "v1.6.0",
            "assets": [
                {"name": "RustyPSA-macos-x86_64-v1.6.0.dmg", "browser_download_url": "https://example.com/x64.dmg"},
                {"name": "RustyPSA-macos-arm64-v1.6.0.dmg", "browser_download_url": "https://example.com/arm64.dmg"},
                {"name": "RustyPSA-windows-x86_64-Setup-v1.6.0.exe", "browser_download_url": "https://example.com/win.exe"}
            ]
        }"#;
        let (tag, url) = parse_github_release_json(sample).expect("parse release json");
        assert_eq!(tag, "v1.6.0", "Must parse exact tag_name, not ','!");
        if cfg!(target_os = "macos") || cfg!(target_os = "windows") {
            assert!(url.is_some(), "Must pick platform-matching installer asset");
        }
    }

    #[test]
    fn updater_never_offers_older_or_equal_version() {
        assert!(!is_version_newer("v1.5.2", "1.6.1"), "Older release must NOT show as update");
        assert!(!is_version_newer("v1.6.1", "1.6.1"), "Equal release must show up to date");
        assert!(is_version_newer("v1.6.2", "1.6.1"), "Newer patch must trigger update");
        assert!(is_version_newer("v1.10.0", "1.9.0"), "Numeric minor compare must handle 10 > 9");
        assert!(is_version_newer("v2.0.0", "1.99.99"), "Major bump must trigger update");
        assert!(!is_version_newer(",", "1.6.1"), "Malformed tag must never trigger update");
    }
}
