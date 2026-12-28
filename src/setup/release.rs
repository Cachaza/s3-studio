//! No access to USB, local profiles or GitHub credentials. Consent pins the
//! downloaded bytes in memory, even if a newer release appears during setup.
use super::board::{Images, MAX_APP, TABLE};
use anyhow::{bail, ensure, Context, Result};
use semver::Version;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::time::Duration;

const REPO: &str = "Cachaza/esp32-s3-ds3-bridge";
// GitHub's maximum page, so frequent betas don't hide earlier stable versions.
const PAGE: usize = 100;
// Estimated 128 KiB per release with notes.
const INDEX_LIMIT: usize = PAGE * 128 * 1024;
const FILES: [(&str, usize); 3] = [
    ("bootloader.bin", TABLE),
    ("partition-table.bin", 0xc00),
    ("ds3bridge-studio-v1.bin", MAX_APP),
];

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) enum Channel {
    #[default]
    Stable,
    Beta,
}
/// Releases of one channel, newest first. An empty Beta list is a normal state.
pub(super) struct Listing {
    pub releases: Vec<Release>,
    /// Why a newer release than the first one can't be offered.
    pub skipped: Option<String>,
}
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
    // Other suffixes, such as git describe output, have no release order.
    let known = v.pre.is_empty()
        || v.pre.split_once('.').is_some_and(|(kind, n)| {
            ["alpha", "beta", "rc"].contains(&kind) && n.parse::<u32>().is_ok()
        });
    (known && v.build.is_empty()).then_some(v)
}
pub(super) fn version(app: &[u8]) -> Option<Version> {
    let field = app.get(48..80)?; // esp_app_desc_t.version
    parse(std::str::from_utf8(&field[..field.iter().position(|b| *b == 0)?]).ok()?)
}

fn index(bytes: &[u8], channel: Channel) -> Result<Listing> {
    let mut releases = vec![];
    let mut invalid: Option<(Version, anyhow::Error)> = None;
    for entry in serde_json::from_slice::<Vec<Entry>>(bytes)? {
        let Some(version) = parse(&entry.tag_name) else {
            continue;
        };
        // Either GitHub's flag or the tag marks a prerelease. Never call it stable.
        let found = if entry.prerelease || !version.pre.is_empty() {
            Channel::Beta
        } else {
            Channel::Stable
        };
        if entry.draft
            || found != channel
            || version < Version::new(0, 2, 0)
            || !entry.assets.iter().any(|a| a.name == FILES[2].0)
        {
            continue;
        }
        match compatible(entry, version.clone()) {
            Ok(r) => releases.push(r),
            Err(error) if invalid.as_ref().is_none_or(|(v, _)| *v < version) => {
                invalid = Some((version, error))
            }
            Err(_) => (),
        }
    }
    releases.sort_by(|a, b| b.version.cmp(&a.version));
    let Some(latest) = releases.first() else {
        return match (invalid, channel) {
            (Some((_, error)), _) => Err(error),
            (None, Channel::Stable) => {
                bail!("No compatible DS3 firmware on GitHub. Try again later.")
            }
            (None, Channel::Beta) => Ok(Listing {
                releases,
                skipped: None,
            }),
        };
    };
    let skipped = invalid
        .filter(|(v, _)| *v > latest.version)
        .map(|(v, error)| format!("v{v} can’t be installed. {error}"));
    Ok(Listing { releases, skipped })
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
pub(super) fn list(channel: Channel) -> Result<Listing> {
    index(
        &get(
            &agent(),
            &format!("https://api.github.com/repos/{REPO}/releases?per_page={PAGE}"),
            INDEX_LIMIT,
        )
        .context("Couldn’t check GitHub. Check your connection or retry later.")?,
        channel,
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
            rollback: false,
        };
        images.check()?;
        ensure!(
            version(&images.app).as_ref() == Some(&self.version),
            "Firmware version differs from the selected release."
        );
        Ok(images)
    }
}

/// Listing for panel tests from space-separated tags.
#[cfg(test)]
pub(super) fn fixture(tags: &str, channel: Channel) -> Result<Listing> {
    let rows: Vec<_> = tags.split(' ').map(tests::entry).collect();
    index(&serde_json::to_vec(&rows)?, channel)
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    pub(super) fn entry(tag: &str) -> Value {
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
        Ok(index(&serde_json::to_vec(&v)?, Channel::Stable)?.releases)
    }
    fn betas(v: Value) -> Result<Listing> {
        index(&serde_json::to_vec(&v)?, Channel::Beta)
    }
    fn versions(list: &[Release]) -> Vec<String> {
        list.iter().map(|r| r.version.to_string()).collect()
    }
    #[test]
    fn beta_channel_lists_only_prereleases() {
        let mut flagged = entry("v0.4.0");
        flagged["prerelease"] = json!(true);
        let mut draft = entry("v0.9.0-beta.1");
        draft["draft"] = json!(true);
        let rows = json!([
            flagged,
            draft,
            entry("v0.3.0"),
            entry("v0.3.0-beta.2"),
            entry("v0.3.0-beta.10"),
            entry("v0.3.0-rc.1"),
            entry("v0.3.0-4-gabc123"),
            entry("v0.3.0-beta.1+lab"),
            entry("v0.3.0-beta.1/../lab")
        ]);
        let list = betas(rows.clone()).unwrap();
        assert_eq!(
            versions(&list.releases),
            ["0.4.0", "0.3.0-rc.1", "0.3.0-beta.10", "0.3.0-beta.2"]
        );
        assert_eq!(versions(&parse_list(rows).unwrap()), ["0.3.0"]);
        let _ = list.releases[2].load(|url, _| {
            assert_eq!(url,"https://github.com/Cachaza/esp32-s3-ds3-bridge/releases/download/v0.3.0-beta.10/bootloader.bin");
            Ok(vec![0])
        });
    }
    #[test]
    fn missing_channel_never_falls_back() {
        let none = betas(json!([entry("v0.3.0")])).unwrap();
        assert!(none.releases.is_empty() && none.skipped.is_none());
        assert!(parse_list(json!([entry("v0.3.0-beta.1")])).is_err());
        // A broken beta is an error, not an empty channel.
        let mut broken = entry("v0.4.0-beta.1");
        broken["assets"][0]["digest"] = Value::Null;
        assert!(betas(json!([broken, entry("v0.3.0")])).is_err());
        // Offering an older beta instead says why.
        let list = betas(json!([broken, entry("v0.3.0-beta.1")])).unwrap();
        assert_eq!(versions(&list.releases), ["0.3.0-beta.1"]);
        assert!(list.skipped.unwrap().contains("v0.4.0-beta.1"));
        let list = betas(json!([broken, entry("v0.4.0-beta.2")])).unwrap();
        assert!(list.skipped.is_none());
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
        let r = list(Channel::Stable).unwrap().releases.remove(0);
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
