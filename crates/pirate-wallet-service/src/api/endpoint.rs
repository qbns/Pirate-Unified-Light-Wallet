use super::*;
use pirate_sync_lightd::client::{LightClientConfig, RetryConfig, TlsConfig, TransportMode};
use std::collections::HashMap;
use std::net::IpAddr;
use std::time::Duration;

const IP_TLS_SERVER_NAME: &str = "lightd1.piratechain.com";
const CUSTOM_ENDPOINT_LABEL: &str = "Custom";
const OFFICIAL_ENDPOINT_LABEL: &str = "Pirate Chain Mainnet";

/// Default lightwalletd endpoint (known-working mainnet)
pub const DEFAULT_LIGHTD_HOST: &str = "64.23.167.130";
pub const DEFAULT_LIGHTD_PORT: u16 = 9067;
pub const DEFAULT_LIGHTD_USE_TLS: bool = false;
pub const DEFAULT_LIGHTD_SPKI_PIN: &str = "";

pub const DEFAULT_TESTNET_LIGHTD_HOST: &str = "127.0.0.1";
pub const DEFAULT_TESTNET_LIGHTD_PORT: u16 = 8067;
pub const DEFAULT_TESTNET_LIGHTD_USE_TLS: bool = false;

pub const DEFAULT_REGTEST_LIGHTD_HOST: &str = "127.0.0.1";
pub const DEFAULT_REGTEST_LIGHTD_PORT: u16 = 9067;
pub const DEFAULT_REGTEST_LIGHTD_USE_TLS: bool = false;

/// Read a host from an environment variable, falling back to `default` when the
/// variable is unset or empty.
///
/// Pirate Chain has no canonical public testnet/regtest lightwalletd node, so the
/// built-in defaults point at localhost and can be overridden at runtime (without
/// recompiling) via `PIRATE_TESTNET_LIGHTD_HOST` / `PIRATE_REGTEST_LIGHTD_HOST`.
fn env_host(var: &str, default: &str) -> String {
    std::env::var(var)
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| default.to_string())
}

/// Read a port from an environment variable, falling back to `default` when the
/// variable is unset or not a valid `u16` (e.g. `PIRATE_TESTNET_LIGHTD_PORT`).
fn env_port(var: &str, default: u16) -> u16 {
    std::env::var(var)
        .ok()
        .and_then(|v| v.trim().parse::<u16>().ok())
        .unwrap_or(default)
}

lazy_static::lazy_static! {
    /// Persisted endpoint per wallet (in production, stored encrypted)
    static ref LIGHTD_ENDPOINTS: Arc<RwLock<HashMap<WalletId, LightdEndpoint>>> =
        Arc::new(RwLock::new(HashMap::new()));
}

/// Lightwalletd endpoint configuration
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct LightdEndpoint {
    /// Server host
    pub host: String,
    /// Server port
    pub port: u16,
    /// Whether TLS is enabled
    pub use_tls: bool,
    /// Optional TLS certificate pin (SPKI hash, base64)
    pub tls_pin: Option<String>,
    /// User label
    pub label: Option<String>,
}

impl Default for LightdEndpoint {
    fn default() -> Self {
        Self {
            host: DEFAULT_LIGHTD_HOST.to_string(),
            port: DEFAULT_LIGHTD_PORT,
            use_tls: DEFAULT_LIGHTD_USE_TLS,
            tls_pin: if DEFAULT_LIGHTD_USE_TLS {
                match DEFAULT_LIGHTD_SPKI_PIN {
                    "" => None,
                    pin => Some(pin.to_string()),
                }
            } else {
                None
            },
            label: Some(OFFICIAL_ENDPOINT_LABEL.to_string()),
        }
    }
}

impl LightdEndpoint {
    pub fn for_network(network_type: Option<&str>) -> Self {
        match network_type {
            Some("testnet") => Self {
                host: env_host("PIRATE_TESTNET_LIGHTD_HOST", DEFAULT_TESTNET_LIGHTD_HOST),
                port: env_port("PIRATE_TESTNET_LIGHTD_PORT", DEFAULT_TESTNET_LIGHTD_PORT),
                use_tls: DEFAULT_TESTNET_LIGHTD_USE_TLS,
                tls_pin: None,
                label: Some("Pirate Chain Testnet".to_string()),
            },
            Some("regtest") => Self {
                host: env_host("PIRATE_REGTEST_LIGHTD_HOST", DEFAULT_REGTEST_LIGHTD_HOST),
                port: env_port("PIRATE_REGTEST_LIGHTD_PORT", DEFAULT_REGTEST_LIGHTD_PORT),
                use_tls: DEFAULT_REGTEST_LIGHTD_USE_TLS,
                tls_pin: None,
                label: Some("Pirate Chain Regtest".to_string()),
            },
            _ => Self::default(),
        }
    }

    /// Full URL for gRPC connection
    pub fn url(&self) -> String {
        let scheme = if self.use_tls { "https" } else { "http" };
        format!("{}://{}:{}", scheme, self.host, self.port)
    }

    /// Display string (host:port)
    pub fn display_string(&self) -> String {
        format!("{}:{}", self.host, self.port)
    }
}

fn normalize_endpoint_url(url: &str, default_use_tls: bool) -> Result<(String, u16, bool)> {
    let mut normalized = url.trim().to_string();
    let mut use_tls = default_use_tls;

    if normalized.starts_with("https://") {
        normalized = normalized[8..].to_string();
        use_tls = true;
    } else if normalized.starts_with("http://") {
        normalized = normalized[7..].to_string();
        use_tls = false;
    }

    if normalized.ends_with('/') {
        normalized.pop();
    }

    let parts: Vec<&str> = normalized.split(':').collect();
    if parts.is_empty() || parts.len() > 2 {
        return Err(anyhow!("Invalid endpoint URL format"));
    }

    let host = parts[0].to_string();
    if host.is_empty() {
        return Err(anyhow!("Empty host"));
    }

    let port = if parts.len() == 2 {
        parts[1]
            .parse::<u16>()
            .map_err(|_| anyhow!("Invalid port number"))?
    } else {
        DEFAULT_LIGHTD_PORT
    };

    Ok((host, port, use_tls))
}

pub(super) fn endpoint_from_url(
    url: &str,
    default_use_tls: bool,
    tls_pin: Option<String>,
    label: Option<String>,
) -> Result<LightdEndpoint> {
    let (host, port, use_tls) = if default_use_tls == DEFAULT_LIGHTD_USE_TLS {
        parse_endpoint_url(url)?
    } else {
        normalize_endpoint_url(url, default_use_tls)?
    };
    Ok(LightdEndpoint {
        host,
        port,
        use_tls,
        tls_pin,
        label,
    })
}

/// Parse endpoint URL into components
pub(super) fn parse_endpoint_url(url: &str) -> Result<(String, u16, bool)> {
    normalize_endpoint_url(url, DEFAULT_LIGHTD_USE_TLS)
}

pub(super) fn cache_lightd_endpoint(wallet_id: WalletId, endpoint: LightdEndpoint) {
    LIGHTD_ENDPOINTS.write().insert(wallet_id, endpoint);
}

pub(super) fn remove_cached_lightd_endpoint(wallet_id: &WalletId) {
    LIGHTD_ENDPOINTS.write().remove(wallet_id);
}

pub(super) fn clear_cached_lightd_endpoints() {
    LIGHTD_ENDPOINTS.write().clear();
}

pub(super) fn load_registry_endpoints(db: &Database, wallets: &[WalletMeta]) -> Result<()> {
    let mut endpoints = LIGHTD_ENDPOINTS.write();
    endpoints.clear();

    for wallet in wallets {
        let endpoint_key = format!("lightd_endpoint_{}", wallet.id);
        let pin_key = format!("lightd_tls_pin_{}", wallet.id);
        let endpoint_url = get_registry_setting(db, &endpoint_key)?;
        let tls_pin = get_registry_setting(db, &pin_key)?;

        if let Some(url) = endpoint_url {
            match endpoint_from_url(
                &url,
                DEFAULT_LIGHTD_USE_TLS,
                tls_pin,
                Some(CUSTOM_ENDPOINT_LABEL.to_string()),
            ) {
                Ok(endpoint) => {
                    endpoints.insert(wallet.id.clone(), endpoint);
                }
                Err(e) => {
                    tracing::warn!(
                        "Failed to parse stored endpoint for wallet {}: {}",
                        wallet.id,
                        e
                    );
                }
            }
        }
    }

    Ok(())
}

pub(super) fn get_lightd_endpoint(wallet_id: WalletId) -> Result<String> {
    Ok(get_lightd_endpoint_config(wallet_id)?.url())
}

pub(super) fn get_lightd_endpoint_config(wallet_id: WalletId) -> Result<LightdEndpoint> {
    // Drop the lock before calling get_wallet_meta to avoid any potential deadlock
    {
        let endpoints = LIGHTD_ENDPOINTS.read();
        if let Some(endpoint) = endpoints.get(&wallet_id) {
            return Ok(endpoint.clone());
        }
    }

    // Fallback to network-appropriate default
    let network_type = get_wallet_meta(&wallet_id)
        .ok()
        .and_then(|m| m.network_type);
    Ok(LightdEndpoint::for_network(network_type.as_deref()))
}

/// Detect network type from endpoint URL
///
/// Detects network based on hostname and port:
/// - `64.23.167.130:9067` -> Mainnet (known-working endpoint)
/// - `64.23.167.130:8067` -> Testnet (Orchard activated at block 61)
pub(super) fn detect_network_from_endpoint(host: &str, port: u16) -> Option<NetworkType> {
    let host_lower = host.to_ascii_lowercase();

    if host == DEFAULT_LIGHTD_HOST && port == DEFAULT_LIGHTD_PORT {
        return Some(NetworkType::Mainnet);
    }

    if port == 8067 || port == 48067 {
        return Some(NetworkType::Testnet);
    }

    if port == 49067 || port == 45467 {
        return Some(NetworkType::Regtest);
    }

    // Only classify as regtest on an explicit `regtest` marker. Loopback/private
    // hosts (`localhost`, `127.0.0.1`, LAN addresses) are intentionally NOT
    // treated as regtest: running a local *mainnet* lightwalletd is a common,
    // privacy-preserving setup, and misclassifying it would silently switch the
    // wallet's network, wipe chain state, and re-derive addresses. When the host
    // is ambiguous we return `None` so the caller keeps the wallet's existing
    // network instead of forcing a destructive change.
    if host_lower.contains("regtest") {
        return Some(NetworkType::Regtest);
    }
    if host_lower.contains("testnet") {
        return Some(NetworkType::Testnet);
    }

    if host_lower == "lightd1.pirate.black"
        || host_lower == "lightd1.piratechain.com"
        || host_lower.contains("piratechain.com")
        || host_lower.contains("pirate.black")
    {
        return Some(NetworkType::Mainnet);
    }

    None
}

pub(super) fn orchard_activation_override_height(endpoint: &LightdEndpoint) -> Option<u32> {
    if endpoint.host == DEFAULT_LIGHTD_HOST && endpoint.port == 8067 {
        return Some(61);
    }
    None
}

pub(super) fn address_prefix_network_type_for_endpoint(
    endpoint: &LightdEndpoint,
    default_network: NetworkType,
) -> NetworkType {
    if endpoint.host == DEFAULT_LIGHTD_HOST && endpoint.port == 8067 {
        return NetworkType::Mainnet;
    }
    default_network
}

pub(super) fn tls_server_name(endpoint: &LightdEndpoint) -> Option<String> {
    if !endpoint.use_tls {
        return None;
    }
    if let Ok(ip) = endpoint.host.parse::<IpAddr>() {
        if ip.is_loopback() || ip.is_unspecified() {
            return None;
        }
        // For public IPs, we might still want to use the default server name
        // if the certificate is issued for it.
        return Some(IP_TLS_SERVER_NAME.to_string());
    }
    Some(endpoint.host.clone())
}

pub(super) fn build_light_client_config(
    endpoint: &LightdEndpoint,
    transport: TransportMode,
    socks5_url: Option<String>,
    allow_direct_fallback: bool,
    retry: RetryConfig,
    connect_timeout: Duration,
    request_timeout: Duration,
) -> LightClientConfig {
    LightClientConfig {
        endpoint: endpoint.url(),
        transport,
        socks5_url,
        tls: TlsConfig {
            enabled: endpoint.use_tls,
            spki_pin: endpoint.tls_pin.clone(),
            server_name: tls_server_name(endpoint),
        },
        retry,
        connect_timeout,
        request_timeout,
        allow_direct_fallback,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_mainnet_node_is_not_classified_as_regtest() {
        // Regression (B3): a local mainnet lightwalletd must not be misdetected
        // as regtest. Returning None makes the caller keep the wallet's current
        // network instead of wiping chain state and re-deriving addresses.
        assert_eq!(detect_network_from_endpoint("127.0.0.1", 9067), None);
        assert_eq!(detect_network_from_endpoint("localhost", 9067), None);
        assert_eq!(detect_network_from_endpoint("192.168.1.20", 9067), None);
    }

    #[test]
    fn explicit_regtest_marker_or_port_is_detected() {
        assert_eq!(
            detect_network_from_endpoint("regtest.example.com", 9067),
            Some(NetworkType::Regtest)
        );
        assert_eq!(
            detect_network_from_endpoint("127.0.0.1", 49067),
            Some(NetworkType::Regtest)
        );
    }

    #[test]
    fn mainnet_and_testnet_are_detected() {
        assert_eq!(
            detect_network_from_endpoint(DEFAULT_LIGHTD_HOST, DEFAULT_LIGHTD_PORT),
            Some(NetworkType::Mainnet)
        );
        assert_eq!(
            detect_network_from_endpoint("127.0.0.1", 8067),
            Some(NetworkType::Testnet)
        );
    }

    #[test]
    fn network_defaults_have_no_hardcoded_public_ip() {
        // H1: testnet/regtest defaults must not bake in a third-party public IP.
        assert_eq!(
            LightdEndpoint::for_network(Some("testnet")).host,
            DEFAULT_TESTNET_LIGHTD_HOST
        );
        assert_eq!(DEFAULT_TESTNET_LIGHTD_HOST, "127.0.0.1");
        assert_eq!(
            LightdEndpoint::for_network(Some("regtest")).host,
            DEFAULT_REGTEST_LIGHTD_HOST
        );
    }
}
