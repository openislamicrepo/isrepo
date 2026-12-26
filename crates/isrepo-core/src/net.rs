use std::time::Duration;

use ureq::tls::{RootCerts, TlsConfig};
use ureq::Agent;

use crate::{Error, Result};

const LIMIT: u64 = 200 * 1024 * 1024;

pub(crate) fn download(url: &str) -> Result<Vec<u8>> {
    let agent: Agent = Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(20)))
        .timeout_global(Some(Duration::from_secs(600)))
        .user_agent(concat!("isrepo/", env!("CARGO_PKG_VERSION")))
        .tls_config(TlsConfig::builder().root_certs(RootCerts::PlatformVerifier).build())
        .build()
        .into();
    let fail = |e: ureq::Error| Error::Network(format!("could not download {url}: {e}"));
    let mut response = agent.get(url).call().map_err(fail)?;
    response.body_mut().with_config().limit(LIMIT).read_to_vec().map_err(fail)
}
