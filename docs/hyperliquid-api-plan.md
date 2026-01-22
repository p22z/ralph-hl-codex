# Hyperliquid SDK Coverage Plan

## Goals
- Capture HTTP and websocket surfaces that the SDK must cover.
- Document signing/auth requirements and common parameters.
- Enumerate deliverables for SDK, tests, examples, and demo UI.

## HTTP API Surfaces

### Exchange actions (POST /exchange)
- order, cancel, cancelByCloid, scheduleCancel, modify, batchModify
- updateLeverage, updateIsolatedMargin, topUpIsolatedOnlyMargin
- usdSend, spotSend, withdraw3, usdClassTransfer, sendAsset
- Shared fields: nonce, signature, vaultAddress, subaccount, builderFee

### Info endpoints (POST /info)

Spot info
- spotMeta
- spotMetaAndAssetCtxs
- spotClearinghouseState
- spotDeployState
- spotPairDeployAuctionStatus
- tokenDetails

Perp info
- perpDexs
- meta
- metaAndAssetCtxs
- clearinghouseState
- userFunding
- userNonFundingLedgerUpdates
- fundingHistory
- predictedFundings
- perpsAtOpenInterestCap
- perpDeployAuctionStatus
- activeAssetData
- perpDexLimits
- perpDexStatus
- allPerpMetas

## Websocket Surfaces

Market streams
- trades, orderbook, tickers

Account streams
- orders, fills, margin updates

Reliability
- ping/pong heartbeats
- reconnect with resubscription and backoff

## Security and Signing Requirements

Signing
- EIP-712 typed data signing for exchange actions
- Standardized domain fields: chainId, verifyingContract
- Deterministic payload ordering to match signing examples

Timing and nonce
- Nonce is required for exchange actions
- Timestamp or nonce helpers must support millisecond precision

Identity and routing
- Support vaultAddress and subaccount where available
- Support builder fee fields for order-related actions

## SDK Deliverables

Core SDK
- Configurable HTTP client with retries and error mapping
- Models for exchange actions, info endpoints, and common types
- Signing utilities and nonce helpers

Testing
- Unit tests for serialization/deserialization and signature vectors
- Mock HTTP server for deterministic request/response testing
- Websocket tests with mocked server for subscriptions and reconnect

Examples and demo
- CLI examples for REST info calls and exchange actions
- Websocket example for market/account streams
- Demo UI to trigger requests, view responses, and monitor streams
