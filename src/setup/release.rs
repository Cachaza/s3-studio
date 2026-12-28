//! No access to USB, local profiles or GitHub credentials. Consent pins the
//! downloaded bytes in memory, even if a newer release appears during setup.
use super::board::{Images, MAX_APP, TABLE};
use anyhow::{ensure, Context, Result};
use semver::Version;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::time::Duration;

const REPO: &str = "Cachaza/esp32-s3-ds3-bridge";
// Bound the default GitHub page (30 releases, estimated 128 KiB each with notes).
const INDEX_LIMIT: usize = 30 * 128 * 1024;
const FILES: [(&str, usize); 3] = [
    ("bootloader.bin", TABLE),
    ("partition-table.bin", 0xc00),
    ("ds3bridge-studio-v1.bin", MAX_APP),
];

#[derive(Deserialize)]
struct Entry {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<Asset>,
}
#[derive(Clone, Deserialize)]
struct Asset {
    name: String,
    size: usize,
    digest: Option<String>,
}
#[derive(Clone)]
pub(super) struct Release {
    pub version: Version,
    files: [Asset; 3],
}

fn parse(tag: &str) -> Option<Version> {
    let v = Version::parse(tag.strip_prefix('v')?).ok()?;
    (v.pre.is_empty() && v.build.is_empty()).then_some(v)
}
pub(super) fn version(app: &[u8]) -> Option<Version> {
    let field = app.get(48..80)?; // esp_app_desc_t.version
    parse(std::str::from_utf8(&field[..field.iter().position(|b| *b == 0)?]).ok()?)
}

fn index(bytes: &[u8]) -> Result<Vec<Release>> {
    let mut releases = vec![];
    let mut invalid = None;
    for entry in serde_json::from_slice::<Vec<Entry>>(bytes)? {
        let Some(version) = parse(&entry.tag_name) else {
            continue;
        };
        if entry.draft
            || entry.prerelease
            || version < Version::new(0, 2, 0)
            || !entry.assets.iter().any(|a| a.name == FILES[2].0)
        {
            continue;
        }
        match compatible(entry, version) {
            Ok(r) => releases.push(r),
            Err(error) => invalid = Some(error),
        }
    }
    releases.sort_by(|a, b| b.version.cmp(&a.version));
    if releases.is_empty() {
        return Err(invalid.unwrap_or_else(|| {
            anyhow::anyhow!("No compatible DS3 firmware on GitHub. Try again later.")
        }));
    }
    Ok(releases)
}

fn compatible(entry: Entry, version: Version) -> Result<Release> {
    let mut files = vec![];
    for (name, limit) in FILES {
        let mut matching = entry.assets.iter().filter(|a| a.name == name);
        let f = matching
            .next()
            .with_context(|| format!("Missing {name} in v{version}. Retry after publication."))?;
        ensure!(matching.next().is_none(), "Ambiguous {name} in v{version}.");
        ensure!(
            (1..=limit).contains(&f.size),
            "{name} has {} bytes. Expected 1–{limit}. Check the GitHub release.",
            f.size
        );
        ensure!(
            f.digest
                .as_deref()
                .and_then(|d| d.strip_prefix("sha256:"))
                .is_some_and(|d| d.len() == 64 && d.bytes().all(|c| c.is_ascii_hexdigit())),
            "Missing SHA-256 for {name} in v{version}. Check the GitHub release."
        );
        files.push(f.clone());
    }
    Ok(Release {
        version,
        files: files
            .try_into()
            .ok()
            .context("Incomplete firmware release.")?,
    })
}

fn agent() -> ureq::Agent {
    // ring keeps the same TLS provider across all three cross-builds.
    #[allow(deprecated)]
    let tls = ureq::tls::TlsConfig::builder()
        .unversioned_rustls_crypto_provider(rustls::crypto::ring::default_provider().into())
        .build();
    ureq::Agent::config_builder()
        .tls_config(tls)
        .https_only(true)
        .user_agent(concat!("S3-Studio/", env!("CARGO_PKG_VERSION")))
        // Estimated per-request budget for a slow link and a GitHub CDN redirect.
        .timeout_global(Some(Duration::from_secs(30)))
        .build()
        .into()
}
fn get(agent: &ureq::Agent, url: &str, limit: usize) -> Result<Vec<u8>> {
    let mut response = agent.get(url).call()?;
    ensure!(response.status() == 200, "Unexpected GitHub response.");
    Ok(response
        .body_mut()
        .with_config()
        .limit(limit as u64)
        .read_to_vec()?)
}
pub(super) fn list() -> Result<Vec<Release>> {
    index(
        &get(
            &agent(),
            &format!("https://api.github.com/repos/{REPO}/releases"),
            INDEX_LIMIT,
        )
        .context("Couldn’t check GitHub. Check your connection or retry later.")?,
    )
}
impl Release {
    pub fn download(&self) -> Result<Images> {
        let client = agent();
        self.load(|url, size| get(&client, url, size))
    }
    fn load(&self, mut fetch: impl FnMut(&str, usize) -> Result<Vec<u8>>) -> Result<Images> {
        let mut file = |f: &Asset| -> Result<Vec<u8>> {
            let url = format!(
                "https://github.com/{REPO}/releases/download/v{}/{}",
                self.version, f.name
            );
            let data = fetch(&url, f.size).with_context(|| {
                format!("Couldn't download {}. Retry the GitHub check.", f.name)
            })?;
            let digest = format!("sha256:{}", super::hex::<32>(Sha256::digest(&data).into()));
            ensure!(
                data.len() == f.size && Some(&digest) == f.digest.as_ref(),
                "Size or SHA-256 mismatch for {}. No firmware written.",
                f.name
            );
            Ok(data)
        };
        let [loader, table, app] = &self.files;
        let images = Images {
            loader: file(loader)?,
            table: file(table)?,
            app: file(app)?,
        };
        images.check()?;
        ensure!(
            version(&images.app).as_ref() == Some(&self.version),
            "Firmware version differs from the selected release."
        );
        Ok(images)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    fn entry(tag: &str) -> Value {
        let assets: Vec<_> = FILES
            .iter()
            .map(|(name, _)| {
                json!({
                    "name":name, "size":1,"digest":format!("sha256:{}", "0".repeat(64)),
                    "browser_download_url":"https://example.invalid/ignore"
                })
            })
            .collect();
        json!({"tag_name":tag,"draft":false,"prerelease":false,"assets":assets})
    }
    fn parse_list(v: Value) -> Result<Vec<Release>> {
        index(&serde_json::to_vec(&v)?)
    }
    #[test]
    fn only_published_ds3_versions_in_numeric_order() {
        let mut draft = entry("v1.0.0");
        draft["draft"] = json!(true);
        let mut beta = entry("v0.9.9");
        beta["prerelease"] = json!(true);
        let mut lab = entry("v3.0.0");
        lab["assets"][2]["name"] = json!("xbox.bin");
        let choices = parse_list(json!([
            draft,
            beta,
            lab,
            entry("v0.2.0"),
            entry("v0.10.0"),
            entry("v0.1.0"),
            entry("v0.5.0-rc.1"),
            entry("v1.2.3/../lab")
        ]))
        .unwrap();
        assert_eq!(
            choices
                .iter()
                .map(|r| r.version.to_string())
                .collect::<Vec<_>>(),
            ["0.10.0", "0.2.0"]
        );
    }
    #[test]
    fn reject_ambiguous_incomplete_or_corrupt_assets() {
        let mut row = entry("v0.2.0");
        let release = parse_list(json!([row])).unwrap().pop().unwrap();
        assert!(release.load(|url,_| {
            assert_eq!(url,"https://github.com/Cachaza/esp32-s3-ds3-bridge/releases/download/v0.2.0/bootloader.bin");
            Ok(vec![0])
        }).is_err());
        for (field, bad) in [
            ("size", json!(MAX_APP + 1)),
            ("size", json!(0)),
            ("digest", Value::Null),
            ("digest", json!("sha256:abc")),
        ] {
            let mut r = row.clone();
            r["assets"][2][field] = bad;
            assert!(parse_list(json!([r])).is_err());
        }
        let first = row["assets"].as_array_mut().unwrap().remove(0);
        let choices = parse_list(json!([row, entry("v0.3.0")])).unwrap();
        assert_eq!(choices.len(), 1);
        assert_eq!(choices[0].version, Version::new(0, 3, 0));
        assert!(parse_list(json!([row])).is_err());
        row["assets"].as_array_mut().unwrap().push(first.clone());
        row["assets"].as_array_mut().unwrap().push(first);
        assert!(parse_list(json!([row])).is_err());
    }
    #[cfg(bundled_receiver)]
    #[test]
    fn real_release_bytes_must_match_the_selected_tag() {
        let image = super::super::board::fixtures();
        let data = [&image.loader, &image.table, &image.app];
        let mut r = entry(&format!("v{}", version(&image.app).unwrap()));
        for (i, file) in data.iter().enumerate() {
            r["assets"][i]["size"] = json!(file.len());
            r["assets"][i]["digest"] = json!(format!(
                "sha256:{}",
                crate::setup::hex::<32>(Sha256::digest(file).into())
            ));
        }
        let mut release = parse_list(json!([r])).unwrap().pop().unwrap();
        let fetch = |url: &str, _| {
            Ok(data[FILES
                .iter()
                .position(|(name, _)| url.ends_with(name))
                .unwrap()]
            .clone())
        };
        let pinned = release.load(fetch).unwrap();
        release.version.patch += 1;
        assert!(release.load(fetch).is_err());
        assert_eq!(pinned.app, image.app);
    }
    #[test]
    #[ignore = "explicit GitHub check, no USB access"]
    fn public_release() {
        let r = list().unwrap().remove(0);
        let images = r.download().unwrap();
        println!(
            "Verified DS3 v{} ({} app bytes)",
            r.version,
            images.app.len()
        );
        #[cfg(bundled_receiver)]
        {
            let expected = super::super::board::fixtures();
            assert_eq!(images.loader.len(), expected.loader.len());
            assert!(
                images.loader == expected.loader
                    && images.table == expected.table
                    && images.app == expected.app
            );
        }
    }
}
