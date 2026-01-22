use crate::error::HttpClientError;
use crate::HttpClient;
use serde::{Deserialize, Serialize};

const INFO_PATH: &str = "/info";

#[derive(Clone)]
pub struct InfoClient {
    client: HttpClient,
}

impl InfoClient {
    pub fn new(client: HttpClient) -> Self {
        Self { client }
    }

    pub async fn spot_meta(&self) -> InfoResult<SpotMetaResponse> {
        let request = InfoRequest {
            request_type: InfoRequestType::SpotMeta,
        };
        self.client
            .post_json(INFO_PATH, &request)
            .await
            .map_err(InfoError::Http)
    }

    pub async fn spot_meta_and_asset_ctxs(&self) -> InfoResult<SpotMetaAndAssetCtxsResponse> {
        let request = InfoRequest {
            request_type: InfoRequestType::SpotMetaAndAssetCtxs,
        };
        self.client
            .post_json(INFO_PATH, &request)
            .await
            .map_err(InfoError::Http)
    }

    pub async fn spot_clearinghouse_state(
        &self,
        user: impl Into<String>,
    ) -> InfoResult<SpotClearinghouseStateResponse> {
        let request = SpotClearinghouseStateRequest {
            request_type: InfoRequestType::SpotClearinghouseState,
            user: user.into(),
        };
        self.client
            .post_json(INFO_PATH, &request)
            .await
            .map_err(InfoError::Http)
    }

    pub async fn spot_deploy_state(
        &self,
        user: impl Into<String>,
    ) -> InfoResult<SpotDeployStateResponse> {
        let request = SpotDeployStateRequest {
            request_type: InfoRequestType::SpotDeployState,
            user: user.into(),
        };
        self.client
            .post_json(INFO_PATH, &request)
            .await
            .map_err(InfoError::Http)
    }

    pub async fn spot_pair_deploy_auction_status(
        &self,
    ) -> InfoResult<SpotPairDeployAuctionStatusResponse> {
        let request = InfoRequest {
            request_type: InfoRequestType::SpotPairDeployAuctionStatus,
        };
        self.client
            .post_json(INFO_PATH, &request)
            .await
            .map_err(InfoError::Http)
    }

    pub async fn token_details(&self, token_id: u32) -> InfoResult<SpotTokenDetailsResponse> {
        let request = SpotTokenDetailsRequest {
            request_type: InfoRequestType::TokenDetails,
            token_id,
        };
        self.client
            .post_json(INFO_PATH, &request)
            .await
            .map_err(InfoError::Http)
    }

    pub async fn perp_dexs(&self) -> InfoResult<PerpDexsResponse> {
        let request = InfoRequest {
            request_type: InfoRequestType::PerpDexs,
        };
        self.client
            .post_json(INFO_PATH, &request)
            .await
            .map_err(InfoError::Http)
    }

    pub async fn perp_meta(&self, dex: Option<u32>) -> InfoResult<PerpMetaResponse> {
        let request = PerpMetaRequest {
            request_type: InfoRequestType::PerpMeta,
            dex,
        };
        self.client
            .post_json(INFO_PATH, &request)
            .await
            .map_err(InfoError::Http)
    }

    pub async fn perp_meta_and_asset_ctxs(
        &self,
        dex: Option<u32>,
    ) -> InfoResult<PerpMetaAndAssetCtxsResponse> {
        let request = PerpMetaAndAssetCtxsRequest {
            request_type: InfoRequestType::PerpMetaAndAssetCtxs,
            dex,
        };
        self.client
            .post_json(INFO_PATH, &request)
            .await
            .map_err(InfoError::Http)
    }

    pub async fn perp_clearinghouse_state(
        &self,
        user: impl Into<String>,
        dex: Option<u32>,
    ) -> InfoResult<PerpClearinghouseStateResponse> {
        let request = PerpClearinghouseStateRequest {
            request_type: InfoRequestType::PerpClearinghouseState,
            user: user.into(),
            dex,
        };
        self.client
            .post_json(INFO_PATH, &request)
            .await
            .map_err(InfoError::Http)
    }

    pub async fn user_funding(
        &self,
        user: impl Into<String>,
        start_time: u64,
        end_time: Option<u64>,
    ) -> InfoResult<UserFundingResponse> {
        let request = UserFundingRequest {
            request_type: InfoRequestType::UserFunding,
            user: user.into(),
            start_time,
            end_time,
        };
        self.client
            .post_json(INFO_PATH, &request)
            .await
            .map_err(InfoError::Http)
    }

    pub async fn user_non_funding_ledger_updates(
        &self,
        user: impl Into<String>,
        start_time: u64,
        end_time: Option<u64>,
    ) -> InfoResult<UserNonFundingLedgerUpdatesResponse> {
        let request = UserNonFundingLedgerUpdatesRequest {
            request_type: InfoRequestType::UserNonFundingLedgerUpdates,
            user: user.into(),
            start_time,
            end_time,
        };
        self.client
            .post_json(INFO_PATH, &request)
            .await
            .map_err(InfoError::Http)
    }

    pub async fn funding_history(
        &self,
        coin: impl Into<String>,
        start_time: u64,
        end_time: Option<u64>,
    ) -> InfoResult<FundingHistoryResponse> {
        let request = FundingHistoryRequest {
            request_type: InfoRequestType::FundingHistory,
            coin: coin.into(),
            start_time,
            end_time,
        };
        self.client
            .post_json(INFO_PATH, &request)
            .await
            .map_err(InfoError::Http)
    }

    pub async fn predicted_fundings(&self) -> InfoResult<PredictedFundingsResponse> {
        let request = InfoRequest {
            request_type: InfoRequestType::PredictedFundings,
        };
        self.client
            .post_json(INFO_PATH, &request)
            .await
            .map_err(InfoError::Http)
    }

    pub async fn perps_at_open_interest_cap(
        &self,
        dex: Option<u32>,
    ) -> InfoResult<PerpsAtOpenInterestCapResponse> {
        let request = PerpsAtOpenInterestCapRequest {
            request_type: InfoRequestType::PerpsAtOpenInterestCap,
            dex,
        };
        self.client
            .post_json(INFO_PATH, &request)
            .await
            .map_err(InfoError::Http)
    }

    pub async fn perp_deploy_auction_status(&self) -> InfoResult<PerpDeployAuctionStatusResponse> {
        let request = InfoRequest {
            request_type: InfoRequestType::PerpDeployAuctionStatus,
        };
        self.client
            .post_json(INFO_PATH, &request)
            .await
            .map_err(InfoError::Http)
    }

    pub async fn active_asset_data(
        &self,
        user: impl Into<String>,
        coin: impl Into<String>,
    ) -> InfoResult<ActiveAssetDataResponse> {
        let request = ActiveAssetDataRequest {
            request_type: InfoRequestType::ActiveAssetData,
            user: user.into(),
            coin: coin.into(),
        };
        self.client
            .post_json(INFO_PATH, &request)
            .await
            .map_err(InfoError::Http)
    }

    pub async fn perp_dex_limits(&self) -> InfoResult<PerpDexLimitsResponse> {
        let request = InfoRequest {
            request_type: InfoRequestType::PerpDexLimits,
        };
        self.client
            .post_json(INFO_PATH, &request)
            .await
            .map_err(InfoError::Http)
    }

    pub async fn perp_dex_status(&self) -> InfoResult<PerpDexStatusResponse> {
        let request = InfoRequest {
            request_type: InfoRequestType::PerpDexStatus,
        };
        self.client
            .post_json(INFO_PATH, &request)
            .await
            .map_err(InfoError::Http)
    }

    pub async fn all_perp_metas(&self) -> InfoResult<AllPerpMetasResponse> {
        let request = InfoRequest {
            request_type: InfoRequestType::AllPerpMetas,
        };
        self.client
            .post_json(INFO_PATH, &request)
            .await
            .map_err(InfoError::Http)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
struct InfoRequest {
    #[serde(rename = "type")]
    request_type: InfoRequestType,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
enum InfoRequestType {
    #[serde(rename = "spotMeta")]
    SpotMeta,
    #[serde(rename = "spotMetaAndAssetCtxs")]
    SpotMetaAndAssetCtxs,
    #[serde(rename = "spotClearinghouseState")]
    SpotClearinghouseState,
    #[serde(rename = "spotDeployState")]
    SpotDeployState,
    #[serde(rename = "spotPairDeployAuctionStatus")]
    SpotPairDeployAuctionStatus,
    #[serde(rename = "tokenDetails")]
    TokenDetails,
    #[serde(rename = "perpDexs")]
    PerpDexs,
    #[serde(rename = "meta")]
    PerpMeta,
    #[serde(rename = "metaAndAssetCtxs")]
    PerpMetaAndAssetCtxs,
    #[serde(rename = "clearinghouseState")]
    PerpClearinghouseState,
    #[serde(rename = "userFunding")]
    UserFunding,
    #[serde(rename = "userNonFundingLedgerUpdates")]
    UserNonFundingLedgerUpdates,
    #[serde(rename = "fundingHistory")]
    FundingHistory,
    #[serde(rename = "predictedFundings")]
    PredictedFundings,
    #[serde(rename = "perpsAtOpenInterestCap")]
    PerpsAtOpenInterestCap,
    #[serde(rename = "perpDeployAuctionStatus")]
    PerpDeployAuctionStatus,
    #[serde(rename = "activeAssetData")]
    ActiveAssetData,
    #[serde(rename = "perpDexLimits")]
    PerpDexLimits,
    #[serde(rename = "perpDexStatus")]
    PerpDexStatus,
    #[serde(rename = "allPerpMetas")]
    AllPerpMetas,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
struct SpotClearinghouseStateRequest {
    #[serde(rename = "type")]
    request_type: InfoRequestType,
    user: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
struct SpotDeployStateRequest {
    #[serde(rename = "type")]
    request_type: InfoRequestType,
    user: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
struct SpotTokenDetailsRequest {
    #[serde(rename = "type")]
    request_type: InfoRequestType,
    token_id: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
struct PerpMetaRequest {
    #[serde(rename = "type")]
    request_type: InfoRequestType,
    #[serde(skip_serializing_if = "Option::is_none")]
    dex: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
struct PerpMetaAndAssetCtxsRequest {
    #[serde(rename = "type")]
    request_type: InfoRequestType,
    #[serde(skip_serializing_if = "Option::is_none")]
    dex: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
struct PerpClearinghouseStateRequest {
    #[serde(rename = "type")]
    request_type: InfoRequestType,
    user: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    dex: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
struct UserFundingRequest {
    #[serde(rename = "type")]
    request_type: InfoRequestType,
    user: String,
    start_time: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    end_time: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
struct UserNonFundingLedgerUpdatesRequest {
    #[serde(rename = "type")]
    request_type: InfoRequestType,
    user: String,
    start_time: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    end_time: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
struct FundingHistoryRequest {
    #[serde(rename = "type")]
    request_type: InfoRequestType,
    coin: String,
    start_time: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    end_time: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
struct PerpsAtOpenInterestCapRequest {
    #[serde(rename = "type")]
    request_type: InfoRequestType,
    #[serde(skip_serializing_if = "Option::is_none")]
    dex: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
struct ActiveAssetDataRequest {
    #[serde(rename = "type")]
    request_type: InfoRequestType,
    user: String,
    coin: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpotMetaResponse {
    pub tokens: Vec<SpotTokenMeta>,
    pub universe: Vec<SpotUniverse>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpotMetaAndAssetCtxsResponse(pub SpotMetaResponse, pub Vec<SpotAssetCtx>);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpotClearinghouseStateResponse {
    pub balances: Vec<SpotClearinghouseBalance>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpotDeployStateResponse {
    pub states: Vec<SpotDeployState>,
    pub gas_auction: SpotDeployGasAuction,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpotDeployState {
    pub token: u32,
    pub spec: SpotDeploySpec,
    pub full_name: String,
    pub spots: Vec<u32>,
    pub max_supply: u64,
    pub hyperliquidity_genesis_balance: String,
    pub total_genesis_balance_wei: String,
    pub user_genesis_balances: Vec<(String, String)>,
    pub existing_token_genesis_balances: Vec<(u32, String)>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpotDeploySpec {
    pub name: String,
    pub sz_decimals: u32,
    pub wei_decimals: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpotDeployGasAuction {
    pub start_time_seconds: u64,
    pub duration_seconds: u64,
    pub start_gas: String,
    pub current_gas: Option<String>,
    pub end_gas: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpotPairDeployAuctionStatusResponse {
    pub start_time_seconds: u64,
    pub duration_seconds: u64,
    pub start_gas: String,
    pub current_gas: Option<String>,
    pub end_gas: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpotTokenDetailsResponse {
    pub token_id: u32,
    pub name: String,
    pub sz_decimals: u32,
    pub wei_decimals: u32,
    pub max_supply: String,
    pub total_supply: String,
    pub circulating_supply: String,
    pub mark_px: String,
    pub mid_px: String,
    pub prev_day_px: String,
    pub genesis: SpotTokenGenesis,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpotTokenGenesis {
    pub hyperliquidity_genesis_balance: String,
    pub total_genesis_balance_wei: String,
    pub user_genesis_balances: Vec<(String, String)>,
    pub existing_token_genesis_balances: Vec<(u32, String)>,
}

pub type PerpDexsResponse = Vec<Option<PerpDexMeta>>;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PerpDexMeta {
    pub dex_id: u32,
    pub name: String,
    pub chain: String,
    pub is_testnet: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PerpMetaResponse {
    pub universe: Vec<PerpMetaUniverse>,
    pub margin_tables: Vec<Vec<PerpMarginTier>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PerpMetaAndAssetCtxsResponse(pub PerpMetaResponse, pub Vec<PerpAssetCtx>);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PerpClearinghouseStateResponse {
    pub asset_positions: Vec<PerpAssetPosition>,
    pub margin_summary: PerpMarginSummary,
    pub cross_margin_summary: PerpMarginSummary,
    pub withdrawable: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PerpAssetPosition {
    #[serde(rename = "type")]
    pub position_type: String,
    pub position: PerpPosition,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PerpPosition {
    pub coin: String,
    pub szi: String,
    pub entry_px: String,
    pub mark_px: String,
    pub position_value: String,
    pub unrealized_pnl: String,
    pub return_on_equity: String,
    pub liquidation_px: String,
    pub margin_used: String,
    pub max_leverage: String,
    pub leverage: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PerpMarginSummary {
    pub account_value: String,
    pub total_margin_used: String,
    pub total_ntl_pos: String,
    pub total_raw_usd: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PerpMetaUniverse {
    pub name: String,
    pub sz_decimals: u32,
    pub max_leverage: u32,
    pub only_isolated: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PerpMarginTier {
    pub max_leverage: u32,
    pub initial_margin: String,
    pub maintenance_margin: String,
    pub max_notional_value: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PerpAssetCtx {
    pub coin: String,
    pub mark_px: String,
    pub mid_px: String,
    pub oracle_px: String,
    pub prev_day_px: String,
    pub day_ntl_vlm: String,
    pub open_interest: String,
    pub funding: PerpFunding,
    pub impact_pxs: Vec<String>,
    pub premium: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PerpFunding {
    pub funding_rate: String,
    pub next_funding_time: u64,
}

pub type UserFundingResponse = Vec<UserLedgerUpdate>;
pub type UserNonFundingLedgerUpdatesResponse = Vec<UserLedgerUpdate>;

pub type FundingHistoryResponse = Vec<FundingHistoryEntry>;
pub type PredictedFundingsResponse = Vec<PredictedFundingEntry>;
pub type PerpsAtOpenInterestCapResponse = Vec<String>;
pub type PerpDexLimitsResponse = Vec<PerpDexLimits>;
pub type PerpDexStatusResponse = Vec<PerpDexStatus>;
pub type AllPerpMetasResponse = Vec<PerpMetaResponse>;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PerpDeployAuctionStatusResponse {
    pub start_time_seconds: u64,
    pub duration_seconds: u64,
    pub start_gas: String,
    pub current_gas: Option<String>,
    pub end_gas: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PerpDexLimits {
    pub dex_id: u32,
    pub oi_caps: Vec<PerpDexOiCap>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PerpDexOiCap {
    pub coin: String,
    pub cap: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PerpDexStatus {
    pub dex_id: u32,
    pub net_deposits: String,
    pub is_active: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActiveAssetDataResponse {
    pub leverage: String,
    #[serde(rename = "maxTradeSzs")]
    pub max_trade_szs: Vec<String>,
    pub available_to_trade: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UserLedgerUpdate {
    pub delta: UserLedgerDelta,
    pub hash: String,
    pub time: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UserLedgerDelta {
    #[serde(rename = "type")]
    pub delta_type: String,
    pub coin: Option<String>,
    pub usdc: Option<String>,
    pub szi: Option<String>,
    pub funding_rate: Option<String>,
    pub n_samples: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FundingHistoryEntry {
    pub coin: String,
    pub funding_rate: String,
    pub time: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PredictedFundingEntry {
    pub dex: u32,
    pub coin: String,
    pub funding_rate: String,
    pub premium: String,
    pub next_funding_time: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpotClearinghouseBalance {
    pub coin: String,
    pub total: String,
    pub hold: String,
    pub entry_ntl: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpotAssetCtx {
    pub coin: String,
    pub mark_px: String,
    pub mid_px: String,
    pub prev_day_px: String,
    pub circulating_supply: Option<String>,
    pub total_supply: Option<String>,
    pub total_holdings: Option<String>,
    pub day_ntl_vlm: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpotTokenMeta {
    pub name: String,
    pub token_id: u32,
    pub sz_decimals: u32,
    pub wei_decimals: u32,
    pub is_canonical: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpotUniverse {
    pub name: String,
    pub tokens: Vec<u32>,
    pub index: u32,
    pub is_canonical: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum InfoError {
    #[error("http error: {0}")]
    Http(#[from] HttpClientError),
}

pub type InfoResult<T> = Result<T, InfoError>;

#[cfg(test)]
mod tests {
    use super::{
        ActiveAssetDataResponse, AllPerpMetasResponse, FundingHistoryResponse, InfoClient,
        PerpClearinghouseStateResponse, PerpDeployAuctionStatusResponse, PerpDexLimitsResponse,
        PerpDexStatusResponse, PerpDexsResponse, PerpMetaAndAssetCtxsResponse, PerpMetaResponse,
        PerpsAtOpenInterestCapResponse, PredictedFundingsResponse, SpotClearinghouseStateResponse,
        SpotDeployStateResponse, SpotMetaAndAssetCtxsResponse, SpotMetaResponse,
        SpotPairDeployAuctionStatusResponse, SpotTokenDetailsResponse, UserFundingResponse,
        UserNonFundingLedgerUpdatesResponse,
    };
    use crate::test_utils::load_fixture;
    use crate::{HttpClient, HttpClientConfig};
    use mockito::{Matcher, Server};

    async fn build_client(server: &Server) -> InfoClient {
        let client = HttpClient::new(HttpClientConfig::new(server.url())).expect("client builds");
        InfoClient::new(client)
    }

    #[tokio::test]
    async fn spot_meta_deserializes_response() {
        let mut server = Server::new_async().await;
        let mock = server
            .mock("POST", "/info")
            .match_body(Matcher::PartialJson(serde_json::json!({
                "type": "spotMeta"
            })))
            .with_status(200)
            .with_header("content-type", "application/json")
            .with_body(load_fixture("spot-meta.json"))
            .create_async()
            .await;

        let client = build_client(&server).await;
        let response = client.spot_meta().await.expect("spot meta response");

        let expected: SpotMetaResponse =
            serde_json::from_str(&load_fixture("spot-meta.json")).expect("fixture deserializes");
        assert_eq!(response, expected);
        mock.assert_async().await;
    }

    #[tokio::test]
    async fn spot_meta_and_asset_ctxs_deserializes_response() {
        let mut server = Server::new_async().await;
        let mock = server
            .mock("POST", "/info")
            .match_body(Matcher::PartialJson(serde_json::json!({
                "type": "spotMetaAndAssetCtxs"
            })))
            .with_status(200)
            .with_header("content-type", "application/json")
            .with_body(load_fixture("spot-meta-and-asset-ctxs.json"))
            .create_async()
            .await;

        let client = build_client(&server).await;
        let response = client
            .spot_meta_and_asset_ctxs()
            .await
            .expect("spot meta and asset ctxs response");

        let expected: SpotMetaAndAssetCtxsResponse =
            serde_json::from_str(&load_fixture("spot-meta-and-asset-ctxs.json"))
                .expect("fixture deserializes");
        assert_eq!(response, expected);
        mock.assert_async().await;
    }

    #[tokio::test]
    async fn spot_clearinghouse_state_deserializes_response() {
        let mut server = Server::new_async().await;
        let mock = server
            .mock("POST", "/info")
            .match_body(Matcher::PartialJson(serde_json::json!({
                "type": "spotClearinghouseState",
                "user": "0x42"
            })))
            .with_status(200)
            .with_header("content-type", "application/json")
            .with_body(load_fixture("spot-clearinghouse-state.json"))
            .create_async()
            .await;

        let client = build_client(&server).await;
        let response = client
            .spot_clearinghouse_state("0x42")
            .await
            .expect("spot clearinghouse state response");

        let expected: SpotClearinghouseStateResponse =
            serde_json::from_str(&load_fixture("spot-clearinghouse-state.json"))
                .expect("fixture deserializes");
        assert_eq!(response, expected);
        mock.assert_async().await;
    }

    #[tokio::test]
    async fn spot_deploy_state_deserializes_response() {
        let mut server = Server::new_async().await;
        let mock = server
            .mock("POST", "/info")
            .match_body(Matcher::PartialJson(serde_json::json!({
                "type": "spotDeployState",
                "user": "0xabc"
            })))
            .with_status(200)
            .with_header("content-type", "application/json")
            .with_body(load_fixture("spot-deploy-state.json"))
            .create_async()
            .await;

        let client = build_client(&server).await;
        let response = client
            .spot_deploy_state("0xabc")
            .await
            .expect("spot deploy state response");

        let expected: SpotDeployStateResponse =
            serde_json::from_str(&load_fixture("spot-deploy-state.json"))
                .expect("fixture deserializes");
        assert_eq!(response, expected);
        mock.assert_async().await;
    }

    #[tokio::test]
    async fn spot_pair_deploy_auction_status_deserializes_response() {
        let mut server = Server::new_async().await;
        let mock = server
            .mock("POST", "/info")
            .match_body(Matcher::PartialJson(serde_json::json!({
                "type": "spotPairDeployAuctionStatus"
            })))
            .with_status(200)
            .with_header("content-type", "application/json")
            .with_body(load_fixture("spot-pair-deploy-auction-status.json"))
            .create_async()
            .await;

        let client = build_client(&server).await;
        let response = client
            .spot_pair_deploy_auction_status()
            .await
            .expect("spot pair deploy auction status response");

        let expected: SpotPairDeployAuctionStatusResponse =
            serde_json::from_str(&load_fixture("spot-pair-deploy-auction-status.json"))
                .expect("fixture deserializes");
        assert_eq!(response, expected);
        mock.assert_async().await;
    }

    #[tokio::test]
    async fn token_details_deserializes_response() {
        let mut server = Server::new_async().await;
        let mock = server
            .mock("POST", "/info")
            .match_body(Matcher::PartialJson(serde_json::json!({
                "type": "tokenDetails",
                "tokenId": 12
            })))
            .with_status(200)
            .with_header("content-type", "application/json")
            .with_body(load_fixture("spot-token-details.json"))
            .create_async()
            .await;

        let client = build_client(&server).await;
        let response = client
            .token_details(12)
            .await
            .expect("token details response");

        let expected: SpotTokenDetailsResponse =
            serde_json::from_str(&load_fixture("spot-token-details.json"))
                .expect("fixture deserializes");
        assert_eq!(response, expected);
        mock.assert_async().await;
    }

    #[tokio::test]
    async fn perp_dexs_deserializes_response() {
        let mut server = Server::new_async().await;
        let mock = server
            .mock("POST", "/info")
            .match_body(Matcher::PartialJson(serde_json::json!({
                "type": "perpDexs"
            })))
            .with_status(200)
            .with_header("content-type", "application/json")
            .with_body(load_fixture("perp-dexs.json"))
            .create_async()
            .await;

        let client = build_client(&server).await;
        let response = client.perp_dexs().await.expect("perp dexs response");

        let expected: PerpDexsResponse =
            serde_json::from_str(&load_fixture("perp-dexs.json")).expect("fixture deserializes");
        assert_eq!(response, expected);
        mock.assert_async().await;
    }

    #[tokio::test]
    async fn perp_meta_deserializes_response() {
        let mut server = Server::new_async().await;
        let mock = server
            .mock("POST", "/info")
            .match_body(Matcher::PartialJson(serde_json::json!({
                "type": "meta",
                "dex": 1
            })))
            .with_status(200)
            .with_header("content-type", "application/json")
            .with_body(load_fixture("perp-meta.json"))
            .create_async()
            .await;

        let client = build_client(&server).await;
        let response = client.perp_meta(Some(1)).await.expect("perp meta response");

        let expected: PerpMetaResponse =
            serde_json::from_str(&load_fixture("perp-meta.json")).expect("fixture deserializes");
        assert_eq!(response, expected);
        mock.assert_async().await;
    }

    #[tokio::test]
    async fn perp_meta_and_asset_ctxs_deserializes_response() {
        let mut server = Server::new_async().await;
        let mock = server
            .mock("POST", "/info")
            .match_body(Matcher::PartialJson(serde_json::json!({
                "type": "metaAndAssetCtxs",
                "dex": 1
            })))
            .with_status(200)
            .with_header("content-type", "application/json")
            .with_body(load_fixture("perp-meta-and-asset-ctxs.json"))
            .create_async()
            .await;

        let client = build_client(&server).await;
        let response = client
            .perp_meta_and_asset_ctxs(Some(1))
            .await
            .expect("perp meta and asset ctxs response");

        let expected: PerpMetaAndAssetCtxsResponse =
            serde_json::from_str(&load_fixture("perp-meta-and-asset-ctxs.json"))
                .expect("fixture deserializes");
        assert_eq!(response, expected);
        mock.assert_async().await;
    }

    #[tokio::test]
    async fn perp_meta_and_asset_ctxs_handles_second_dex() {
        let mut server = Server::new_async().await;
        let mock = server
            .mock("POST", "/info")
            .match_body(Matcher::PartialJson(serde_json::json!({
                "type": "metaAndAssetCtxs",
                "dex": 2
            })))
            .with_status(200)
            .with_header("content-type", "application/json")
            .with_body(load_fixture("perp-meta-and-asset-ctxs-dex2.json"))
            .create_async()
            .await;

        let client = build_client(&server).await;
        let response = client
            .perp_meta_and_asset_ctxs(Some(2))
            .await
            .expect("perp meta and asset ctxs response");

        let expected: PerpMetaAndAssetCtxsResponse =
            serde_json::from_str(&load_fixture("perp-meta-and-asset-ctxs-dex2.json"))
                .expect("fixture deserializes");
        assert_eq!(response, expected);
        mock.assert_async().await;
    }

    #[tokio::test]
    async fn perp_clearinghouse_state_deserializes_response() {
        let mut server = Server::new_async().await;
        let mock = server
            .mock("POST", "/info")
            .match_body(Matcher::PartialJson(serde_json::json!({
                "type": "clearinghouseState",
                "user": "0xabc",
                "dex": 2
            })))
            .with_status(200)
            .with_header("content-type", "application/json")
            .with_body(load_fixture("perp-clearinghouse-state.json"))
            .create_async()
            .await;

        let client = build_client(&server).await;
        let response = client
            .perp_clearinghouse_state("0xabc", Some(2))
            .await
            .expect("perp clearinghouse state response");

        let expected: PerpClearinghouseStateResponse =
            serde_json::from_str(&load_fixture("perp-clearinghouse-state.json"))
                .expect("fixture deserializes");
        assert_eq!(response, expected);
        mock.assert_async().await;
    }

    #[tokio::test]
    async fn user_funding_deserializes_response() {
        let mut server = Server::new_async().await;
        let mock = server
            .mock("POST", "/info")
            .match_body(Matcher::PartialJson(serde_json::json!({
                "type": "userFunding",
                "user": "0xabc",
                "startTime": 1681222250000_u64,
                "endTime": 1681222260000_u64
            })))
            .with_status(200)
            .with_header("content-type", "application/json")
            .with_body(load_fixture("user-funding.json"))
            .create_async()
            .await;

        let client = build_client(&server).await;
        let response = client
            .user_funding("0xabc", 1681222250000, Some(1681222260000))
            .await
            .expect("user funding response");

        let expected: UserFundingResponse =
            serde_json::from_str(&load_fixture("user-funding.json")).expect("fixture deserializes");
        assert_eq!(response, expected);
        mock.assert_async().await;
    }

    #[tokio::test]
    async fn user_non_funding_ledger_updates_deserializes_response() {
        let mut server = Server::new_async().await;
        let mock = server
            .mock("POST", "/info")
            .match_body(Matcher::PartialJson(serde_json::json!({
                "type": "userNonFundingLedgerUpdates",
                "user": "0xdef",
                "startTime": 1681222250000_u64
            })))
            .with_status(200)
            .with_header("content-type", "application/json")
            .with_body(load_fixture("user-non-funding-ledger-updates.json"))
            .create_async()
            .await;

        let client = build_client(&server).await;
        let response = client
            .user_non_funding_ledger_updates("0xdef", 1681222250000, None)
            .await
            .expect("user non-funding ledger updates response");

        let expected: UserNonFundingLedgerUpdatesResponse =
            serde_json::from_str(&load_fixture("user-non-funding-ledger-updates.json"))
                .expect("fixture deserializes");
        assert_eq!(response, expected);
        mock.assert_async().await;
    }

    #[tokio::test]
    async fn funding_history_deserializes_response() {
        let mut server = Server::new_async().await;
        let mock = server
            .mock("POST", "/info")
            .match_body(Matcher::PartialJson(serde_json::json!({
                "type": "fundingHistory",
                "coin": "ETH",
                "startTime": 1681222250000_u64,
                "endTime": 1681225850000_u64
            })))
            .with_status(200)
            .with_header("content-type", "application/json")
            .with_body(load_fixture("funding-history.json"))
            .create_async()
            .await;

        let client = build_client(&server).await;
        let response = client
            .funding_history("ETH", 1681222250000, Some(1681225850000))
            .await
            .expect("funding history response");

        let expected: FundingHistoryResponse =
            serde_json::from_str(&load_fixture("funding-history.json"))
                .expect("fixture deserializes");
        assert_eq!(response, expected);
        mock.assert_async().await;
    }

    #[tokio::test]
    async fn predicted_fundings_deserializes_response() {
        let mut server = Server::new_async().await;
        let mock = server
            .mock("POST", "/info")
            .match_body(Matcher::PartialJson(serde_json::json!({
                "type": "predictedFundings"
            })))
            .with_status(200)
            .with_header("content-type", "application/json")
            .with_body(load_fixture("predicted-fundings.json"))
            .create_async()
            .await;

        let client = build_client(&server).await;
        let response = client
            .predicted_fundings()
            .await
            .expect("predicted fundings response");

        let expected: PredictedFundingsResponse =
            serde_json::from_str(&load_fixture("predicted-fundings.json"))
                .expect("fixture deserializes");
        assert_eq!(response, expected);
        mock.assert_async().await;
    }

    #[tokio::test]
    async fn perps_at_open_interest_cap_deserializes_response() {
        let mut server = Server::new_async().await;
        let mock = server
            .mock("POST", "/info")
            .match_body(Matcher::PartialJson(serde_json::json!({
                "type": "perpsAtOpenInterestCap",
                "dex": 4
            })))
            .with_status(200)
            .with_header("content-type", "application/json")
            .with_body(load_fixture("perps-at-open-interest-cap.json"))
            .create_async()
            .await;

        let client = build_client(&server).await;
        let response = client
            .perps_at_open_interest_cap(Some(4))
            .await
            .expect("perps at open interest cap response");

        let expected: PerpsAtOpenInterestCapResponse =
            serde_json::from_str(&load_fixture("perps-at-open-interest-cap.json"))
                .expect("fixture deserializes");
        assert_eq!(response, expected);
        mock.assert_async().await;
    }

    #[tokio::test]
    async fn perp_deploy_auction_status_deserializes_response() {
        let mut server = Server::new_async().await;
        let mock = server
            .mock("POST", "/info")
            .match_body(Matcher::PartialJson(serde_json::json!({
                "type": "perpDeployAuctionStatus"
            })))
            .with_status(200)
            .with_header("content-type", "application/json")
            .with_body(load_fixture("perp-deploy-auction-status.json"))
            .create_async()
            .await;

        let client = build_client(&server).await;
        let response = client
            .perp_deploy_auction_status()
            .await
            .expect("perp deploy auction status response");

        let expected: PerpDeployAuctionStatusResponse =
            serde_json::from_str(&load_fixture("perp-deploy-auction-status.json"))
                .expect("fixture deserializes");
        assert_eq!(response, expected);
        mock.assert_async().await;
    }

    #[tokio::test]
    async fn active_asset_data_deserializes_response() {
        let mut server = Server::new_async().await;
        let mock = server
            .mock("POST", "/info")
            .match_body(Matcher::PartialJson(serde_json::json!({
                "type": "activeAssetData",
                "user": "0xabc",
                "coin": "ETH"
            })))
            .with_status(200)
            .with_header("content-type", "application/json")
            .with_body(load_fixture("active-asset-data.json"))
            .create_async()
            .await;

        let client = build_client(&server).await;
        let response = client
            .active_asset_data("0xabc", "ETH")
            .await
            .expect("active asset data response");

        let expected: ActiveAssetDataResponse =
            serde_json::from_str(&load_fixture("active-asset-data.json"))
                .expect("fixture deserializes");
        assert_eq!(response, expected);
        mock.assert_async().await;
    }

    #[tokio::test]
    async fn perp_dex_limits_deserializes_response() {
        let mut server = Server::new_async().await;
        let mock = server
            .mock("POST", "/info")
            .match_body(Matcher::PartialJson(serde_json::json!({
                "type": "perpDexLimits"
            })))
            .with_status(200)
            .with_header("content-type", "application/json")
            .with_body(load_fixture("perp-dex-limits.json"))
            .create_async()
            .await;

        let client = build_client(&server).await;
        let response = client
            .perp_dex_limits()
            .await
            .expect("perp dex limits response");

        let expected: PerpDexLimitsResponse =
            serde_json::from_str(&load_fixture("perp-dex-limits.json"))
                .expect("fixture deserializes");
        assert_eq!(response, expected);
        mock.assert_async().await;
    }

    #[tokio::test]
    async fn perp_dex_status_deserializes_response() {
        let mut server = Server::new_async().await;
        let mock = server
            .mock("POST", "/info")
            .match_body(Matcher::PartialJson(serde_json::json!({
                "type": "perpDexStatus"
            })))
            .with_status(200)
            .with_header("content-type", "application/json")
            .with_body(load_fixture("perp-dex-status.json"))
            .create_async()
            .await;

        let client = build_client(&server).await;
        let response = client
            .perp_dex_status()
            .await
            .expect("perp dex status response");

        let expected: PerpDexStatusResponse =
            serde_json::from_str(&load_fixture("perp-dex-status.json"))
                .expect("fixture deserializes");
        assert_eq!(response, expected);
        mock.assert_async().await;
    }

    #[tokio::test]
    async fn all_perp_metas_deserializes_response() {
        let mut server = Server::new_async().await;
        let mock = server
            .mock("POST", "/info")
            .match_body(Matcher::PartialJson(serde_json::json!({
                "type": "allPerpMetas"
            })))
            .with_status(200)
            .with_header("content-type", "application/json")
            .with_body(load_fixture("all-perp-metas.json"))
            .create_async()
            .await;

        let client = build_client(&server).await;
        let response = client
            .all_perp_metas()
            .await
            .expect("all perp metas response");

        let expected: AllPerpMetasResponse =
            serde_json::from_str(&load_fixture("all-perp-metas.json"))
                .expect("fixture deserializes");
        assert_eq!(response, expected);
        mock.assert_async().await;
    }
}
