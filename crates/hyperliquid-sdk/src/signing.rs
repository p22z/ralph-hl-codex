use ethers_core::types::transaction::eip712::{EIP712Domain, Eip712};
use ethers_core::types::{Signature, H160, U256};
use ethers_signers::{LocalWallet, Signer, WalletError};
use std::str::FromStr;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, thiserror::Error)]
pub enum SigningError {
    #[error("wallet error: {0}")]
    Wallet(#[from] WalletError),
    #[error("clock error: {0}")]
    Clock(#[from] std::time::SystemTimeError),
}

pub fn wallet_from_hex(private_key: &str) -> Result<LocalWallet, SigningError> {
    let normalized = private_key.strip_prefix("0x").unwrap_or(private_key);
    Ok(LocalWallet::from_str(normalized)?)
}

pub async fn sign_typed_data<T: Eip712 + Send + Sync>(
    wallet: &LocalWallet,
    payload: &T,
) -> Result<Signature, SigningError> {
    Ok(wallet.sign_typed_data(payload).await?)
}

pub fn hyperliquid_domain(chain_id: u64) -> EIP712Domain {
    EIP712Domain {
        name: Some("Hyperliquid".to_string()),
        version: Some("1".to_string()),
        chain_id: Some(U256::from(chain_id)),
        verifying_contract: None,
        salt: None,
    }
}

pub fn unix_timestamp_ms(time: SystemTime) -> Result<u64, SigningError> {
    let duration = time.duration_since(UNIX_EPOCH)?;
    Ok(duration.as_millis() as u64)
}

pub fn current_timestamp_ms() -> Result<u64, SigningError> {
    unix_timestamp_ms(SystemTime::now())
}

pub fn current_nonce_ms() -> Result<u64, SigningError> {
    current_timestamp_ms()
}

pub fn wallet_address(wallet: &LocalWallet) -> H160 {
    wallet.address()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ethers_core::types::transaction::eip712::{Eip712DomainType, TypedData, Types};
    use serde_json::json;
    use std::collections::BTreeMap;
    use std::time::{Duration, UNIX_EPOCH};

    #[tokio::test]
    async fn signs_typed_data_with_fixed_vector() {
        let wallet =
            wallet_from_hex("0x0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef")
                .expect("wallet builds");
        let mut types = Types::new();
        types.insert(
            "EIP712Domain".to_string(),
            vec![
                Eip712DomainType {
                    name: "name".to_string(),
                    r#type: "string".to_string(),
                },
                Eip712DomainType {
                    name: "version".to_string(),
                    r#type: "string".to_string(),
                },
                Eip712DomainType {
                    name: "chainId".to_string(),
                    r#type: "uint256".to_string(),
                },
            ],
        );
        types.insert(
            "Action".to_string(),
            vec![
                Eip712DomainType {
                    name: "action".to_string(),
                    r#type: "string".to_string(),
                },
                Eip712DomainType {
                    name: "nonce".to_string(),
                    r#type: "uint256".to_string(),
                },
                Eip712DomainType {
                    name: "subaccount".to_string(),
                    r#type: "address".to_string(),
                },
            ],
        );

        let mut message = BTreeMap::new();
        message.insert("action".to_string(), json!("place"));
        message.insert("nonce".to_string(), json!(1_700_000_000_000u64));
        message.insert(
            "subaccount".to_string(),
            json!("0x000000000000000000000000000000000000002a"),
        );

        let payload = TypedData {
            domain: hyperliquid_domain(42161),
            types,
            primary_type: "Action".to_string(),
            message,
        };

        let signature = sign_typed_data(&wallet, &payload)
            .await
            .expect("signature succeeds");

        assert_eq!(
            signature.to_string(),
            "dadce1f12903bb956fa37ca71bab7cc0a50fdce7810b4dab67ae603acd51f34377ec91d921f5c72da7f7540053648304226909566380dba5fa3e38f28a6b2a231b"
        );
    }

    #[test]
    fn timestamp_helpers_use_epoch_millis() {
        let time = UNIX_EPOCH + Duration::from_millis(12_345);
        let millis = unix_timestamp_ms(time).expect("timestamp works");
        assert_eq!(millis, 12_345);
    }

    #[test]
    fn domain_builder_sets_defaults() {
        let domain = hyperliquid_domain(42161);
        assert_eq!(domain.name.as_deref(), Some("Hyperliquid"));
        assert_eq!(domain.version.as_deref(), Some("1"));
        assert_eq!(domain.chain_id, Some(U256::from(42161u64)));
        assert!(domain.verifying_contract.is_none());
    }
}
