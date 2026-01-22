use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct AssetSymbol(pub String);

impl AssetSymbol {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<&str> for AssetSymbol {
    fn from(value: &str) -> Self {
        Self(value.to_string())
    }
}

impl From<String> for AssetSymbol {
    fn from(value: String) -> Self {
        Self(value)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Cloid(pub String);

impl Cloid {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<&str> for Cloid {
    fn from(value: &str) -> Self {
        Self(value.to_string())
    }
}

impl From<String> for Cloid {
    fn from(value: String) -> Self {
        Self(value)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct VaultAddress(pub String);

impl VaultAddress {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<&str> for VaultAddress {
    fn from(value: &str) -> Self {
        Self(value.to_string())
    }
}

impl From<String> for VaultAddress {
    fn from(value: String) -> Self {
        Self(value)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Chain(pub String);

impl Chain {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<&str> for Chain {
    fn from(value: &str) -> Self {
        Self(value.to_string())
    }
}

impl From<String> for Chain {
    fn from(value: String) -> Self {
        Self(value)
    }
}

#[cfg(test)]
mod tests {
    use super::{AssetSymbol, Chain, Cloid, VaultAddress};

    #[test]
    fn asset_symbol_round_trip() {
        let asset = AssetSymbol::from("USDC");
        let encoded = serde_json::to_string(&asset).expect("serialize");
        assert_eq!(encoded, "\"USDC\"");
        let decoded: AssetSymbol = serde_json::from_str(&encoded).expect("deserialize");
        assert_eq!(decoded, asset);
    }

    #[test]
    fn cloid_round_trip() {
        let cloid = Cloid::from("client-id-1");
        let encoded = serde_json::to_string(&cloid).expect("serialize");
        assert_eq!(encoded, "\"client-id-1\"");
        let decoded: Cloid = serde_json::from_str(&encoded).expect("deserialize");
        assert_eq!(decoded, cloid);
    }

    #[test]
    fn vault_address_round_trip() {
        let vault = VaultAddress::from("0xabc");
        let encoded = serde_json::to_string(&vault).expect("serialize");
        assert_eq!(encoded, "\"0xabc\"");
        let decoded: VaultAddress = serde_json::from_str(&encoded).expect("deserialize");
        assert_eq!(decoded, vault);
    }

    #[test]
    fn chain_round_trip() {
        let chain = Chain::from("arbitrum");
        let encoded = serde_json::to_string(&chain).expect("serialize");
        assert_eq!(encoded, "\"arbitrum\"");
        let decoded: Chain = serde_json::from_str(&encoded).expect("deserialize");
        assert_eq!(decoded, chain);
    }
}
