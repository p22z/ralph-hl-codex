mod client;
mod error;
mod exchange;
mod info;
mod models;
mod orders;
mod signing;
mod websocket;
#[cfg(test)]
pub(crate) mod test_utils;

pub use client::{DefaultRetryPolicy, HttpClient, HttpClientConfig, RequestContext, RetryPolicy};
pub use error::{ApiResponse, ApiResult, ApiStatusError, HttpClientError, HttpClientResult};
pub use exchange::{
    BatchModifyAction, BatchModifyActionType, CancelAction, CancelActionType, CancelByCloidOrder,
    CancelOrder, CancelResponse, CancelStatus, ExchangeActionResponse, ExchangeClient,
    ExchangeDefaultResponse, ExchangeError, ExchangeResult, FilledOrder, HyperliquidChain,
    ModifyAction, ModifyActionType, ModifyOrder, ModifyResponse, OrderStatus, PlaceOrderResponse,
    RestingOrder, ScheduleCancelAction, ScheduleCancelActionType, SendAssetAction,
    SendAssetActionType, SpotSendAction, SpotSendActionType, SpotToken,
    TopUpIsolatedOnlyMarginAction, TopUpIsolatedOnlyMarginActionType, UpdateIsolatedMarginAction,
    UpdateIsolatedMarginActionType, UpdateLeverageAction, UpdateLeverageActionType,
    UsdClassTransferAction, UsdClassTransferActionType, UsdSendAction, UsdSendActionType,
    Withdraw3Action, Withdraw3ActionType,
};
pub use info::{
    ActiveAssetDataResponse, AllPerpMetasResponse, FundingHistoryEntry, FundingHistoryResponse,
    InfoClient, InfoError, InfoResult, PerpAssetCtx, PerpAssetPosition,
    PerpClearinghouseStateResponse, PerpDeployAuctionStatusResponse, PerpDexLimits,
    PerpDexLimitsResponse, PerpDexMeta, PerpDexOiCap, PerpDexStatus, PerpDexStatusResponse,
    PerpDexsResponse, PerpFunding, PerpMarginSummary, PerpMarginTier, PerpMetaAndAssetCtxsResponse,
    PerpMetaResponse, PerpMetaUniverse, PerpPosition, PerpsAtOpenInterestCapResponse,
    PredictedFundingEntry, PredictedFundingsResponse, SpotAssetCtx, SpotClearinghouseBalance,
    SpotClearinghouseStateResponse, SpotDeployGasAuction, SpotDeploySpec, SpotDeployState,
    SpotDeployStateResponse, SpotMetaAndAssetCtxsResponse, SpotMetaResponse,
    SpotPairDeployAuctionStatusResponse, SpotTokenDetailsResponse, SpotTokenGenesis, SpotTokenMeta,
    SpotUniverse, UserFundingResponse, UserLedgerDelta, UserLedgerUpdate,
    UserNonFundingLedgerUpdatesResponse,
};
pub use models::{AssetSymbol, Chain, Cloid, VaultAddress};
pub use orders::{
    BuilderFee, LimitOrderParams, LimitOrderType, Order, OrderAction, OrderActionType,
    OrderGrouping, OrderType, TimeInForce, TriggerOrderParams, TriggerOrderType, TriggerType,
};
pub use signing::{
    current_nonce_ms, current_timestamp_ms, hyperliquid_domain, sign_typed_data, unix_timestamp_ms,
    wallet_address, wallet_from_hex, SigningError,
};
pub use websocket::{
    AccountAuth, AccountStreamClient, AccountStreamConnection, AccountStreamMessage,
    AccountSubscription, MarketStreamClient, MarketStreamConnection, MarketStreamMessage,
    MarketSubscription, ReconnectConfig, ResilientAccountStreamConnection,
    ResilientMarketStreamConnection, WebsocketError, WebsocketResult,
};

pub fn healthcheck() -> &'static str {
    "ok"
}
