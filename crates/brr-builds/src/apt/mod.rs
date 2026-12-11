use brr_core::{BuildSource, Error, compare_versions};

use crate::{Available, Release, Want, fetch_capped, internal, normalize_version};

const AVAILABLE_VERSION_COUNT: usize = 30;

pub struct Repo<'a> {
    pub source: BuildSource,
    pub url: &'a str,
    pub package: &'a str,
    pub arch: &'a str,
}

struct Package {
    version: String,
    filename: String,
    sha256: String,
}

fn parse_packages(index: &str, package_name: &str) -> Vec<Package> {
    index
        .split("\n\n")
        .filter_map(|stanza| {
            let (mut name, mut version, mut filename, mut sha256) = (None, None, None, None);
            // Continuation lines start with a space and carry no key.
            for line in stanza.lines().filter(|line| !line.starts_with(' ')) {
                match line.split_once(": ") {
                    Some(("Package", value)) => name = Some(value),
                    Some(("Version", value)) => version = Some(normalize_version(value)),
                    Some(("Filename", value)) => filename = Some(value),
                    Some(("SHA256", value)) => sha256 = Some(value),
                    _ => {}
                }
            }

            if name? != package_name {
                return None;
            }

            Some(Package {
                version: version?.to_owned(),
                filename: filename?.to_owned(),
                sha256: sha256?.to_owned(),
            })
        })
        .collect()
}

// Newest first.
async fn packages(http: &reqwest::Client, repo: &Repo<'_>) -> Result<Vec<Package>, Error> {
    let url = format!(
        "{}/dists/stable/main/binary-{}/Packages",
        repo.url.trim_end_matches('/'),
        repo.arch
    );
    let body = fetch_capped(http.get(&url), &url).await?;
    let index = String::from_utf8(body).map_err(|err| internal(&format!("reading {url}"), err))?;

    let mut packages = parse_packages(&index, repo.package);
    packages.sort_by(|a, b| compare_versions(&b.version, &a.version));

    Ok(packages)
}

pub async fn resolve(
    http: &reqwest::Client,
    repo: &Repo<'_>,
    want: &Want,
) -> Result<Release, Error> {
    let source = repo.source;
    let packages = packages(http, repo).await?;
    let (package, channel) = match want {
        Want::Channel(channel) => (packages.into_iter().next(), Some(channel.clone())),
        Want::Version(wanted) => (
            packages
                .into_iter()
                .find(|package| package.version == *wanted),
            None,
        ),
    };
    let package = package.ok_or_else(|| Error::BuildMissing {
        reason: match want {
            Want::Channel(_) => format!("the {source} repository lists no stable release"),
            Want::Version(wanted) => {
                format!("the {source} repository has no version {wanted}; run brr build available")
            }
        },
    })?;

    Ok(Release {
        source,
        version: package.version,
        channel,
        url: format!("{}/{}", repo.url.trim_end_matches('/'), package.filename),
        sha256: Some(package.sha256),
    })
}

pub async fn available(http: &reqwest::Client, repo: &Repo<'_>) -> Result<Vec<Available>, Error> {
    let source = repo.source;
    let packages = packages(http, repo).await?;

    Ok(packages
        .into_iter()
        .take(AVAILABLE_VERSION_COUNT)
        .enumerate()
        .map(|(index, package)| Available {
            source,
            channel: (index == 0).then(|| "stable".to_owned()),
            version: package.version,
        })
        .collect())
}

#[cfg(test)]
mod tests;
