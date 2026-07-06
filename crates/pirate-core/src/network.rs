//! Pirate Chain network parameters for Zcash consensus integration.

use pirate_params::{Network, NetworkType};
use zcash_protocol::consensus::{
    BlockHeight, NetworkType as ConsensusNetworkType, NetworkUpgrade, Parameters,
};

/// Pirate Chain network parameters
#[derive(Clone, Debug)]
pub struct PirateNetwork {
    pub(crate) network: Network,
}

impl PirateNetwork {
    /// Create parameters for the given network.
    pub fn new(network_type: NetworkType) -> Self {
        Self {
            network: Network::from_type(network_type),
        }
    }

    /// Create parameters from a custom network configuration.
    pub fn from_network(network: Network) -> Self {
        Self { network }
    }

    /// Mainnet parameters.
    pub fn mainnet() -> Self {
        Self::new(NetworkType::Mainnet)
    }

    /// Get the underlying network configuration.
    pub fn network(&self) -> &Network {
        &self.network
    }

    /// Get the network type.
    pub fn network_type(&self) -> NetworkType {
        self.network.network_type
    }
}

impl Default for PirateNetwork {
    fn default() -> Self {
        Self::mainnet()
    }
}

impl Parameters for PirateNetwork {
    fn network_type(&self) -> ConsensusNetworkType {
        match self.network.network_type {
            NetworkType::Mainnet => ConsensusNetworkType::Main,
            NetworkType::Testnet => ConsensusNetworkType::Test,
            NetworkType::Regtest => ConsensusNetworkType::Regtest,
        }
    }

    fn activation_height(&self, nu: NetworkUpgrade) -> Option<BlockHeight> {
        match nu {
            NetworkUpgrade::Overwinter => Some(BlockHeight::from_u32(
                self.network.overwinter_activation_height,
            )),
            NetworkUpgrade::Sapling => Some(BlockHeight::from_u32(
                self.network.sapling_activation_height,
            )),
            NetworkUpgrade::Nu5 => self
                .network
                .orchard_activation_height
                .map(BlockHeight::from_u32),
            #[allow(unreachable_patterns)]
            _ => None,
        }
    }
}
