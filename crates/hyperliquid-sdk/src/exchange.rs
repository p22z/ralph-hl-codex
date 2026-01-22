use crate::error::{ApiResponse, ApiStatusError, HttpClientError};
use crate::orders::{Order, OrderAction};
use crate::signing::{
    current_timestamp_ms, hyperliquid_domain, sign_typed_data, wallet_address, SigningError,
};
use crate::{Cloid, HttpClient, VaultAddress};
use ethers_core::types::transaction::eip712::{EIP712Domain, Eip712DomainType, TypedData, Types};
use ethers_core::types::{H160, U256};
use ethers_signers::LocalWallet;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::BTreeMap;

const EXCHANGE_PATH: &str = "/exchange";
const SCHEDULE_CANCEL_MIN_LEAD_MS: u64 = 5_000;
const MIN_LEVERAGE: u32 = 1;
const MAX_LEVERAGE: u32 = 50;
const NTLI_SCALE: i64 = 1_000_000;
const NTLI_EPSILON: f64 = 1e-3;
const USER_SIGNING_DOMAIN_NAME: &str = "HyperliquidSignTransaction";
const USER_SIGNING_DOMAIN_VERSION: &str = "1";
const COLLATERAL_TOKEN_SYMBOL: &str = "USDC";

#[derive(Clone)]
pub struct ExchangeClient {
    client: HttpClient,
    chain_id: u64,
    vault_address: Option<VaultAddress>,
}

impl ExchangeClient {
    pub fn new(client: HttpClient, chain_id: u64) -> Self {
        Self {
            client,
            chain_id,
            vault_address: None,
        }
    }

    pub fn with_vault_address(mut self, vault_address: VaultAddress) -> Self {
        self.vault_address = Some(vault_address);
        self
    }

    pub async fn place_order(
        &self,
        wallet: &LocalWallet,
        action: OrderAction,
        nonce: u64,
        subaccount: Option<H160>,
    ) -> ExchangeResult<ExchangeActionResponse<PlaceOrderResponse>> {
        let subaccount = subaccount.unwrap_or_else(|| wallet_address(wallet));
        let signature =
            sign_action_payload(wallet, self.chain_id, &action, nonce, subaccount).await?;
        let request = ExchangeRequest {
            action,
            nonce,
            signature,
            vault_address: self.vault_address.clone(),
            subaccount: Some(format!("{subaccount:#x}")),
        };
        let response: ApiResponse<ExchangeActionResponse<PlaceOrderResponse>> =
            self.client.post_json(EXCHANGE_PATH, &request).await?;
        Ok(response.into_result()?)
    }

    pub async fn modify_order(
        &self,
        wallet: &LocalWallet,
        modification: ModifyOrder,
        nonce: u64,
        subaccount: Option<H160>,
    ) -> ExchangeResult<ExchangeActionResponse<ModifyResponse>> {
        let action = ModifyAction {
            action_type: ModifyActionType::Modify,
            order: modification,
        };
        self.submit_modify_action(wallet, action, nonce, subaccount)
            .await
    }

    pub async fn batch_modify(
        &self,
        wallet: &LocalWallet,
        modifications: Vec<ModifyOrder>,
        nonce: u64,
        subaccount: Option<H160>,
    ) -> ExchangeResult<ExchangeActionResponse<ModifyResponse>> {
        let action = BatchModifyAction {
            action_type: BatchModifyActionType::BatchModify,
            modifies: modifications,
        };
        self.submit_modify_action(wallet, action, nonce, subaccount)
            .await
    }

    pub async fn cancel(
        &self,
        wallet: &LocalWallet,
        cancels: Vec<CancelOrder>,
        nonce: u64,
        subaccount: Option<H160>,
    ) -> ExchangeResult<ExchangeActionResponse<CancelResponse>> {
        let action = CancelAction {
            action_type: CancelActionType::Cancel,
            cancels,
        };
        self.submit_cancel_action(wallet, action, nonce, subaccount)
            .await
    }

    pub async fn cancel_by_cloid(
        &self,
        wallet: &LocalWallet,
        cancels: Vec<CancelByCloidOrder>,
        nonce: u64,
        subaccount: Option<H160>,
    ) -> ExchangeResult<ExchangeActionResponse<CancelResponse>> {
        let action = CancelAction {
            action_type: CancelActionType::CancelByCloid,
            cancels,
        };
        self.submit_cancel_action(wallet, action, nonce, subaccount)
            .await
    }

    pub async fn schedule_cancel(
        &self,
        wallet: &LocalWallet,
        time: Option<u64>,
        nonce: u64,
        subaccount: Option<H160>,
    ) -> ExchangeResult<ExchangeDefaultResponse> {
        validate_schedule_cancel_time(time)?;
        let action = ScheduleCancelAction {
            action_type: ScheduleCancelActionType::ScheduleCancel,
            time,
        };
        let subaccount = subaccount.unwrap_or_else(|| wallet_address(wallet));
        let signature =
            sign_action_payload(wallet, self.chain_id, &action, nonce, subaccount).await?;
        let request = ExchangeRequest {
            action,
            nonce,
            signature,
            vault_address: self.vault_address.clone(),
            subaccount: Some(format!("{subaccount:#x}")),
        };
        let response: ApiResponse<ExchangeDefaultResponse> =
            self.client.post_json(EXCHANGE_PATH, &request).await?;
        Ok(response.into_result()?)
    }

    pub async fn update_leverage(
        &self,
        wallet: &LocalWallet,
        asset: u32,
        is_cross: bool,
        leverage: u32,
        nonce: u64,
        subaccount: Option<H160>,
    ) -> ExchangeResult<ExchangeDefaultResponse> {
        validate_leverage(leverage)?;
        let action = UpdateLeverageAction {
            action_type: UpdateLeverageActionType::UpdateLeverage,
            asset,
            is_cross,
            leverage,
        };
        let subaccount = subaccount.unwrap_or_else(|| wallet_address(wallet));
        let signature =
            sign_action_payload(wallet, self.chain_id, &action, nonce, subaccount).await?;
        let request = ExchangeRequest {
            action,
            nonce,
            signature,
            vault_address: self.vault_address.clone(),
            subaccount: Some(format!("{subaccount:#x}")),
        };
        let response: ApiResponse<ExchangeDefaultResponse> =
            self.client.post_json(EXCHANGE_PATH, &request).await?;
        Ok(response.into_result()?)
    }

    pub async fn update_isolated_margin(
        &self,
        wallet: &LocalWallet,
        asset: u32,
        is_buy: bool,
        ntli_usd: f64,
        nonce: u64,
        subaccount: Option<H160>,
    ) -> ExchangeResult<ExchangeDefaultResponse> {
        let ntli = ntli_from_usd(ntli_usd)?;
        let action = UpdateIsolatedMarginAction {
            action_type: UpdateIsolatedMarginActionType::UpdateIsolatedMargin,
            asset,
            is_buy,
            ntli,
        };
        let subaccount = subaccount.unwrap_or_else(|| wallet_address(wallet));
        let signature =
            sign_action_payload(wallet, self.chain_id, &action, nonce, subaccount).await?;
        let request = ExchangeRequest {
            action,
            nonce,
            signature,
            vault_address: self.vault_address.clone(),
            subaccount: Some(format!("{subaccount:#x}")),
        };
        let response: ApiResponse<ExchangeDefaultResponse> =
            self.client.post_json(EXCHANGE_PATH, &request).await?;
        Ok(response.into_result()?)
    }

    pub async fn top_up_isolated_only_margin(
        &self,
        wallet: &LocalWallet,
        asset: u32,
        leverage: impl Into<String>,
        nonce: u64,
        subaccount: Option<H160>,
    ) -> ExchangeResult<ExchangeDefaultResponse> {
        let action = TopUpIsolatedOnlyMarginAction {
            action_type: TopUpIsolatedOnlyMarginActionType::TopUpIsolatedOnlyMargin,
            asset,
            leverage: leverage.into(),
        };
        let subaccount = subaccount.unwrap_or_else(|| wallet_address(wallet));
        let signature =
            sign_action_payload(wallet, self.chain_id, &action, nonce, subaccount).await?;
        let request = ExchangeRequest {
            action,
            nonce,
            signature,
            vault_address: self.vault_address.clone(),
            subaccount: Some(format!("{subaccount:#x}")),
        };
        let response: ApiResponse<ExchangeDefaultResponse> =
            self.client.post_json(EXCHANGE_PATH, &request).await?;
        Ok(response.into_result()?)
    }

    pub async fn usd_class_transfer(
        &self,
        wallet: &LocalWallet,
        amount: impl Into<String>,
        to_perp: bool,
        nonce: u64,
        subaccount: Option<H160>,
    ) -> ExchangeResult<ExchangeDefaultResponse> {
        let subaccount = subaccount.unwrap_or_else(|| wallet_address(wallet));
        let action = UsdClassTransferAction {
            action_type: UsdClassTransferActionType::UsdClassTransfer,
            amount: amount.into(),
            to_perp,
            subaccount: format!("{subaccount:#x}"),
        };
        let signature =
            sign_action_payload(wallet, self.chain_id, &action, nonce, subaccount).await?;
        let request = ExchangeRequest {
            action,
            nonce,
            signature,
            vault_address: self.vault_address.clone(),
            subaccount: Some(format!("{subaccount:#x}")),
        };
        let response: ApiResponse<ExchangeDefaultResponse> =
            self.client.post_json(EXCHANGE_PATH, &request).await?;
        Ok(response.into_result()?)
    }

    pub async fn usd_send(
        &self,
        wallet: &LocalWallet,
        hyperliquid_chain: HyperliquidChain,
        signature_chain_id: impl Into<String>,
        destination: H160,
        amount: impl Into<String>,
        nonce: u64,
    ) -> ExchangeResult<ExchangeDefaultResponse> {
        let action = UsdSendAction {
            action_type: UsdSendActionType::UsdSend,
            hyperliquid_chain,
            signature_chain_id: signature_chain_id.into(),
            destination: format!("{destination:#x}"),
            amount: amount.into(),
            time: nonce,
        };
        let signature = sign_usd_send_payload(wallet, &action).await?;
        let request = ExchangeRequest {
            action,
            nonce,
            signature,
            vault_address: None,
            subaccount: None,
        };
        let response: ApiResponse<ExchangeDefaultResponse> =
            self.client.post_json(EXCHANGE_PATH, &request).await?;
        Ok(response.into_result()?)
    }

    pub async fn spot_send(
        &self,
        wallet: &LocalWallet,
        signature_chain_id: impl Into<String>,
        destination: H160,
        token: SpotToken,
        amount: impl Into<String>,
        nonce: u64,
    ) -> ExchangeResult<ExchangeDefaultResponse> {
        let token = token.format();
        let action = SpotSendAction {
            action_type: SpotSendActionType::SpotSend,
            signature_chain_id: signature_chain_id.into(),
            destination: format!("{destination:#x}"),
            token,
            amount: amount.into(),
            time: nonce,
        };
        let signature = sign_spot_send_payload(wallet, &action).await?;
        let request = ExchangeRequest {
            action,
            nonce,
            signature,
            vault_address: None,
            subaccount: None,
        };
        let response: ApiResponse<ExchangeDefaultResponse> =
            self.client.post_json(EXCHANGE_PATH, &request).await?;
        Ok(response.into_result()?)
    }

    pub async fn withdraw3(
        &self,
        wallet: &LocalWallet,
        hyperliquid_chain: HyperliquidChain,
        signature_chain_id: impl Into<String>,
        destination: H160,
        amount: impl Into<String>,
        nonce: u64,
    ) -> ExchangeResult<ExchangeDefaultResponse> {
        let action = Withdraw3Action {
            action_type: Withdraw3ActionType::Withdraw3,
            hyperliquid_chain,
            signature_chain_id: signature_chain_id.into(),
            destination: format!("{destination:#x}"),
            amount: amount.into(),
            time: nonce,
        };
        let signature = sign_withdraw3_payload(wallet, &action).await?;
        let request = ExchangeRequest {
            action,
            nonce,
            signature,
            vault_address: None,
            subaccount: None,
        };
        let response: ApiResponse<ExchangeDefaultResponse> =
            self.client.post_json(EXCHANGE_PATH, &request).await?;
        Ok(response.into_result()?)
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn send_asset(
        &self,
        wallet: &LocalWallet,
        hyperliquid_chain: HyperliquidChain,
        signature_chain_id: impl Into<String>,
        destination: H160,
        source_dex: impl Into<String>,
        destination_dex: impl Into<String>,
        token: impl Into<String>,
        amount: impl Into<String>,
        from_subaccount: Option<H160>,
        nonce: u64,
    ) -> ExchangeResult<ExchangeDefaultResponse> {
        let source_dex = source_dex.into();
        let destination_dex = destination_dex.into();
        let token = token.into();
        validate_send_asset_collateral(&token, &source_dex, &destination_dex)?;
        let action = SendAssetAction {
            action_type: SendAssetActionType::SendAsset,
            hyperliquid_chain,
            signature_chain_id: signature_chain_id.into(),
            destination: format!("{destination:#x}"),
            source_dex,
            destination_dex,
            token,
            amount: amount.into(),
            from_sub_account: from_subaccount
                .map(|address| format!("{address:#x}"))
                .unwrap_or_default(),
            nonce,
        };
        let signature = sign_send_asset_payload(wallet, &action).await?;
        let request = ExchangeRequest {
            action,
            nonce,
            signature,
            vault_address: None,
            subaccount: None,
        };
        let response: ApiResponse<ExchangeDefaultResponse> =
            self.client.post_json(EXCHANGE_PATH, &request).await?;
        Ok(response.into_result()?)
    }

    async fn submit_cancel_action<T: Serialize>(
        &self,
        wallet: &LocalWallet,
        action: CancelAction<T>,
        nonce: u64,
        subaccount: Option<H160>,
    ) -> ExchangeResult<ExchangeActionResponse<CancelResponse>> {
        let subaccount = subaccount.unwrap_or_else(|| wallet_address(wallet));
        let signature =
            sign_action_payload(wallet, self.chain_id, &action, nonce, subaccount).await?;
        let request = ExchangeRequest {
            action,
            nonce,
            signature,
            vault_address: self.vault_address.clone(),
            subaccount: Some(format!("{subaccount:#x}")),
        };
        let response: ApiResponse<ExchangeActionResponse<CancelResponse>> =
            self.client.post_json(EXCHANGE_PATH, &request).await?;
        Ok(response.into_result()?)
    }

    async fn submit_modify_action<T: Serialize>(
        &self,
        wallet: &LocalWallet,
        action: T,
        nonce: u64,
        subaccount: Option<H160>,
    ) -> ExchangeResult<ExchangeActionResponse<ModifyResponse>> {
        let subaccount = subaccount.unwrap_or_else(|| wallet_address(wallet));
        let signature =
            sign_action_payload(wallet, self.chain_id, &action, nonce, subaccount).await?;
        let request = ExchangeRequest {
            action,
            nonce,
            signature,
            vault_address: self.vault_address.clone(),
            subaccount: Some(format!("{subaccount:#x}")),
        };
        let response: ApiResponse<ExchangeActionResponse<ModifyResponse>> =
            self.client.post_json(EXCHANGE_PATH, &request).await?;
        Ok(response.into_result()?)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExchangeActionResponse<T> {
    #[serde(rename = "type")]
    pub action_type: String,
    pub data: T,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExchangeDefaultResponse {
    #[serde(rename = "type")]
    pub action_type: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaceOrderResponse {
    pub statuses: Vec<OrderStatus>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModifyResponse {
    pub statuses: Vec<OrderStatus>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CancelResponse {
    pub statuses: Vec<CancelStatus>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum CancelStatus {
    Status { status: String },
    Error { error: String },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum OrderStatus {
    Resting { resting: RestingOrder },
    Filled { filled: FilledOrder },
    Error { error: String },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RestingOrder {
    pub oid: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FilledOrder {
    pub oid: u64,
    pub total_sz: String,
    pub avg_px: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModifyAction {
    #[serde(rename = "type")]
    pub action_type: ModifyActionType,
    #[serde(flatten)]
    pub order: ModifyOrder,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ModifyActionType {
    #[serde(rename = "modify")]
    Modify,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchModifyAction {
    #[serde(rename = "type")]
    pub action_type: BatchModifyActionType,
    pub modifies: Vec<ModifyOrder>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum BatchModifyActionType {
    #[serde(rename = "batchModify")]
    BatchModify,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModifyOrder {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub oid: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cloid: Option<Cloid>,
    pub order: Order,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CancelAction<T> {
    #[serde(rename = "type")]
    pub action_type: CancelActionType,
    pub cancels: Vec<T>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum CancelActionType {
    #[serde(rename = "cancel")]
    Cancel,
    #[serde(rename = "cancelByCloid")]
    CancelByCloid,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScheduleCancelAction {
    #[serde(rename = "type")]
    pub action_type: ScheduleCancelActionType,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub time: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ScheduleCancelActionType {
    #[serde(rename = "scheduleCancel")]
    ScheduleCancel,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsdClassTransferAction {
    #[serde(rename = "type")]
    pub action_type: UsdClassTransferActionType,
    pub amount: String,
    pub to_perp: bool,
    pub subaccount: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum UsdClassTransferActionType {
    #[serde(rename = "usdClassTransfer")]
    UsdClassTransfer,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum HyperliquidChain {
    #[serde(rename = "Mainnet")]
    Mainnet,
    #[serde(rename = "Testnet")]
    Testnet,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsdSendAction {
    #[serde(rename = "type")]
    pub action_type: UsdSendActionType,
    pub hyperliquid_chain: HyperliquidChain,
    pub signature_chain_id: String,
    pub destination: String,
    pub amount: String,
    pub time: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum UsdSendActionType {
    #[serde(rename = "usdSend")]
    UsdSend,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpotToken {
    name: String,
    id: u32,
}

impl SpotToken {
    pub fn new(name: impl Into<String>, id: u32) -> Self {
        Self {
            name: name.into(),
            id,
        }
    }

    fn format(&self) -> String {
        format!("{}:{}", self.name, self.id)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpotSendAction {
    #[serde(rename = "type")]
    pub action_type: SpotSendActionType,
    pub signature_chain_id: String,
    pub destination: String,
    pub token: String,
    pub amount: String,
    pub time: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum SpotSendActionType {
    #[serde(rename = "spotSend")]
    SpotSend,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Withdraw3Action {
    #[serde(rename = "type")]
    pub action_type: Withdraw3ActionType,
    pub hyperliquid_chain: HyperliquidChain,
    pub signature_chain_id: String,
    pub destination: String,
    pub amount: String,
    pub time: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Withdraw3ActionType {
    #[serde(rename = "withdraw3")]
    Withdraw3,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SendAssetAction {
    #[serde(rename = "type")]
    pub action_type: SendAssetActionType,
    pub hyperliquid_chain: HyperliquidChain,
    pub signature_chain_id: String,
    pub destination: String,
    pub source_dex: String,
    pub destination_dex: String,
    pub token: String,
    pub amount: String,
    pub from_sub_account: String,
    pub nonce: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum SendAssetActionType {
    #[serde(rename = "sendAsset")]
    SendAsset,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateLeverageAction {
    #[serde(rename = "type")]
    pub action_type: UpdateLeverageActionType,
    pub asset: u32,
    pub is_cross: bool,
    pub leverage: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum UpdateLeverageActionType {
    #[serde(rename = "updateLeverage")]
    UpdateLeverage,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateIsolatedMarginAction {
    #[serde(rename = "type")]
    pub action_type: UpdateIsolatedMarginActionType,
    pub asset: u32,
    pub is_buy: bool,
    pub ntli: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum UpdateIsolatedMarginActionType {
    #[serde(rename = "updateIsolatedMargin")]
    UpdateIsolatedMargin,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TopUpIsolatedOnlyMarginAction {
    #[serde(rename = "type")]
    pub action_type: TopUpIsolatedOnlyMarginActionType,
    pub asset: u32,
    pub leverage: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum TopUpIsolatedOnlyMarginActionType {
    #[serde(rename = "topUpIsolatedOnlyMargin")]
    TopUpIsolatedOnlyMargin,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CancelOrder {
    #[serde(rename = "a")]
    pub asset: u32,
    #[serde(rename = "o")]
    pub oid: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CancelByCloidOrder {
    #[serde(rename = "a")]
    pub asset: u32,
    #[serde(rename = "c")]
    pub cloid: Cloid,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct ExchangeRequest<T> {
    action: T,
    nonce: u64,
    signature: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    vault_address: Option<VaultAddress>,
    #[serde(skip_serializing_if = "Option::is_none")]
    subaccount: Option<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum ExchangeError {
    #[error("http error: {0}")]
    Http(#[from] HttpClientError),
    #[error("api status error: {0}")]
    Api(#[from] ApiStatusError),
    #[error("signing error: {0}")]
    Signing(#[from] SigningError),
    #[error("action serialization failed: {0}")]
    ActionSerialize(#[from] serde_json::Error),
    #[error("schedule cancel time {scheduled_time} must be at least {min_time}")]
    ScheduleCancelTimeTooSoon { scheduled_time: u64, min_time: u64 },
    #[error("leverage {leverage} must be between {min} and {max}")]
    InvalidLeverage { leverage: u32, min: u32, max: u32 },
    #[error("ntli amount {amount} must have at most 6 decimal places")]
    InvalidNtliPrecision { amount: f64 },
    #[error("signature chain id {chain_id} is invalid")]
    InvalidSignatureChainId { chain_id: String },
    #[error("sendAsset token {token} must be collateral when transferring to or from perp")]
    InvalidSendAssetCollateral { token: String },
}

pub type ExchangeResult<T> = Result<T, ExchangeError>;

async fn sign_action_payload<T: Serialize>(
    wallet: &LocalWallet,
    chain_id: u64,
    action: &T,
    nonce: u64,
    subaccount: H160,
) -> ExchangeResult<String> {
    let action_payload = serde_json::to_string(action)?;
    let typed_data = build_action_typed_data(&action_payload, nonce, subaccount, chain_id);
    let signature = sign_typed_data(wallet, &typed_data).await?;
    Ok(format!("0x{signature}"))
}

fn validate_schedule_cancel_time(time: Option<u64>) -> ExchangeResult<()> {
    if let Some(time) = time {
        let now = current_timestamp_ms()?;
        let min_time = now.saturating_add(SCHEDULE_CANCEL_MIN_LEAD_MS);
        if time < min_time {
            return Err(ExchangeError::ScheduleCancelTimeTooSoon {
                scheduled_time: time,
                min_time,
            });
        }
    }
    Ok(())
}

fn validate_leverage(leverage: u32) -> ExchangeResult<()> {
    if (MIN_LEVERAGE..=MAX_LEVERAGE).contains(&leverage) {
        Ok(())
    } else {
        Err(ExchangeError::InvalidLeverage {
            leverage,
            min: MIN_LEVERAGE,
            max: MAX_LEVERAGE,
        })
    }
}

fn ntli_from_usd(amount: f64) -> ExchangeResult<i64> {
    let scaled = amount * NTLI_SCALE as f64;
    let rounded = scaled.round();
    if (scaled - rounded).abs() >= NTLI_EPSILON {
        return Err(ExchangeError::InvalidNtliPrecision { amount });
    }
    Ok(rounded as i64)
}

fn parse_signature_chain_id(signature_chain_id: &str) -> ExchangeResult<u64> {
    let normalized = signature_chain_id.trim();
    let (radix, digits) = match normalized.strip_prefix("0x") {
        Some(hex) => (16, hex),
        None => (10, normalized),
    };
    u64::from_str_radix(digits, radix).map_err(|_| ExchangeError::InvalidSignatureChainId {
        chain_id: signature_chain_id.to_string(),
    })
}

fn validate_send_asset_collateral(
    token: &str,
    source_dex: &str,
    destination_dex: &str,
) -> ExchangeResult<()> {
    let token_symbol = token.split(':').next().unwrap_or(token);
    let is_perp_transfer = is_perp_dex(source_dex) || is_perp_dex(destination_dex);
    if is_perp_transfer && token_symbol != COLLATERAL_TOKEN_SYMBOL {
        return Err(ExchangeError::InvalidSendAssetCollateral {
            token: token.to_string(),
        });
    }
    Ok(())
}

fn is_perp_dex(dex: &str) -> bool {
    !dex.eq_ignore_ascii_case("spot")
}

fn user_signing_domain(chain_id: u64) -> EIP712Domain {
    EIP712Domain {
        name: Some(USER_SIGNING_DOMAIN_NAME.to_string()),
        version: Some(USER_SIGNING_DOMAIN_VERSION.to_string()),
        chain_id: Some(U256::from(chain_id)),
        verifying_contract: Some(H160::zero()),
        salt: None,
    }
}

fn build_usd_send_typed_data(action: &UsdSendAction, chain_id: u64) -> TypedData {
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
            Eip712DomainType {
                name: "verifyingContract".to_string(),
                r#type: "address".to_string(),
            },
        ],
    );
    types.insert(
        "HyperliquidTransaction:UsdSend".to_string(),
        vec![
            Eip712DomainType {
                name: "hyperliquidChain".to_string(),
                r#type: "string".to_string(),
            },
            Eip712DomainType {
                name: "destination".to_string(),
                r#type: "string".to_string(),
            },
            Eip712DomainType {
                name: "amount".to_string(),
                r#type: "string".to_string(),
            },
            Eip712DomainType {
                name: "time".to_string(),
                r#type: "uint64".to_string(),
            },
        ],
    );

    let mut message = BTreeMap::new();
    message.insert(
        "hyperliquidChain".to_string(),
        json!(action.hyperliquid_chain),
    );
    message.insert("destination".to_string(), json!(action.destination));
    message.insert("amount".to_string(), json!(action.amount));
    message.insert("time".to_string(), json!(action.time));

    TypedData {
        domain: user_signing_domain(chain_id),
        types,
        primary_type: "HyperliquidTransaction:UsdSend".to_string(),
        message,
    }
}

fn build_spot_send_typed_data(action: &SpotSendAction, chain_id: u64) -> TypedData {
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
            Eip712DomainType {
                name: "verifyingContract".to_string(),
                r#type: "address".to_string(),
            },
        ],
    );
    types.insert(
        "HyperliquidTransaction:SpotSend".to_string(),
        vec![
            Eip712DomainType {
                name: "token".to_string(),
                r#type: "string".to_string(),
            },
            Eip712DomainType {
                name: "destination".to_string(),
                r#type: "string".to_string(),
            },
            Eip712DomainType {
                name: "amount".to_string(),
                r#type: "string".to_string(),
            },
            Eip712DomainType {
                name: "time".to_string(),
                r#type: "uint64".to_string(),
            },
        ],
    );

    let mut message = BTreeMap::new();
    message.insert("token".to_string(), json!(action.token));
    message.insert("destination".to_string(), json!(action.destination));
    message.insert("amount".to_string(), json!(action.amount));
    message.insert("time".to_string(), json!(action.time));

    TypedData {
        domain: user_signing_domain(chain_id),
        types,
        primary_type: "HyperliquidTransaction:SpotSend".to_string(),
        message,
    }
}

fn build_withdraw3_typed_data(action: &Withdraw3Action, chain_id: u64) -> TypedData {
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
            Eip712DomainType {
                name: "verifyingContract".to_string(),
                r#type: "address".to_string(),
            },
        ],
    );
    types.insert(
        "HyperliquidTransaction:Withdraw3".to_string(),
        vec![
            Eip712DomainType {
                name: "hyperliquidChain".to_string(),
                r#type: "string".to_string(),
            },
            Eip712DomainType {
                name: "destination".to_string(),
                r#type: "string".to_string(),
            },
            Eip712DomainType {
                name: "amount".to_string(),
                r#type: "string".to_string(),
            },
            Eip712DomainType {
                name: "time".to_string(),
                r#type: "uint64".to_string(),
            },
        ],
    );

    let mut message = BTreeMap::new();
    message.insert(
        "hyperliquidChain".to_string(),
        json!(action.hyperliquid_chain),
    );
    message.insert("destination".to_string(), json!(action.destination));
    message.insert("amount".to_string(), json!(action.amount));
    message.insert("time".to_string(), json!(action.time));

    TypedData {
        domain: user_signing_domain(chain_id),
        types,
        primary_type: "HyperliquidTransaction:Withdraw3".to_string(),
        message,
    }
}

fn build_send_asset_typed_data(action: &SendAssetAction, chain_id: u64) -> TypedData {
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
            Eip712DomainType {
                name: "verifyingContract".to_string(),
                r#type: "address".to_string(),
            },
        ],
    );
    types.insert(
        "HyperliquidTransaction:SendAsset".to_string(),
        vec![
            Eip712DomainType {
                name: "hyperliquidChain".to_string(),
                r#type: "string".to_string(),
            },
            Eip712DomainType {
                name: "destination".to_string(),
                r#type: "string".to_string(),
            },
            Eip712DomainType {
                name: "sourceDex".to_string(),
                r#type: "string".to_string(),
            },
            Eip712DomainType {
                name: "destinationDex".to_string(),
                r#type: "string".to_string(),
            },
            Eip712DomainType {
                name: "token".to_string(),
                r#type: "string".to_string(),
            },
            Eip712DomainType {
                name: "amount".to_string(),
                r#type: "string".to_string(),
            },
            Eip712DomainType {
                name: "fromSubAccount".to_string(),
                r#type: "string".to_string(),
            },
            Eip712DomainType {
                name: "nonce".to_string(),
                r#type: "uint64".to_string(),
            },
        ],
    );

    let mut message = BTreeMap::new();
    message.insert(
        "hyperliquidChain".to_string(),
        json!(action.hyperliquid_chain),
    );
    message.insert("destination".to_string(), json!(action.destination));
    message.insert("sourceDex".to_string(), json!(action.source_dex));
    message.insert("destinationDex".to_string(), json!(action.destination_dex));
    message.insert("token".to_string(), json!(action.token));
    message.insert("amount".to_string(), json!(action.amount));
    message.insert("fromSubAccount".to_string(), json!(action.from_sub_account));
    message.insert("nonce".to_string(), json!(action.nonce));

    TypedData {
        domain: user_signing_domain(chain_id),
        types,
        primary_type: "HyperliquidTransaction:SendAsset".to_string(),
        message,
    }
}

async fn sign_usd_send_payload(
    wallet: &LocalWallet,
    action: &UsdSendAction,
) -> ExchangeResult<String> {
    let chain_id = parse_signature_chain_id(&action.signature_chain_id)?;
    let typed_data = build_usd_send_typed_data(action, chain_id);
    let signature = sign_typed_data(wallet, &typed_data).await?;
    Ok(format!("0x{signature}"))
}

async fn sign_spot_send_payload(
    wallet: &LocalWallet,
    action: &SpotSendAction,
) -> ExchangeResult<String> {
    let chain_id = parse_signature_chain_id(&action.signature_chain_id)?;
    let typed_data = build_spot_send_typed_data(action, chain_id);
    let signature = sign_typed_data(wallet, &typed_data).await?;
    Ok(format!("0x{signature}"))
}

async fn sign_withdraw3_payload(
    wallet: &LocalWallet,
    action: &Withdraw3Action,
) -> ExchangeResult<String> {
    let chain_id = parse_signature_chain_id(&action.signature_chain_id)?;
    let typed_data = build_withdraw3_typed_data(action, chain_id);
    let signature = sign_typed_data(wallet, &typed_data).await?;
    Ok(format!("0x{signature}"))
}

async fn sign_send_asset_payload(
    wallet: &LocalWallet,
    action: &SendAssetAction,
) -> ExchangeResult<String> {
    let chain_id = parse_signature_chain_id(&action.signature_chain_id)?;
    let typed_data = build_send_asset_typed_data(action, chain_id);
    let signature = sign_typed_data(wallet, &typed_data).await?;
    Ok(format!("0x{signature}"))
}

fn build_action_typed_data(action: &str, nonce: u64, subaccount: H160, chain_id: u64) -> TypedData {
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
    message.insert("action".to_string(), json!(action));
    message.insert("nonce".to_string(), json!(nonce));
    message.insert("subaccount".to_string(), json!(format!("{subaccount:#x}")));

    TypedData {
        domain: hyperliquid_domain(chain_id),
        types,
        primary_type: "Action".to_string(),
        message,
    }
}

#[cfg(test)]
mod tests {
    use super::{
        build_send_asset_typed_data, build_spot_send_typed_data, build_usd_send_typed_data,
        build_withdraw3_typed_data, ntli_from_usd, sign_action_payload, sign_send_asset_payload,
        sign_spot_send_payload, sign_usd_send_payload, sign_withdraw3_payload, BatchModifyAction,
        BatchModifyActionType, CancelByCloidOrder, CancelOrder, CancelResponse, CancelStatus,
        ExchangeClient, ExchangeDefaultResponse, ExchangeError, ExchangeResult, FilledOrder,
        HyperliquidChain, ModifyAction, ModifyActionType, ModifyOrder, ModifyResponse, OrderStatus,
        PlaceOrderResponse, RestingOrder, ScheduleCancelAction, ScheduleCancelActionType,
        SendAssetAction, SendAssetActionType, SpotSendAction, SpotSendActionType, SpotToken,
        TopUpIsolatedOnlyMarginAction, TopUpIsolatedOnlyMarginActionType,
        UpdateIsolatedMarginAction, UpdateIsolatedMarginActionType, UpdateLeverageAction,
        UpdateLeverageActionType, UsdClassTransferAction, UsdClassTransferActionType,
        UsdSendAction, UsdSendActionType, Withdraw3Action, Withdraw3ActionType, MAX_LEVERAGE,
        MIN_LEVERAGE, SCHEDULE_CANCEL_MIN_LEAD_MS,
    };
    use crate::orders::{
        BuilderFee, LimitOrderParams, LimitOrderType, Order, OrderAction, OrderActionType,
        OrderType, TimeInForce, TriggerOrderParams, TriggerOrderType, TriggerType,
    };
    use crate::test_utils::load_fixture;
    use crate::{current_timestamp_ms, Cloid, HttpClient, HttpClientConfig, VaultAddress};
    use ethers_core::types::transaction::eip712::{Eip712DomainType, TypedData, Types};
    use ethers_signers::LocalWallet;
    use mockito::{Matcher, Server};
    use serde::Serialize;
    use serde_json::json;
    use std::collections::BTreeMap;

    fn sample_action() -> OrderAction {
        let order = Order {
            asset: 4,
            is_buy: true,
            price: "1891.4".to_string(),
            size: "0.02".to_string(),
            reduce_only: false,
            order_type: OrderType::Limit(LimitOrderType {
                limit: LimitOrderParams {
                    tif: TimeInForce::Gtc,
                },
            }),
            cloid: Some(Cloid::from("0x1234567890abcdef1234567890abcdef")),
        };

        OrderAction {
            action_type: OrderActionType::Order,
            orders: vec![order],
            grouping: None,
            builder: None,
        }
    }

    fn sample_wallet() -> LocalWallet {
        crate::wallet_from_hex("0x0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef")
            .expect("wallet builds")
    }

    async fn setup_request_matcher(
        action: &OrderAction,
        wallet: &LocalWallet,
        nonce: u64,
    ) -> ExchangeResult<Matcher> {
        setup_request_matcher_with_vault(action, wallet, nonce, None).await
    }

    async fn setup_request_matcher_with_vault(
        action: &OrderAction,
        wallet: &LocalWallet,
        nonce: u64,
        vault_address: Option<VaultAddress>,
    ) -> ExchangeResult<Matcher> {
        let subaccount = crate::wallet_address(wallet);
        let signature = sign_action_payload(wallet, 42161, action, nonce, subaccount).await?;
        let mut body = json!({
            "action": action,
            "nonce": nonce,
            "signature": signature,
            "subaccount": format!("{subaccount:#x}"),
        });
        if let Some(vault_address) = vault_address {
            if let Some(map) = body.as_object_mut() {
                map.insert(
                    "vaultAddress".to_string(),
                    serde_json::to_value(vault_address).expect("vault address"),
                );
            }
        }
        Ok(Matcher::PartialJson(body))
    }

    async fn setup_cancel_matcher<T: Serialize>(
        action: &T,
        wallet: &LocalWallet,
        nonce: u64,
    ) -> ExchangeResult<Matcher> {
        let subaccount = crate::wallet_address(wallet);
        let signature = sign_action_payload(wallet, 42161, action, nonce, subaccount).await?;
        let body = json!({
            "action": action,
            "nonce": nonce,
            "signature": signature,
            "subaccount": format!("{subaccount:#x}"),
        });
        Ok(Matcher::PartialJson(body))
    }

    async fn setup_usd_send_matcher(
        action: &UsdSendAction,
        wallet: &LocalWallet,
        nonce: u64,
    ) -> ExchangeResult<Matcher> {
        let signature = sign_usd_send_payload(wallet, action).await?;
        let body = json!({
            "action": action,
            "nonce": nonce,
            "signature": signature,
        });
        Ok(Matcher::PartialJson(body))
    }

    async fn setup_spot_send_matcher(
        action: &SpotSendAction,
        wallet: &LocalWallet,
        nonce: u64,
    ) -> ExchangeResult<Matcher> {
        let signature = sign_spot_send_payload(wallet, action).await?;
        let body = json!({
            "action": action,
            "nonce": nonce,
            "signature": signature,
        });
        Ok(Matcher::PartialJson(body))
    }

    async fn setup_withdraw3_matcher(
        action: &Withdraw3Action,
        wallet: &LocalWallet,
        nonce: u64,
    ) -> ExchangeResult<Matcher> {
        let signature = sign_withdraw3_payload(wallet, action).await?;
        let body = json!({
            "action": action,
            "nonce": nonce,
            "signature": signature,
        });
        Ok(Matcher::PartialJson(body))
    }

    async fn setup_send_asset_matcher(
        action: &SendAssetAction,
        wallet: &LocalWallet,
        nonce: u64,
    ) -> ExchangeResult<Matcher> {
        let signature = sign_send_asset_payload(wallet, action).await?;
        let body = json!({
            "action": action,
            "nonce": nonce,
            "signature": signature,
        });
        Ok(Matcher::PartialJson(body))
    }

    fn sample_modify_order() -> ModifyOrder {
        let order = Order {
            asset: 4,
            is_buy: true,
            price: "1891.4".to_string(),
            size: "0.02".to_string(),
            reduce_only: false,
            order_type: OrderType::Limit(LimitOrderType {
                limit: LimitOrderParams {
                    tif: TimeInForce::Gtc,
                },
            }),
            cloid: None,
        };

        ModifyOrder {
            oid: Some(123),
            cloid: None,
            order,
        }
    }

    async fn build_client(server: &Server) -> ExchangeClient {
        let client = HttpClient::new(HttpClientConfig::new(server.url())).expect("client builds");
        ExchangeClient::new(client, 42161)
    }

    #[tokio::test]
    async fn schedule_cancel_sets_time() {
        let mut server = Server::new_async().await;
        let wallet = sample_wallet();
        let now = current_timestamp_ms().expect("timestamp");
        let time = now + SCHEDULE_CANCEL_MIN_LEAD_MS + 10_000;
        let action = ScheduleCancelAction {
            action_type: ScheduleCancelActionType::ScheduleCancel,
            time: Some(time),
        };
        let nonce = 1_700_000_002_000u64;
        let matcher = setup_cancel_matcher(&action, &wallet, nonce)
            .await
            .expect("matcher");

        let mock = server
            .mock("POST", "/exchange")
            .match_body(matcher)
            .with_status(200)
            .with_header("content-type", "application/json")
            .with_body(load_fixture("schedule-cancel-set.json"))
            .create_async()
            .await;

        let exchange = build_client(&server).await;
        let response = exchange
            .schedule_cancel(&wallet, Some(time), nonce, None)
            .await
            .expect("schedule cancel response");

        assert_eq!(
            response,
            ExchangeDefaultResponse {
                action_type: "default".to_string()
            }
        );
        mock.assert_async().await;
    }

    #[tokio::test]
    async fn schedule_cancel_clears_time() {
        let mut server = Server::new_async().await;
        let wallet = sample_wallet();
        let action = ScheduleCancelAction {
            action_type: ScheduleCancelActionType::ScheduleCancel,
            time: None,
        };
        let nonce = 1_700_000_002_111u64;
        let matcher = setup_cancel_matcher(&action, &wallet, nonce)
            .await
            .expect("matcher");

        let mock = server
            .mock("POST", "/exchange")
            .match_body(matcher)
            .with_status(200)
            .with_header("content-type", "application/json")
            .with_body(load_fixture("schedule-cancel-clear.json"))
            .create_async()
            .await;

        let exchange = build_client(&server).await;
        let response = exchange
            .schedule_cancel(&wallet, None, nonce, None)
            .await
            .expect("clear schedule cancel response");

        assert_eq!(
            response,
            ExchangeDefaultResponse {
                action_type: "default".to_string()
            }
        );
        mock.assert_async().await;
    }

    #[test]
    fn schedule_cancel_rejects_time_too_soon() {
        let now = current_timestamp_ms().expect("timestamp");
        let too_soon = now + SCHEDULE_CANCEL_MIN_LEAD_MS - 1;
        let err = super::validate_schedule_cancel_time(Some(too_soon))
            .expect_err("expected validation error");

        match err {
            ExchangeError::ScheduleCancelTimeTooSoon {
                scheduled_time,
                min_time,
            } => {
                assert_eq!(scheduled_time, too_soon);
                assert!(min_time > scheduled_time);
            }
            _ => panic!("unexpected error: {err}"),
        }
    }

    #[test]
    fn serialize_modify_action_payload() {
        let modification = sample_modify_order();
        let action = ModifyAction {
            action_type: ModifyActionType::Modify,
            order: modification,
        };

        let payload = serde_json::to_value(&action).expect("serialize");
        let expected = serde_json::json!({
            "type": "modify",
            "oid": 123,
            "order": {
                "a": 4,
                "b": true,
                "p": "1891.4",
                "s": "0.02",
                "r": false,
                "t": { "limit": { "tif": "Gtc" } }
            }
        });

        assert_eq!(payload, expected);
    }

    #[test]
    fn serialize_batch_modify_action_payload() {
        let order = Order {
            asset: 10000,
            is_buy: false,
            price: "25.5".to_string(),
            size: "4".to_string(),
            reduce_only: true,
            order_type: OrderType::Trigger(TriggerOrderType {
                trigger: TriggerOrderParams {
                    is_market: true,
                    trigger_px: "24.0".to_string(),
                    tpsl: TriggerType::StopLoss,
                },
            }),
            cloid: None,
        };
        let modification = ModifyOrder {
            oid: None,
            cloid: Some(Cloid::from("0x1234567890abcdef1234567890abcdef")),
            order,
        };
        let action = BatchModifyAction {
            action_type: BatchModifyActionType::BatchModify,
            modifies: vec![modification],
        };

        let payload = serde_json::to_value(&action).expect("serialize");
        let expected = serde_json::json!({
            "type": "batchModify",
            "modifies": [
                {
                    "cloid": "0x1234567890abcdef1234567890abcdef",
                    "order": {
                        "a": 10000,
                        "b": false,
                        "p": "25.5",
                        "s": "4",
                        "r": true,
                        "t": {
                            "trigger": {
                                "isMarket": true,
                                "triggerPx": "24.0",
                                "tpsl": "sl"
                            }
                        }
                    }
                }
            ]
        });

        assert_eq!(payload, expected);
    }

    #[test]
    fn serialize_update_leverage_action_payload() {
        let action = UpdateLeverageAction {
            action_type: UpdateLeverageActionType::UpdateLeverage,
            asset: 4,
            is_cross: true,
            leverage: 10,
        };

        let payload = serde_json::to_value(&action).expect("serialize");
        let expected = serde_json::json!({
            "type": "updateLeverage",
            "asset": 4,
            "isCross": true,
            "leverage": 10,
        });

        assert_eq!(payload, expected);
    }

    #[test]
    fn serialize_update_isolated_margin_action_payload() {
        let action = UpdateIsolatedMarginAction {
            action_type: UpdateIsolatedMarginActionType::UpdateIsolatedMargin,
            asset: 4,
            is_buy: true,
            ntli: 1_250_000,
        };

        let payload = serde_json::to_value(&action).expect("serialize");
        let expected = serde_json::json!({
            "type": "updateIsolatedMargin",
            "asset": 4,
            "isBuy": true,
            "ntli": 1_250_000,
        });

        assert_eq!(payload, expected);
    }

    #[test]
    fn serialize_top_up_isolated_only_margin_action_payload() {
        let action = TopUpIsolatedOnlyMarginAction {
            action_type: TopUpIsolatedOnlyMarginActionType::TopUpIsolatedOnlyMargin,
            asset: 7,
            leverage: "6.5".to_string(),
        };

        let payload = serde_json::to_value(&action).expect("serialize");
        let expected = serde_json::json!({
            "type": "topUpIsolatedOnlyMargin",
            "asset": 7,
            "leverage": "6.5",
        });

        assert_eq!(payload, expected);
    }

    #[test]
    fn serialize_usd_class_transfer_action_payload() {
        let action = UsdClassTransferAction {
            action_type: UsdClassTransferActionType::UsdClassTransfer,
            amount: "125.5".to_string(),
            to_perp: true,
            subaccount: "0x0000000000000000000000000000000000000000".to_string(),
        };

        let payload = serde_json::to_value(&action).expect("serialize");
        let expected = serde_json::json!({
            "type": "usdClassTransfer",
            "amount": "125.5",
            "toPerp": true,
            "subaccount": "0x0000000000000000000000000000000000000000",
        });

        assert_eq!(payload, expected);
    }

    #[test]
    fn serialize_usd_send_action_payload() {
        let action = UsdSendAction {
            action_type: UsdSendActionType::UsdSend,
            hyperliquid_chain: HyperliquidChain::Mainnet,
            signature_chain_id: "0xa4b1".to_string(),
            destination: "0x0000000000000000000000000000000000000000".to_string(),
            amount: "1".to_string(),
            time: 1_716_531_066_415u64,
        };

        let payload = serde_json::to_value(&action).expect("serialize");
        let expected = serde_json::json!({
            "type": "usdSend",
            "hyperliquidChain": "Mainnet",
            "signatureChainId": "0xa4b1",
            "destination": "0x0000000000000000000000000000000000000000",
            "amount": "1",
            "time": 1_716_531_066_415u64,
        });

        assert_eq!(payload, expected);
    }

    #[test]
    fn usd_send_builds_typed_data() {
        let action = UsdSendAction {
            action_type: UsdSendActionType::UsdSend,
            hyperliquid_chain: HyperliquidChain::Mainnet,
            signature_chain_id: "0xa4b1".to_string(),
            destination: "0x0000000000000000000000000000000000000000".to_string(),
            amount: "1".to_string(),
            time: 1_716_531_066_415u64,
        };

        let typed_data = build_usd_send_typed_data(&action, 42161);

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
                Eip712DomainType {
                    name: "verifyingContract".to_string(),
                    r#type: "address".to_string(),
                },
            ],
        );
        types.insert(
            "HyperliquidTransaction:UsdSend".to_string(),
            vec![
                Eip712DomainType {
                    name: "hyperliquidChain".to_string(),
                    r#type: "string".to_string(),
                },
                Eip712DomainType {
                    name: "destination".to_string(),
                    r#type: "string".to_string(),
                },
                Eip712DomainType {
                    name: "amount".to_string(),
                    r#type: "string".to_string(),
                },
                Eip712DomainType {
                    name: "time".to_string(),
                    r#type: "uint64".to_string(),
                },
            ],
        );

        let mut message = BTreeMap::new();
        message.insert("hyperliquidChain".to_string(), json!("Mainnet"));
        message.insert(
            "destination".to_string(),
            json!("0x0000000000000000000000000000000000000000"),
        );
        message.insert("amount".to_string(), json!("1"));
        message.insert("time".to_string(), json!(1_716_531_066_415u64));

        let expected = TypedData {
            domain: super::user_signing_domain(42161),
            types,
            primary_type: "HyperliquidTransaction:UsdSend".to_string(),
            message,
        };

        assert_eq!(typed_data, expected);
    }

    #[test]
    fn serialize_spot_send_action_payload() {
        let action = SpotSendAction {
            action_type: SpotSendActionType::SpotSend,
            signature_chain_id: "0xa4b1".to_string(),
            destination: "0x0000000000000000000000000000000000000000".to_string(),
            token: SpotToken::new("HYPE", 0).format(),
            amount: "3".to_string(),
            time: 1_716_531_066_500u64,
        };

        let payload = serde_json::to_value(&action).expect("serialize");
        let expected = serde_json::json!({
            "type": "spotSend",
            "signatureChainId": "0xa4b1",
            "destination": "0x0000000000000000000000000000000000000000",
            "token": "HYPE:0",
            "amount": "3",
            "time": 1_716_531_066_500u64,
        });

        assert_eq!(payload, expected);
    }

    #[test]
    fn spot_send_builds_typed_data() {
        let action = SpotSendAction {
            action_type: SpotSendActionType::SpotSend,
            signature_chain_id: "0xa4b1".to_string(),
            destination: "0x0000000000000000000000000000000000000000".to_string(),
            token: "HYPE:0".to_string(),
            amount: "3".to_string(),
            time: 1_716_531_066_500u64,
        };

        let typed_data = build_spot_send_typed_data(&action, 42161);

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
                Eip712DomainType {
                    name: "verifyingContract".to_string(),
                    r#type: "address".to_string(),
                },
            ],
        );
        types.insert(
            "HyperliquidTransaction:SpotSend".to_string(),
            vec![
                Eip712DomainType {
                    name: "token".to_string(),
                    r#type: "string".to_string(),
                },
                Eip712DomainType {
                    name: "destination".to_string(),
                    r#type: "string".to_string(),
                },
                Eip712DomainType {
                    name: "amount".to_string(),
                    r#type: "string".to_string(),
                },
                Eip712DomainType {
                    name: "time".to_string(),
                    r#type: "uint64".to_string(),
                },
            ],
        );

        let mut message = BTreeMap::new();
        message.insert("token".to_string(), json!("HYPE:0"));
        message.insert(
            "destination".to_string(),
            json!("0x0000000000000000000000000000000000000000"),
        );
        message.insert("amount".to_string(), json!("3"));
        message.insert("time".to_string(), json!(1_716_531_066_500u64));

        let expected = TypedData {
            domain: super::user_signing_domain(42161),
            types,
            primary_type: "HyperliquidTransaction:SpotSend".to_string(),
            message,
        };

        assert_eq!(typed_data, expected);
    }

    #[test]
    fn serialize_withdraw3_action_payload() {
        let action = Withdraw3Action {
            action_type: Withdraw3ActionType::Withdraw3,
            hyperliquid_chain: HyperliquidChain::Mainnet,
            signature_chain_id: "0xa4b1".to_string(),
            destination: "0x0000000000000000000000000000000000000000".to_string(),
            amount: "1".to_string(),
            time: 1_716_531_067_000u64,
        };

        let payload = serde_json::to_value(&action).expect("serialize");
        let expected = serde_json::json!({
            "type": "withdraw3",
            "hyperliquidChain": "Mainnet",
            "signatureChainId": "0xa4b1",
            "destination": "0x0000000000000000000000000000000000000000",
            "amount": "1",
            "time": 1_716_531_067_000u64,
        });

        assert_eq!(payload, expected);
    }

    #[test]
    fn withdraw3_builds_typed_data() {
        let action = Withdraw3Action {
            action_type: Withdraw3ActionType::Withdraw3,
            hyperliquid_chain: HyperliquidChain::Mainnet,
            signature_chain_id: "0xa4b1".to_string(),
            destination: "0x0000000000000000000000000000000000000000".to_string(),
            amount: "1".to_string(),
            time: 1_716_531_067_000u64,
        };

        let typed_data = build_withdraw3_typed_data(&action, 42161);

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
                Eip712DomainType {
                    name: "verifyingContract".to_string(),
                    r#type: "address".to_string(),
                },
            ],
        );
        types.insert(
            "HyperliquidTransaction:Withdraw3".to_string(),
            vec![
                Eip712DomainType {
                    name: "hyperliquidChain".to_string(),
                    r#type: "string".to_string(),
                },
                Eip712DomainType {
                    name: "destination".to_string(),
                    r#type: "string".to_string(),
                },
                Eip712DomainType {
                    name: "amount".to_string(),
                    r#type: "string".to_string(),
                },
                Eip712DomainType {
                    name: "time".to_string(),
                    r#type: "uint64".to_string(),
                },
            ],
        );

        let mut message = BTreeMap::new();
        message.insert("hyperliquidChain".to_string(), json!("Mainnet"));
        message.insert(
            "destination".to_string(),
            json!("0x0000000000000000000000000000000000000000"),
        );
        message.insert("amount".to_string(), json!("1"));
        message.insert("time".to_string(), json!(1_716_531_067_000u64));

        let expected = TypedData {
            domain: super::user_signing_domain(42161),
            types,
            primary_type: "HyperliquidTransaction:Withdraw3".to_string(),
            message,
        };

        assert_eq!(typed_data, expected);
    }

    #[test]
    fn serialize_send_asset_action_payload() {
        let action = SendAssetAction {
            action_type: SendAssetActionType::SendAsset,
            hyperliquid_chain: HyperliquidChain::Mainnet,
            signature_chain_id: "0xa4b1".to_string(),
            destination: "0x0000000000000000000000000000000000000000".to_string(),
            source_dex: "".to_string(),
            destination_dex: "spot".to_string(),
            token: "USDC:0".to_string(),
            amount: "12.5".to_string(),
            from_sub_account: "".to_string(),
            nonce: 1_716_531_067_500u64,
        };

        let payload = serde_json::to_value(&action).expect("serialize");
        let expected = serde_json::json!({
            "type": "sendAsset",
            "hyperliquidChain": "Mainnet",
            "signatureChainId": "0xa4b1",
            "destination": "0x0000000000000000000000000000000000000000",
            "sourceDex": "",
            "destinationDex": "spot",
            "token": "USDC:0",
            "amount": "12.5",
            "fromSubAccount": "",
            "nonce": 1_716_531_067_500u64,
        });

        assert_eq!(payload, expected);
    }

    #[test]
    fn send_asset_builds_typed_data() {
        let action = SendAssetAction {
            action_type: SendAssetActionType::SendAsset,
            hyperliquid_chain: HyperliquidChain::Mainnet,
            signature_chain_id: "0xa4b1".to_string(),
            destination: "0x0000000000000000000000000000000000000000".to_string(),
            source_dex: "".to_string(),
            destination_dex: "spot".to_string(),
            token: "USDC:0".to_string(),
            amount: "12.5".to_string(),
            from_sub_account: "".to_string(),
            nonce: 1_716_531_067_500u64,
        };

        let typed_data = build_send_asset_typed_data(&action, 42161);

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
                Eip712DomainType {
                    name: "verifyingContract".to_string(),
                    r#type: "address".to_string(),
                },
            ],
        );
        types.insert(
            "HyperliquidTransaction:SendAsset".to_string(),
            vec![
                Eip712DomainType {
                    name: "hyperliquidChain".to_string(),
                    r#type: "string".to_string(),
                },
                Eip712DomainType {
                    name: "destination".to_string(),
                    r#type: "string".to_string(),
                },
                Eip712DomainType {
                    name: "sourceDex".to_string(),
                    r#type: "string".to_string(),
                },
                Eip712DomainType {
                    name: "destinationDex".to_string(),
                    r#type: "string".to_string(),
                },
                Eip712DomainType {
                    name: "token".to_string(),
                    r#type: "string".to_string(),
                },
                Eip712DomainType {
                    name: "amount".to_string(),
                    r#type: "string".to_string(),
                },
                Eip712DomainType {
                    name: "fromSubAccount".to_string(),
                    r#type: "string".to_string(),
                },
                Eip712DomainType {
                    name: "nonce".to_string(),
                    r#type: "uint64".to_string(),
                },
            ],
        );

        let mut message = BTreeMap::new();
        message.insert("hyperliquidChain".to_string(), json!("Mainnet"));
        message.insert(
            "destination".to_string(),
            json!("0x0000000000000000000000000000000000000000"),
        );
        message.insert("sourceDex".to_string(), json!(""));
        message.insert("destinationDex".to_string(), json!("spot"));
        message.insert("token".to_string(), json!("USDC:0"));
        message.insert("amount".to_string(), json!("12.5"));
        message.insert("fromSubAccount".to_string(), json!(""));
        message.insert("nonce".to_string(), json!(1_716_531_067_500u64));

        let expected = TypedData {
            domain: super::user_signing_domain(42161),
            types,
            primary_type: "HyperliquidTransaction:SendAsset".to_string(),
            message,
        };

        assert_eq!(typed_data, expected);
    }

    #[tokio::test]
    async fn place_order_parses_resting_response() {
        let mut server = Server::new_async().await;
        let wallet = sample_wallet();
        let action = sample_action();
        let nonce = 1_700_000_000_000u64;
        let matcher = setup_request_matcher(&action, &wallet, nonce)
            .await
            .expect("matcher");

        let mock = server
            .mock("POST", "/exchange")
            .match_body(matcher)
            .with_status(200)
            .with_header("content-type", "application/json")
            .with_body(load_fixture("order-resting.json"))
            .create_async()
            .await;

        let exchange = build_client(&server).await;
        let response = exchange
            .place_order(&wallet, action, nonce, None)
            .await
            .expect("resting response");

        assert_eq!(response.action_type, "order");
        assert_eq!(
            response.data,
            PlaceOrderResponse {
                statuses: vec![OrderStatus::Resting {
                    resting: RestingOrder { oid: 123 }
                }]
            }
        );
        mock.assert_async().await;
    }

    #[tokio::test]
    async fn place_order_includes_vault_address() {
        let mut server = Server::new_async().await;
        let wallet = sample_wallet();
        let mut action = sample_action();
        action.builder = Some(BuilderFee {
            builder: "0x0000000000000000000000000000000000000000".to_string(),
            fee: 15,
        });
        let vault_address = VaultAddress::from("0xabc");
        let nonce = 1_700_000_000_789u64;
        let matcher =
            setup_request_matcher_with_vault(&action, &wallet, nonce, Some(vault_address.clone()))
                .await
                .expect("matcher");

        let mock = server
            .mock("POST", "/exchange")
            .match_body(matcher)
            .with_status(200)
            .with_header("content-type", "application/json")
            .with_body(load_fixture("order-resting.json"))
            .create_async()
            .await;

        let exchange = build_client(&server)
            .await
            .with_vault_address(vault_address);
        let response = exchange
            .place_order(&wallet, action, nonce, None)
            .await
            .expect("resting response");

        assert_eq!(response.action_type, "order");
        mock.assert_async().await;
    }

    #[tokio::test]
    async fn place_order_parses_filled_response() {
        let mut server = Server::new_async().await;
        let wallet = sample_wallet();
        let action = sample_action();
        let nonce = 1_700_000_000_123u64;
        let matcher = setup_request_matcher(&action, &wallet, nonce)
            .await
            .expect("matcher");

        let mock = server
            .mock("POST", "/exchange")
            .match_body(matcher)
            .with_status(200)
            .with_header("content-type", "application/json")
            .with_body(load_fixture("order-filled.json"))
            .create_async()
            .await;

        let exchange = build_client(&server).await;
        let response = exchange
            .place_order(&wallet, action, nonce, None)
            .await
            .expect("filled response");

        assert_eq!(response.action_type, "order");
        assert_eq!(
            response.data.statuses,
            vec![OrderStatus::Filled {
                filled: FilledOrder {
                    oid: 456,
                    total_sz: "0.1".to_string(),
                    avg_px: "1890.1".to_string(),
                }
            }]
        );
        mock.assert_async().await;
    }

    #[tokio::test]
    async fn place_order_parses_error_status() {
        let mut server = Server::new_async().await;
        let wallet = sample_wallet();
        let action = sample_action();
        let nonce = 1_700_000_000_456u64;
        let matcher = setup_request_matcher(&action, &wallet, nonce)
            .await
            .expect("matcher");

        let mock = server
            .mock("POST", "/exchange")
            .match_body(matcher)
            .with_status(200)
            .with_header("content-type", "application/json")
            .with_body(load_fixture("order-error.json"))
            .create_async()
            .await;

        let exchange = build_client(&server).await;
        let response = exchange
            .place_order(&wallet, action, nonce, None)
            .await
            .expect("error status response");

        assert_eq!(response.action_type, "order");
        assert_eq!(
            response.data.statuses,
            vec![OrderStatus::Error {
                error: "price out of bounds".to_string()
            }]
        );
        mock.assert_async().await;
    }

    #[tokio::test]
    async fn cancel_orders_parses_success_status() {
        let mut server = Server::new_async().await;
        let wallet = sample_wallet();
        let cancels = vec![CancelOrder { asset: 4, oid: 123 }];
        let action = super::CancelAction {
            action_type: super::CancelActionType::Cancel,
            cancels: cancels.clone(),
        };
        let nonce = 1_700_000_001_000u64;
        let matcher = setup_cancel_matcher(&action, &wallet, nonce)
            .await
            .expect("matcher");

        let mock = server
            .mock("POST", "/exchange")
            .match_body(matcher)
            .with_status(200)
            .with_header("content-type", "application/json")
            .with_body(load_fixture("cancel-success.json"))
            .create_async()
            .await;

        let exchange = build_client(&server).await;
        let response = exchange
            .cancel(&wallet, cancels, nonce, None)
            .await
            .expect("cancel response");

        assert_eq!(response.action_type, "cancel");
        assert_eq!(
            response.data,
            CancelResponse {
                statuses: vec![CancelStatus::Status {
                    status: "success".to_string()
                }]
            }
        );
        mock.assert_async().await;
    }

    #[tokio::test]
    async fn cancel_by_cloid_parses_error_status() {
        let mut server = Server::new_async().await;
        let wallet = sample_wallet();
        let cancels = vec![CancelByCloidOrder {
            asset: 4,
            cloid: Cloid::from("0x1234567890abcdef1234567890abcdef"),
        }];
        let action = super::CancelAction {
            action_type: super::CancelActionType::CancelByCloid,
            cancels: cancels.clone(),
        };
        let nonce = 1_700_000_001_111u64;
        let matcher = setup_cancel_matcher(&action, &wallet, nonce)
            .await
            .expect("matcher");

        let mock = server
            .mock("POST", "/exchange")
            .match_body(matcher)
            .with_status(200)
            .with_header("content-type", "application/json")
            .with_body(load_fixture("cancel-error.json"))
            .create_async()
            .await;

        let exchange = build_client(&server).await;
        let response = exchange
            .cancel_by_cloid(&wallet, cancels, nonce, None)
            .await
            .expect("cancel by cloid response");

        assert_eq!(response.action_type, "cancelByCloid");
        assert_eq!(
            response.data.statuses,
            vec![CancelStatus::Error {
                error: "unknown cloid".to_string()
            }]
        );
        mock.assert_async().await;
    }

    #[tokio::test]
    async fn modify_order_parses_resting_response() {
        let mut server = Server::new_async().await;
        let wallet = sample_wallet();
        let modification = sample_modify_order();
        let action = ModifyAction {
            action_type: ModifyActionType::Modify,
            order: modification,
        };
        let nonce = 1_700_000_003_000u64;
        let matcher = setup_cancel_matcher(&action, &wallet, nonce)
            .await
            .expect("matcher");

        let mock = server
            .mock("POST", "/exchange")
            .match_body(matcher)
            .with_status(200)
            .with_header("content-type", "application/json")
            .with_body(load_fixture("modify-resting.json"))
            .create_async()
            .await;

        let exchange = build_client(&server).await;
        let response = exchange
            .modify_order(&wallet, sample_modify_order(), nonce, None)
            .await
            .expect("modify response");

        assert_eq!(response.action_type, "modify");
        assert_eq!(
            response.data,
            ModifyResponse {
                statuses: vec![OrderStatus::Resting {
                    resting: RestingOrder { oid: 789 }
                }]
            }
        );
        mock.assert_async().await;
    }

    #[tokio::test]
    async fn batch_modify_parses_filled_response() {
        let mut server = Server::new_async().await;
        let wallet = sample_wallet();
        let order = Order {
            asset: 10000,
            is_buy: false,
            price: "25.5".to_string(),
            size: "4".to_string(),
            reduce_only: true,
            order_type: OrderType::Limit(LimitOrderType {
                limit: LimitOrderParams {
                    tif: TimeInForce::Gtc,
                },
            }),
            cloid: None,
        };
        let modification = ModifyOrder {
            oid: None,
            cloid: Some(Cloid::from("0x1234567890abcdef1234567890abcdef")),
            order,
        };
        let action = BatchModifyAction {
            action_type: BatchModifyActionType::BatchModify,
            modifies: vec![modification.clone()],
        };
        let nonce = 1_700_000_003_111u64;
        let matcher = setup_cancel_matcher(&action, &wallet, nonce)
            .await
            .expect("matcher");

        let mock = server
            .mock("POST", "/exchange")
            .match_body(matcher)
            .with_status(200)
            .with_header("content-type", "application/json")
            .with_body(load_fixture("batch-modify-filled.json"))
            .create_async()
            .await;

        let exchange = build_client(&server).await;
        let response = exchange
            .batch_modify(&wallet, vec![modification], nonce, None)
            .await
            .expect("batch modify response");

        assert_eq!(response.action_type, "batchModify");
        assert_eq!(
            response.data.statuses,
            vec![OrderStatus::Filled {
                filled: FilledOrder {
                    oid: 987,
                    total_sz: "0.5".to_string(),
                    avg_px: "1900.0".to_string(),
                }
            }]
        );
        mock.assert_async().await;
    }

    #[tokio::test]
    async fn update_leverage_parses_default_response() {
        let mut server = Server::new_async().await;
        let wallet = sample_wallet();
        let action = UpdateLeverageAction {
            action_type: UpdateLeverageActionType::UpdateLeverage,
            asset: 2,
            is_cross: false,
            leverage: 5,
        };
        let nonce = 1_700_000_004_000u64;
        let matcher = setup_cancel_matcher(&action, &wallet, nonce)
            .await
            .expect("matcher");

        let mock = server
            .mock("POST", "/exchange")
            .match_body(matcher)
            .with_status(200)
            .with_header("content-type", "application/json")
            .with_body(load_fixture("update-leverage.json"))
            .create_async()
            .await;

        let exchange = build_client(&server).await;
        let response = exchange
            .update_leverage(
                &wallet,
                action.asset,
                action.is_cross,
                action.leverage,
                nonce,
                None,
            )
            .await
            .expect("update leverage response");

        assert_eq!(
            response,
            ExchangeDefaultResponse {
                action_type: "default".to_string()
            }
        );
        mock.assert_async().await;
    }

    #[tokio::test]
    async fn update_isolated_margin_parses_default_response() {
        let mut server = Server::new_async().await;
        let wallet = sample_wallet();
        let ntli = ntli_from_usd(1.5).expect("ntli");
        let action = UpdateIsolatedMarginAction {
            action_type: UpdateIsolatedMarginActionType::UpdateIsolatedMargin,
            asset: 3,
            is_buy: true,
            ntli,
        };
        let nonce = 1_700_000_004_111u64;
        let matcher = setup_cancel_matcher(&action, &wallet, nonce)
            .await
            .expect("matcher");

        let mock = server
            .mock("POST", "/exchange")
            .match_body(matcher)
            .with_status(200)
            .with_header("content-type", "application/json")
            .with_body(load_fixture("update-isolated-margin.json"))
            .create_async()
            .await;

        let exchange = build_client(&server).await;
        let response = exchange
            .update_isolated_margin(&wallet, action.asset, action.is_buy, 1.5, nonce, None)
            .await
            .expect("update isolated margin response");

        assert_eq!(
            response,
            ExchangeDefaultResponse {
                action_type: "default".to_string()
            }
        );
        mock.assert_async().await;
    }

    #[tokio::test]
    async fn top_up_isolated_only_margin_parses_default_response() {
        let mut server = Server::new_async().await;
        let wallet = sample_wallet();
        let action = TopUpIsolatedOnlyMarginAction {
            action_type: TopUpIsolatedOnlyMarginActionType::TopUpIsolatedOnlyMargin,
            asset: 6,
            leverage: "4.25".to_string(),
        };
        let nonce = 1_700_000_004_222u64;
        let matcher = setup_cancel_matcher(&action, &wallet, nonce)
            .await
            .expect("matcher");

        let mock = server
            .mock("POST", "/exchange")
            .match_body(matcher)
            .with_status(200)
            .with_header("content-type", "application/json")
            .with_body(load_fixture("top-up-isolated-only-margin.json"))
            .create_async()
            .await;

        let exchange = build_client(&server).await;
        let response = exchange
            .top_up_isolated_only_margin(
                &wallet,
                action.asset,
                action.leverage.clone(),
                nonce,
                None,
            )
            .await
            .expect("top up isolated only margin response");

        assert_eq!(
            response,
            ExchangeDefaultResponse {
                action_type: "default".to_string()
            }
        );
        mock.assert_async().await;
    }

    #[tokio::test]
    async fn usd_send_parses_default_response() {
        let mut server = Server::new_async().await;
        let wallet = sample_wallet();
        let action = UsdSendAction {
            action_type: UsdSendActionType::UsdSend,
            hyperliquid_chain: HyperliquidChain::Mainnet,
            signature_chain_id: "0xa4b1".to_string(),
            destination: "0x0000000000000000000000000000000000000000".to_string(),
            amount: "1".to_string(),
            time: 1_716_531_066_415u64,
        };
        let nonce = action.time;
        let matcher = setup_usd_send_matcher(&action, &wallet, nonce)
            .await
            .expect("matcher");

        let mock = server
            .mock("POST", "/exchange")
            .match_body(matcher)
            .with_status(200)
            .with_header("content-type", "application/json")
            .with_body(load_fixture("usd-send.json"))
            .create_async()
            .await;

        let exchange = build_client(&server).await;
        let response = exchange
            .usd_send(
                &wallet,
                HyperliquidChain::Mainnet,
                "0xa4b1",
                "0x0000000000000000000000000000000000000000"
                    .parse()
                    .expect("destination"),
                "1",
                nonce,
            )
            .await
            .expect("usd send response");

        assert_eq!(
            response,
            ExchangeDefaultResponse {
                action_type: "default".to_string()
            }
        );
        mock.assert_async().await;
    }

    #[tokio::test]
    async fn usd_class_transfer_to_perp_parses_default_response() {
        let mut server = Server::new_async().await;
        let wallet = sample_wallet();
        let subaccount = crate::wallet_address(&wallet);
        let action = UsdClassTransferAction {
            action_type: UsdClassTransferActionType::UsdClassTransfer,
            amount: "12.5".to_string(),
            to_perp: true,
            subaccount: format!("{subaccount:#x}"),
        };
        let nonce = 1_700_000_005_000u64;
        let matcher = setup_cancel_matcher(&action, &wallet, nonce)
            .await
            .expect("matcher");

        let mock = server
            .mock("POST", "/exchange")
            .match_body(matcher)
            .with_status(200)
            .with_header("content-type", "application/json")
            .with_body(load_fixture("usd-class-transfer.json"))
            .create_async()
            .await;

        let exchange = build_client(&server).await;
        let response = exchange
            .usd_class_transfer(&wallet, "12.5", true, nonce, Some(subaccount))
            .await
            .expect("usd class transfer response");

        assert_eq!(
            response,
            ExchangeDefaultResponse {
                action_type: "default".to_string()
            }
        );
        mock.assert_async().await;
    }

    #[tokio::test]
    async fn usd_class_transfer_to_spot_parses_default_response() {
        let mut server = Server::new_async().await;
        let wallet = sample_wallet();
        let subaccount = crate::wallet_address(&wallet);
        let action = UsdClassTransferAction {
            action_type: UsdClassTransferActionType::UsdClassTransfer,
            amount: "4".to_string(),
            to_perp: false,
            subaccount: format!("{subaccount:#x}"),
        };
        let nonce = 1_700_000_005_111u64;
        let matcher = setup_cancel_matcher(&action, &wallet, nonce)
            .await
            .expect("matcher");

        let mock = server
            .mock("POST", "/exchange")
            .match_body(matcher)
            .with_status(200)
            .with_header("content-type", "application/json")
            .with_body(load_fixture("usd-class-transfer.json"))
            .create_async()
            .await;

        let exchange = build_client(&server).await;
        let response = exchange
            .usd_class_transfer(&wallet, "4", false, nonce, Some(subaccount))
            .await
            .expect("usd class transfer response");

        assert_eq!(
            response,
            ExchangeDefaultResponse {
                action_type: "default".to_string()
            }
        );
        mock.assert_async().await;
    }

    #[tokio::test]
    async fn spot_send_parses_default_response() {
        let mut server = Server::new_async().await;
        let wallet = sample_wallet();
        let action = SpotSendAction {
            action_type: SpotSendActionType::SpotSend,
            signature_chain_id: "0xa4b1".to_string(),
            destination: "0x0000000000000000000000000000000000000000".to_string(),
            token: "HYPE:0".to_string(),
            amount: "3".to_string(),
            time: 1_716_531_066_500u64,
        };
        let nonce = action.time;
        let matcher = setup_spot_send_matcher(&action, &wallet, nonce)
            .await
            .expect("matcher");

        let mock = server
            .mock("POST", "/exchange")
            .match_body(matcher)
            .with_status(200)
            .with_header("content-type", "application/json")
            .with_body(load_fixture("spot-send.json"))
            .create_async()
            .await;

        let exchange = build_client(&server).await;
        let response = exchange
            .spot_send(
                &wallet,
                "0xa4b1",
                "0x0000000000000000000000000000000000000000"
                    .parse()
                    .expect("destination"),
                SpotToken::new("HYPE", 0),
                "3",
                nonce,
            )
            .await
            .expect("spot send response");

        assert_eq!(
            response,
            ExchangeDefaultResponse {
                action_type: "default".to_string()
            }
        );
        mock.assert_async().await;
    }

    #[tokio::test]
    async fn withdraw3_parses_default_response() {
        let mut server = Server::new_async().await;
        let wallet = sample_wallet();
        let action = Withdraw3Action {
            action_type: Withdraw3ActionType::Withdraw3,
            hyperliquid_chain: HyperliquidChain::Mainnet,
            signature_chain_id: "0xa4b1".to_string(),
            destination: "0x0000000000000000000000000000000000000000".to_string(),
            amount: "1".to_string(),
            time: 1_716_531_067_000u64,
        };
        let nonce = action.time;
        let matcher = setup_withdraw3_matcher(&action, &wallet, nonce)
            .await
            .expect("matcher");

        let mock = server
            .mock("POST", "/exchange")
            .match_body(matcher)
            .with_status(200)
            .with_header("content-type", "application/json")
            .with_body(load_fixture("withdraw3.json"))
            .create_async()
            .await;

        let exchange = build_client(&server).await;
        let response = exchange
            .withdraw3(
                &wallet,
                HyperliquidChain::Mainnet,
                "0xa4b1",
                "0x0000000000000000000000000000000000000000"
                    .parse()
                    .expect("destination"),
                "1",
                nonce,
            )
            .await
            .expect("withdraw3 response");

        assert_eq!(
            response,
            ExchangeDefaultResponse {
                action_type: "default".to_string()
            }
        );
        mock.assert_async().await;
    }

    #[tokio::test]
    async fn send_asset_parses_default_response() {
        let mut server = Server::new_async().await;
        let wallet = sample_wallet();
        let from_subaccount = crate::wallet_address(&wallet);
        let action = SendAssetAction {
            action_type: SendAssetActionType::SendAsset,
            hyperliquid_chain: HyperliquidChain::Mainnet,
            signature_chain_id: "0xa4b1".to_string(),
            destination: "0x0000000000000000000000000000000000000000".to_string(),
            source_dex: "".to_string(),
            destination_dex: "spot".to_string(),
            token: "USDC:0".to_string(),
            amount: "12.5".to_string(),
            from_sub_account: format!("{from_subaccount:#x}"),
            nonce: 1_716_531_067_500u64,
        };
        let nonce = action.nonce;
        let matcher = setup_send_asset_matcher(&action, &wallet, nonce)
            .await
            .expect("matcher");

        let mock = server
            .mock("POST", "/exchange")
            .match_body(matcher)
            .with_status(200)
            .with_header("content-type", "application/json")
            .with_body(load_fixture("send-asset.json"))
            .create_async()
            .await;

        let exchange = build_client(&server).await;
        let response = exchange
            .send_asset(
                &wallet,
                HyperliquidChain::Mainnet,
                "0xa4b1",
                "0x0000000000000000000000000000000000000000"
                    .parse()
                    .expect("destination"),
                "",
                "spot",
                "USDC:0",
                "12.5",
                Some(from_subaccount),
                nonce,
            )
            .await
            .expect("send asset response");

        assert_eq!(
            response,
            ExchangeDefaultResponse {
                action_type: "default".to_string()
            }
        );
        mock.assert_async().await;
    }

    #[test]
    fn update_leverage_rejects_out_of_range() {
        let leverage = MAX_LEVERAGE + 1;
        let err = super::validate_leverage(leverage).expect_err("expected leverage error");

        match err {
            ExchangeError::InvalidLeverage { leverage, min, max } => {
                assert_eq!(leverage, MAX_LEVERAGE + 1);
                assert_eq!(min, MIN_LEVERAGE);
                assert_eq!(max, MAX_LEVERAGE);
            }
            _ => panic!("unexpected error: {err}"),
        }
    }

    #[test]
    fn ntli_from_usd_rejects_rounding() {
        let err = ntli_from_usd(1.23456789).expect_err("expected precision error");

        match err {
            ExchangeError::InvalidNtliPrecision { amount } => {
                assert_eq!(amount, 1.23456789);
            }
            _ => panic!("unexpected error: {err}"),
        }
    }

    #[test]
    fn send_asset_rejects_non_collateral_for_perp_transfer() {
        let err = super::validate_send_asset_collateral("PURR:0x1", "", "spot")
            .expect_err("expected sendAsset collateral error");

        match err {
            ExchangeError::InvalidSendAssetCollateral { token } => {
                assert_eq!(token, "PURR:0x1");
            }
            _ => panic!("unexpected error: {err}"),
        }
    }
}
