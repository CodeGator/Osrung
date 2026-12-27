//! What every request Osrung makes has in common: Windows' own TLS and trusted certificates,
//! a name for what is asking (GitHub refuses a request that has none), and answers that are not
//! errors just because their status is, so that each caller can say what a status means.

use ureq::config::ConfigBuilder;
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
use ureq::typestate::AgentScope;

/// The settings that each use of the network adds its own to.
pub fn builder() -> ConfigBuilder<AgentScope> {
    ureq::Agent::config_builder()
        .tls_config(tls())
        .user_agent("Osrung")
        .http_status_as_error(false)
}

fn tls() -> TlsConfig {
    TlsConfig::builder()
        .provider(TlsProvider::NativeTls)
        .root_certs(RootCerts::PlatformVerifier)
        .build()
}
