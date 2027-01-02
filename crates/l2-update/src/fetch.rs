//! HTTPS for GitHub releases and the community catalogue. Plain HTTP is for local updater tests.

use crate::feed::Asset;
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

pub enum Fault {
    Cancelled,
    /// Offline, refused, cut off, or no room on the disk.
    Failed(String),
    /// Every byte came and they are not the ones GitHub lists.
    NotGenuine,
}

impl std::fmt::Display for Fault {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Fault::Cancelled => write!(f, "cancelled"),
            Fault::Failed(why) => write!(f, "{why}"),
            Fault::NotGenuine => write!(f, "the download is not the file GitHub lists"),
        }
    }
}

// Deprecated only for lacking post-quantum key exchange; `aws-lc-rs` would add a C build.
#[allow(deprecated)]
fn tls() -> TlsConfig {
    TlsConfig::builder()
        .provider(TlsProvider::Rustls)
        .root_certs(RootCerts::PlatformVerifier)
        .unversioned_rustls_crypto_provider(Arc::new(rustls::crypto::ring::default_provider()))
        .build()
}

/// Read a small HTTPS resource from the exact URL supplied by the game.
/// Unlike GitHub release assets, catalogue resources must never redirect.
pub fn get_bounded(url: &str, limit: usize) -> Option<Vec<u8>> {
    let config = ureq::Agent::config_builder()
        .https_only(true)
        .tls_config(tls())
        .user_agent("open-lords2")
        .max_redirects(0)
        .timeout_global(Some(Duration::from_secs(12)))
        .timeout_connect(Some(Duration::from_secs(5)))
        .build();
    let mut response = config.new_agent().get(url).call().ok()?;
    if response.status() != 200 {
        return None;
    }
    response.body_mut().with_config().limit(limit as u64).read_to_vec().ok()
}

pub fn agent(plain: bool) -> ureq::Agent {
    ureq::Agent::config_builder()
        .https_only(!plain)
        .tls_config(tls())
        .user_agent("open-lords2")
        .timeout_connect(Some(Duration::from_secs(10)))
        // A dead connection delays *Cancel* this long at most: it is checked between reads.
        .timeout_per_read(Some(Duration::from_secs(15)))
        .timeout_recv_response(Some(Duration::from_secs(20)))
        .build()
        .into()
}

const LARGEST_ANSWER: u64 = 4 << 20;

pub fn text(agent: &ureq::Agent, url: &str) -> Result<String, Fault> {
    let failed = |e: ureq::Error| Fault::Failed(e.to_string());
    let mut r = agent.get(url).header("Accept", "application/vnd.github+json").call().map_err(failed)?;
    r.body_mut().with_config().limit(LARGEST_ANSWER).read_to_string().map_err(failed)
}

/// Writes `asset` to `to` and checks its length and SHA-256. On any fault the file is removed.
/// `step` hears the bytes so far and says whether to go on.
pub fn file(agent: &ureq::Agent, asset: &Asset, to: &Path, step: &mut dyn FnMut(u64) -> bool) -> Result<(), Fault> {
    let done = download(agent, asset, to, step);
    if done.is_err() {
        let _ = std::fs::remove_file(to);
    }
    done
}

fn download(agent: &ureq::Agent, asset: &Asset, to: &Path, step: &mut dyn FnMut(u64) -> bool) -> Result<(), Fault> {
    let disk = |e: std::io::Error| Fault::Failed(e.to_string());
    let stall = Some(Duration::from_secs(30 + asset.size / 10_000));
    let r = agent.get(&asset.url).config().timeout_recv_body(stall).build().call();
    let mut body = r.map_err(|e| Fault::Failed(e.to_string()))?.into_body().into_reader();
    let mut out = File::create(to).map_err(disk)?;
    let (mut hash, mut got, mut buf) = (Sha256::new(), 0u64, vec![0u8; 64 << 10]);
    loop {
        if !step(got) {
            return Err(Fault::Cancelled);
        }
        let n = body.read(&mut buf).map_err(disk)?;
        if n == 0 {
            break;
        }
        got += n as u64;
        if got > asset.size {
            return Err(Fault::NotGenuine);
        }
        hash.update(&buf[..n]);
        out.write_all(&buf[..n]).map_err(disk)?;
    }
    if got < asset.size {
        return Err(Fault::Failed(format!("{got} of {} bytes came", asset.size)));
    }
    if hash.finalize()[..] != asset.sha256 {
        return Err(Fault::NotGenuine);
    }
    out.sync_all().map_err(disk)
}
