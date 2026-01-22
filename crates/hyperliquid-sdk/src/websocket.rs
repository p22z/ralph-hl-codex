use futures_util::{SinkExt, StreamExt};
use serde::Serialize;
use serde_json::Value;
use std::fmt;
use std::time::Duration;
use tokio::net::TcpStream;
use tokio::time;
use tokio_tungstenite::tungstenite::protocol::Message;
use tokio_tungstenite::{connect_async, MaybeTlsStream, WebSocketStream};
use url::Url;

const DEFAULT_MARKET_WS_URL: &str = "wss://api.hyperliquid.xyz/ws";
const DEFAULT_ACCOUNT_WS_URL: &str = "wss://api.hyperliquid.xyz/ws";

pub type WebsocketResult<T> = Result<T, WebsocketError>;

#[derive(Debug, thiserror::Error)]
pub enum WebsocketError {
    #[error("invalid websocket url: {0}")]
    InvalidUrl(#[from] url::ParseError),
    #[error("websocket error: {0}")]
    Connection(#[from] tokio_tungstenite::tungstenite::Error),
    #[error("websocket json error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("websocket response missing channel")]
    MissingChannel,
    #[error("websocket response missing data")]
    MissingData,
}

#[derive(Debug, Clone)]
pub struct ReconnectConfig {
    pub initial_backoff: Duration,
    pub max_backoff: Duration,
    pub heartbeat_interval: Duration,
    pub max_attempts: Option<usize>,
}

impl Default for ReconnectConfig {
    fn default() -> Self {
        Self {
            initial_backoff: Duration::from_millis(250),
            max_backoff: Duration::from_secs(5),
            heartbeat_interval: Duration::from_secs(15),
            max_attempts: None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct MarketStreamClient {
    url: Url,
}

impl MarketStreamClient {
    pub fn new(url: impl AsRef<str>) -> WebsocketResult<Self> {
        Ok(Self {
            url: Url::parse(url.as_ref())?,
        })
    }

    pub fn url(&self) -> &Url {
        &self.url
    }

    pub async fn connect(&self) -> WebsocketResult<MarketStreamConnection> {
        let (stream, _) = connect_async(self.url.clone()).await?;
        Ok(MarketStreamConnection { stream })
    }

    pub async fn connect_resilient(
        &self,
        config: ReconnectConfig,
    ) -> WebsocketResult<ResilientMarketStreamConnection> {
        let mut connection = ResilientMarketStreamConnection::new(self.url.clone(), config);
        connection.ensure_connected().await?;
        Ok(connection)
    }
}

impl Default for MarketStreamClient {
    fn default() -> Self {
        Self {
            url: Url::parse(DEFAULT_MARKET_WS_URL).expect("default market ws url"),
        }
    }
}

pub struct MarketStreamConnection {
    stream: WebSocketStream<MaybeTlsStream<TcpStream>>,
}

impl MarketStreamConnection {
    pub async fn subscribe(&mut self, subscription: MarketSubscription) -> WebsocketResult<()> {
        self.send_request("subscribe", subscription).await
    }

    pub async fn unsubscribe(&mut self, subscription: MarketSubscription) -> WebsocketResult<()> {
        self.send_request("unsubscribe", subscription).await
    }

    pub async fn next_message(&mut self) -> WebsocketResult<Option<MarketStreamMessage>> {
        while let Some(message) = self.stream.next().await {
            match message? {
                Message::Text(text) => return Ok(Some(MarketStreamMessage::from_text(&text)?)),
                Message::Binary(bytes) => {
                    return Ok(Some(MarketStreamMessage::from_bytes(&bytes)?))
                }
                Message::Ping(payload) => {
                    self.stream.send(Message::Pong(payload)).await?;
                }
                Message::Pong(_) => {}
                Message::Close(_) => return Ok(None),
                Message::Frame(_) => {}
            }
        }

        Ok(None)
    }

    async fn send_request(
        &mut self,
        method: &str,
        subscription: MarketSubscription,
    ) -> WebsocketResult<()> {
        let request = MarketSubscriptionRequest {
            method: method.to_string(),
            subscription: subscription.payload(),
        };
        let payload = serde_json::to_string(&request)?;
        self.stream.send(Message::Text(payload)).await?;
        Ok(())
    }
}

pub struct ResilientMarketStreamConnection {
    url: Url,
    stream: Option<WebSocketStream<MaybeTlsStream<TcpStream>>>,
    subscriptions: Vec<MarketSubscription>,
    config: ReconnectConfig,
    next_backoff: Duration,
}

impl ResilientMarketStreamConnection {
    fn new(url: Url, config: ReconnectConfig) -> Self {
        Self {
            url,
            stream: None,
            subscriptions: Vec::new(),
            config: config.clone(),
            next_backoff: config.initial_backoff,
        }
    }

    pub async fn subscribe(&mut self, subscription: MarketSubscription) -> WebsocketResult<()> {
        if !self.subscriptions.contains(&subscription) {
            self.subscriptions.push(subscription.clone());
        }
        self.ensure_connected().await?;
        self.send_request("subscribe", subscription).await
    }

    pub async fn unsubscribe(&mut self, subscription: MarketSubscription) -> WebsocketResult<()> {
        self.subscriptions.retain(|existing| existing != &subscription);
        if self.stream.is_some() {
            self.send_request("unsubscribe", subscription).await?;
        }
        Ok(())
    }

    pub async fn next_message(&mut self) -> WebsocketResult<Option<MarketStreamMessage>> {
        loop {
            self.ensure_connected().await?;
            let stream = match self.stream.as_mut() {
                Some(stream) => stream,
                None => continue,
            };

            match time::timeout(self.config.heartbeat_interval, stream.next()).await {
                Ok(Some(Ok(Message::Text(text)))) => {
                    return Ok(Some(MarketStreamMessage::from_text(&text)?));
                }
                Ok(Some(Ok(Message::Binary(bytes)))) => {
                    return Ok(Some(MarketStreamMessage::from_bytes(&bytes)?));
                }
                Ok(Some(Ok(Message::Ping(payload)))) => {
                    stream.send(Message::Pong(payload)).await?;
                }
                Ok(Some(Ok(Message::Pong(_)))) => {}
                Ok(Some(Ok(Message::Close(_)))) => {
                    self.stream = None;
                }
                Ok(Some(Ok(Message::Frame(_)))) => {}
                Ok(Some(Err(_))) | Ok(None) => {
                    self.stream = None;
                }
                Err(_) => {
                    if let Err(_) = stream.send(Message::Ping(Vec::new())).await {
                        self.stream = None;
                    }
                }
            }
        }
    }

    async fn ensure_connected(&mut self) -> WebsocketResult<()> {
        if self.stream.is_some() {
            return Ok(());
        }
        self.reconnect().await
    }

    async fn reconnect(&mut self) -> WebsocketResult<()> {
        let mut attempts = 0;
        let mut backoff = self.next_backoff;
        loop {
            match connect_async(self.url.clone()).await {
                Ok((stream, _)) => {
                    self.stream = Some(stream);
                    self.next_backoff = self.config.initial_backoff;
                    self.resubscribe().await?;
                    return Ok(());
                }
                Err(err) => {
                    attempts += 1;
                    if let Some(max_attempts) = self.config.max_attempts {
                        if attempts >= max_attempts {
                            return Err(WebsocketError::Connection(err));
                        }
                    }
                    time::sleep(backoff).await;
                    backoff = std::cmp::min(backoff.saturating_mul(2), self.config.max_backoff);
                    self.next_backoff = backoff;
                }
            }
        }
    }

    async fn resubscribe(&mut self) -> WebsocketResult<()> {
        let subscriptions = self.subscriptions.clone();
        for subscription in subscriptions {
            self.send_request("subscribe", subscription).await?;
        }
        Ok(())
    }

    async fn send_request(
        &mut self,
        method: &str,
        subscription: MarketSubscription,
    ) -> WebsocketResult<()> {
        let request = MarketSubscriptionRequest {
            method: method.to_string(),
            subscription: subscription.payload(),
        };
        let payload = serde_json::to_string(&request)?;
        if let Some(stream) = self.stream.as_mut() {
            stream.send(Message::Text(payload)).await?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MarketSubscription {
    Trades { coin: String },
    OrderBook { coin: String },
    Tickers { coin: Option<String> },
}

impl MarketSubscription {
    fn payload(&self) -> MarketSubscriptionPayload {
        match self {
            MarketSubscription::Trades { coin } => MarketSubscriptionPayload {
                channel: MarketChannel::Trades,
                coin: Some(coin.clone()),
            },
            MarketSubscription::OrderBook { coin } => MarketSubscriptionPayload {
                channel: MarketChannel::L2Book,
                coin: Some(coin.clone()),
            },
            MarketSubscription::Tickers { coin } => MarketSubscriptionPayload {
                channel: MarketChannel::Tickers,
                coin: coin.clone(),
            },
        }
    }
}

impl fmt::Display for MarketSubscription {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MarketSubscription::Trades { coin } => write!(f, "trades:{coin}"),
            MarketSubscription::OrderBook { coin } => write!(f, "orderbook:{coin}"),
            MarketSubscription::Tickers { coin } => {
                if let Some(coin) = coin {
                    write!(f, "tickers:{coin}")
                } else {
                    write!(f, "tickers:all")
                }
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MarketStreamMessage {
    pub channel: String,
    pub data: Value,
}

impl MarketStreamMessage {
    pub fn from_text(text: &str) -> WebsocketResult<Self> {
        let value: Value = serde_json::from_str(text)?;
        Self::from_value(value)
    }

    pub fn from_bytes(bytes: &[u8]) -> WebsocketResult<Self> {
        let value: Value = serde_json::from_slice(bytes)?;
        Self::from_value(value)
    }

    pub fn from_value(value: Value) -> WebsocketResult<Self> {
        let channel = value
            .get("channel")
            .and_then(|channel| channel.as_str())
            .ok_or(WebsocketError::MissingChannel)?
            .to_string();
        let data = value
            .get("data")
            .cloned()
            .ok_or(WebsocketError::MissingData)?;
        Ok(Self { channel, data })
    }
}

#[derive(Debug, Serialize, Clone, PartialEq, Eq)]
struct MarketSubscriptionRequest {
    method: String,
    subscription: MarketSubscriptionPayload,
}

#[derive(Debug, Serialize, Clone, PartialEq, Eq)]
struct MarketSubscriptionPayload {
    #[serde(rename = "type")]
    channel: MarketChannel,
    #[serde(skip_serializing_if = "Option::is_none")]
    coin: Option<String>,
}

#[derive(Debug, Serialize, Clone, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
enum MarketChannel {
    Trades,
    L2Book,
    Tickers,
}

#[derive(Debug, Clone)]
pub struct AccountStreamClient {
    url: Url,
}

impl AccountStreamClient {
    pub fn new(url: impl AsRef<str>) -> WebsocketResult<Self> {
        Ok(Self {
            url: Url::parse(url.as_ref())?,
        })
    }

    pub fn url(&self) -> &Url {
        &self.url
    }

    pub async fn connect(&self) -> WebsocketResult<AccountStreamConnection> {
        let (stream, _) = connect_async(self.url.clone()).await?;
        Ok(AccountStreamConnection { stream })
    }

    pub async fn connect_resilient(
        &self,
        config: ReconnectConfig,
    ) -> WebsocketResult<ResilientAccountStreamConnection> {
        let mut connection = ResilientAccountStreamConnection::new(self.url.clone(), config);
        connection.ensure_connected().await?;
        Ok(connection)
    }
}

impl Default for AccountStreamClient {
    fn default() -> Self {
        Self {
            url: Url::parse(DEFAULT_ACCOUNT_WS_URL).expect("default account ws url"),
        }
    }
}

pub struct AccountStreamConnection {
    stream: WebSocketStream<MaybeTlsStream<TcpStream>>,
}

impl AccountStreamConnection {
    pub async fn authenticate(&mut self, auth: AccountAuth) -> WebsocketResult<()> {
        let request = AccountAuthRequest {
            method: "auth".to_string(),
            auth,
        };
        let payload = serde_json::to_string(&request)?;
        self.stream.send(Message::Text(payload)).await?;
        Ok(())
    }

    pub async fn subscribe(&mut self, subscription: AccountSubscription) -> WebsocketResult<()> {
        self.send_request("subscribe", subscription).await
    }

    pub async fn unsubscribe(&mut self, subscription: AccountSubscription) -> WebsocketResult<()> {
        self.send_request("unsubscribe", subscription).await
    }

    pub async fn next_message(&mut self) -> WebsocketResult<Option<AccountStreamMessage>> {
        while let Some(message) = self.stream.next().await {
            match message? {
                Message::Text(text) => return Ok(Some(AccountStreamMessage::from_text(&text)?)),
                Message::Binary(bytes) => {
                    return Ok(Some(AccountStreamMessage::from_bytes(&bytes)?))
                }
                Message::Ping(payload) => {
                    self.stream.send(Message::Pong(payload)).await?;
                }
                Message::Pong(_) => {}
                Message::Close(_) => return Ok(None),
                Message::Frame(_) => {}
            }
        }

        Ok(None)
    }

    async fn send_request(
        &mut self,
        method: &str,
        subscription: AccountSubscription,
    ) -> WebsocketResult<()> {
        let request = AccountSubscriptionRequest {
            method: method.to_string(),
            subscription: subscription.payload(),
        };
        let payload = serde_json::to_string(&request)?;
        self.stream.send(Message::Text(payload)).await?;
        Ok(())
    }
}

pub struct ResilientAccountStreamConnection {
    url: Url,
    stream: Option<WebSocketStream<MaybeTlsStream<TcpStream>>>,
    auth: Option<AccountAuth>,
    subscriptions: Vec<AccountSubscription>,
    config: ReconnectConfig,
    next_backoff: Duration,
}

impl ResilientAccountStreamConnection {
    fn new(url: Url, config: ReconnectConfig) -> Self {
        Self {
            url,
            stream: None,
            auth: None,
            subscriptions: Vec::new(),
            config: config.clone(),
            next_backoff: config.initial_backoff,
        }
    }

    pub async fn authenticate(&mut self, auth: AccountAuth) -> WebsocketResult<()> {
        self.auth = Some(auth.clone());
        self.ensure_connected().await?;
        self.send_auth(auth).await
    }

    pub async fn subscribe(&mut self, subscription: AccountSubscription) -> WebsocketResult<()> {
        if !self.subscriptions.contains(&subscription) {
            self.subscriptions.push(subscription.clone());
        }
        self.ensure_connected().await?;
        self.send_request("subscribe", subscription).await
    }

    pub async fn unsubscribe(&mut self, subscription: AccountSubscription) -> WebsocketResult<()> {
        self.subscriptions
            .retain(|existing| existing != &subscription);
        if self.stream.is_some() {
            self.send_request("unsubscribe", subscription).await?;
        }
        Ok(())
    }

    pub async fn next_message(&mut self) -> WebsocketResult<Option<AccountStreamMessage>> {
        loop {
            self.ensure_connected().await?;
            let stream = match self.stream.as_mut() {
                Some(stream) => stream,
                None => continue,
            };

            match time::timeout(self.config.heartbeat_interval, stream.next()).await {
                Ok(Some(Ok(Message::Text(text)))) => {
                    return Ok(Some(AccountStreamMessage::from_text(&text)?));
                }
                Ok(Some(Ok(Message::Binary(bytes)))) => {
                    return Ok(Some(AccountStreamMessage::from_bytes(&bytes)?));
                }
                Ok(Some(Ok(Message::Ping(payload)))) => {
                    stream.send(Message::Pong(payload)).await?;
                }
                Ok(Some(Ok(Message::Pong(_)))) => {}
                Ok(Some(Ok(Message::Close(_)))) => {
                    self.stream = None;
                }
                Ok(Some(Ok(Message::Frame(_)))) => {}
                Ok(Some(Err(_))) | Ok(None) => {
                    self.stream = None;
                }
                Err(_) => {
                    if let Err(_) = stream.send(Message::Ping(Vec::new())).await {
                        self.stream = None;
                    }
                }
            }
        }
    }

    async fn ensure_connected(&mut self) -> WebsocketResult<()> {
        if self.stream.is_some() {
            return Ok(());
        }
        self.reconnect().await
    }

    async fn reconnect(&mut self) -> WebsocketResult<()> {
        let mut attempts = 0;
        let mut backoff = self.next_backoff;
        loop {
            match connect_async(self.url.clone()).await {
                Ok((stream, _)) => {
                    self.stream = Some(stream);
                    self.next_backoff = self.config.initial_backoff;
                    if let Some(auth) = self.auth.clone() {
                        self.send_auth(auth).await?;
                    }
                    self.resubscribe().await?;
                    return Ok(());
                }
                Err(err) => {
                    attempts += 1;
                    if let Some(max_attempts) = self.config.max_attempts {
                        if attempts >= max_attempts {
                            return Err(WebsocketError::Connection(err));
                        }
                    }
                    time::sleep(backoff).await;
                    backoff = std::cmp::min(backoff.saturating_mul(2), self.config.max_backoff);
                    self.next_backoff = backoff;
                }
            }
        }
    }

    async fn resubscribe(&mut self) -> WebsocketResult<()> {
        let subscriptions = self.subscriptions.clone();
        for subscription in subscriptions {
            self.send_request("subscribe", subscription).await?;
        }
        Ok(())
    }

    async fn send_auth(&mut self, auth: AccountAuth) -> WebsocketResult<()> {
        let request = AccountAuthRequest {
            method: "auth".to_string(),
            auth,
        };
        let payload = serde_json::to_string(&request)?;
        if let Some(stream) = self.stream.as_mut() {
            stream.send(Message::Text(payload)).await?;
        }
        Ok(())
    }

    async fn send_request(
        &mut self,
        method: &str,
        subscription: AccountSubscription,
    ) -> WebsocketResult<()> {
        let request = AccountSubscriptionRequest {
            method: method.to_string(),
            subscription: subscription.payload(),
        };
        let payload = serde_json::to_string(&request)?;
        if let Some(stream) = self.stream.as_mut() {
            stream.send(Message::Text(payload)).await?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AccountSubscription {
    OrderUpdates,
    UserEvents { user: String },
    UserFills { user: String },
    UserFundings { user: String },
    UserNonFundingLedgerUpdates { user: String },
    WebData2 { user: String },
}

impl AccountSubscription {
    fn payload(&self) -> AccountSubscriptionPayload {
        match self {
            AccountSubscription::OrderUpdates => AccountSubscriptionPayload {
                channel: AccountChannel::OrderUpdates,
                user: None,
            },
            AccountSubscription::UserEvents { user } => AccountSubscriptionPayload {
                channel: AccountChannel::UserEvents,
                user: Some(user.clone()),
            },
            AccountSubscription::UserFills { user } => AccountSubscriptionPayload {
                channel: AccountChannel::UserFills,
                user: Some(user.clone()),
            },
            AccountSubscription::UserFundings { user } => AccountSubscriptionPayload {
                channel: AccountChannel::UserFundings,
                user: Some(user.clone()),
            },
            AccountSubscription::UserNonFundingLedgerUpdates { user } => AccountSubscriptionPayload {
                channel: AccountChannel::UserNonFundingLedgerUpdates,
                user: Some(user.clone()),
            },
            AccountSubscription::WebData2 { user } => AccountSubscriptionPayload {
                channel: AccountChannel::WebData2,
                user: Some(user.clone()),
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AccountStreamMessage {
    pub channel: String,
    pub data: Value,
}

impl AccountStreamMessage {
    pub fn from_text(text: &str) -> WebsocketResult<Self> {
        let value: Value = serde_json::from_str(text)?;
        Self::from_value(value)
    }

    pub fn from_bytes(bytes: &[u8]) -> WebsocketResult<Self> {
        let value: Value = serde_json::from_slice(bytes)?;
        Self::from_value(value)
    }

    pub fn from_value(value: Value) -> WebsocketResult<Self> {
        let channel = value
            .get("channel")
            .and_then(|channel| channel.as_str())
            .ok_or(WebsocketError::MissingChannel)?
            .to_string();
        let data = value
            .get("data")
            .cloned()
            .ok_or(WebsocketError::MissingData)?;
        Ok(Self { channel, data })
    }
}

#[derive(Debug, Serialize, Clone, PartialEq, Eq)]
pub struct AccountAuth {
    pub user: String,
    pub signature: String,
    pub timestamp: u64,
}

#[derive(Debug, Serialize, Clone, PartialEq, Eq)]
struct AccountAuthRequest {
    method: String,
    #[serde(flatten)]
    auth: AccountAuth,
}

#[derive(Debug, Serialize, Clone, PartialEq, Eq)]
struct AccountSubscriptionRequest {
    method: String,
    subscription: AccountSubscriptionPayload,
}

#[derive(Debug, Serialize, Clone, PartialEq, Eq)]
struct AccountSubscriptionPayload {
    #[serde(rename = "type")]
    channel: AccountChannel,
    #[serde(skip_serializing_if = "Option::is_none")]
    user: Option<String>,
}

#[derive(Debug, Serialize, Clone, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
enum AccountChannel {
    OrderUpdates,
    UserEvents,
    UserFills,
    UserFundings,
    UserNonFundingLedgerUpdates,
    WebData2,
}

#[cfg(test)]
mod tests {
    use super::{
        AccountAuth, AccountStreamClient, AccountStreamMessage, AccountSubscription,
        MarketStreamClient, MarketStreamMessage, MarketSubscription, ReconnectConfig,
    };
    use futures_util::{SinkExt, StreamExt};
    use serde_json::json;
    use tokio::net::TcpListener;
    use tokio::time::Duration;
    use tokio_tungstenite::accept_async;
    use tokio_tungstenite::tungstenite::protocol::Message;

    #[tokio::test]
    async fn market_stream_subscribe_decode_and_unsubscribe() {
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("listener binds");
        let address = listener.local_addr().expect("listener addr");
        let server_task = tokio::spawn(async move {
            let (stream, _) = listener.accept().await.expect("accepts client");
            let mut socket = accept_async(stream).await.expect("accept websocket");
            let subscribe = socket
                .next()
                .await
                .expect("subscribe message")
                .expect("subscribe ok")
                .into_text()
                .expect("subscribe text");
            let subscribe_value: serde_json::Value =
                serde_json::from_str(&subscribe).expect("subscribe json");
            assert_eq!(
                subscribe_value,
                json!({
                    "method": "subscribe",
                    "subscription": {"type": "trades", "coin": "BTC"}
                })
            );

            socket
                .send(Message::Text(
                    r#"{"channel":"trades","data":{"coin":"BTC","trades":[{"price":"1","size":"2"}]}}"#
                        .to_string(),
                ))
                .await
                .expect("send message");

            let unsubscribe = socket
                .next()
                .await
                .expect("unsubscribe message")
                .expect("unsubscribe ok")
                .into_text()
                .expect("unsubscribe text");
            let unsubscribe_value: serde_json::Value =
                serde_json::from_str(&unsubscribe).expect("unsubscribe json");
            assert_eq!(
                unsubscribe_value,
                json!({
                    "method": "unsubscribe",
                    "subscription": {"type": "trades", "coin": "BTC"}
                })
            );
            socket.close(None).await.expect("close socket");
        });

        let client = MarketStreamClient::new(format!("ws://{address}"))
            .expect("create client");
        let mut connection = client.connect().await.expect("connect");
        connection
            .subscribe(MarketSubscription::Trades {
                coin: "BTC".to_string(),
            })
            .await
            .expect("subscribe");

        let message = connection
            .next_message()
            .await
            .expect("read message")
            .expect("message present");
        let decoded = MarketStreamMessage::from_value(json!({
            "channel": "trades",
            "data": {"coin": "BTC", "trades": [{"price": "1", "size": "2"}]}
        }))
        .expect("decoded message");
        assert_eq!(message, decoded);

        connection
            .unsubscribe(MarketSubscription::Trades {
                coin: "BTC".to_string(),
            })
            .await
            .expect("unsubscribe");

        server_task.await.expect("server task");
    }

    #[tokio::test]
    async fn account_stream_auth_subscribe_and_decode() {
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("listener binds");
        let address = listener.local_addr().expect("listener addr");
        let server_task = tokio::spawn(async move {
            let (stream, _) = listener.accept().await.expect("accepts client");
            let mut socket = accept_async(stream).await.expect("accept websocket");
            let auth = socket
                .next()
                .await
                .expect("auth message")
                .expect("auth ok")
                .into_text()
                .expect("auth text");
            let auth_value: serde_json::Value = serde_json::from_str(&auth).expect("auth json");
            assert_eq!(
                auth_value,
                json!({
                    "method": "auth",
                    "user": "0xabc",
                    "signature": "0xsig",
                    "timestamp": 123
                })
            );

            let subscribe = socket
                .next()
                .await
                .expect("subscribe message")
                .expect("subscribe ok")
                .into_text()
                .expect("subscribe text");
            let subscribe_value: serde_json::Value =
                serde_json::from_str(&subscribe).expect("subscribe json");
            assert_eq!(
                subscribe_value,
                json!({
                    "method": "subscribe",
                    "subscription": {"type": "orderUpdates"}
                })
            );

            socket
                .send(Message::Text(
                    r#"{"channel":"orderUpdates","data":{"status":"filled"}}"#.to_string(),
                ))
                .await
                .expect("send message");
            socket.close(None).await.expect("close socket");
        });

        let client = AccountStreamClient::new(format!("ws://{address}"))
            .expect("create client");
        let mut connection = client.connect().await.expect("connect");
        connection
            .authenticate(AccountAuth {
                user: "0xabc".to_string(),
                signature: "0xsig".to_string(),
                timestamp: 123,
            })
            .await
            .expect("auth");
        connection
            .subscribe(AccountSubscription::OrderUpdates)
            .await
            .expect("subscribe");

        let message = connection
            .next_message()
            .await
            .expect("read message")
            .expect("message present");
        let decoded = AccountStreamMessage::from_value(json!({
            "channel": "orderUpdates",
            "data": {"status": "filled"}
        }))
        .expect("decoded message");
        assert_eq!(message, decoded);

        server_task.await.expect("server task");
    }

    #[tokio::test]
    async fn resilient_market_reconnects_and_resubscribes() {
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("listener binds");
        let address = listener.local_addr().expect("listener addr");
        let server_task = tokio::spawn(async move {
            for attempt in 0..2 {
                let (stream, _) = listener.accept().await.expect("accepts client");
                let mut socket = accept_async(stream).await.expect("accept websocket");
                let subscribe = socket
                    .next()
                    .await
                    .expect("subscribe message")
                    .expect("subscribe ok")
                    .into_text()
                    .expect("subscribe text");
                let subscribe_value: serde_json::Value =
                    serde_json::from_str(&subscribe).expect("subscribe json");
                assert_eq!(
                    subscribe_value,
                    json!({
                        "method": "subscribe",
                        "subscription": {"type": "trades", "coin": "BTC"}
                    })
                );

                if attempt == 0 {
                    socket.close(None).await.expect("close socket");
                    continue;
                }

                socket
                    .send(Message::Text(
                        r#"{"channel":"trades","data":{"coin":"BTC","trades":[{"price":"1","size":"2"}]}}"#
                            .to_string(),
                    ))
                    .await
                    .expect("send message");
                socket.close(None).await.expect("close socket");
            }
        });

        let client = MarketStreamClient::new(format!("ws://{address}"))
            .expect("create client");
        let config = ReconnectConfig {
            initial_backoff: Duration::from_millis(10),
            max_backoff: Duration::from_millis(50),
            heartbeat_interval: Duration::from_millis(25),
            max_attempts: Some(5),
        };
        let mut connection = client
            .connect_resilient(config)
            .await
            .expect("connect");
        connection.subscribe(MarketSubscription::Trades {
            coin: "BTC".to_string(),
        })
        .await
        .expect("subscribe");

        let message = connection
            .next_message()
            .await
            .expect("read message")
            .expect("message present");
        let decoded = MarketStreamMessage::from_value(json!({
            "channel": "trades",
            "data": {"coin": "BTC", "trades": [{"price": "1", "size": "2"}]}
        }))
        .expect("decoded message");
        assert_eq!(message, decoded);

        server_task.await.expect("server task");
    }

    #[tokio::test]
    async fn resilient_account_reconnects_and_resubscribes() {
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("listener binds");
        let address = listener.local_addr().expect("listener addr");
        let server_task = tokio::spawn(async move {
            for attempt in 0..2 {
                let (stream, _) = listener.accept().await.expect("accepts client");
                let mut socket = accept_async(stream).await.expect("accept websocket");
                let auth = socket
                    .next()
                    .await
                    .expect("auth message")
                    .expect("auth ok")
                    .into_text()
                    .expect("auth text");
                let auth_value: serde_json::Value = serde_json::from_str(&auth).expect("auth json");
                assert_eq!(
                    auth_value,
                    json!({
                        "method": "auth",
                        "user": "0xabc",
                        "signature": "0xsig",
                        "timestamp": 123
                    })
                );

                let subscribe = socket
                    .next()
                    .await
                    .expect("subscribe message")
                    .expect("subscribe ok")
                    .into_text()
                    .expect("subscribe text");
                let subscribe_value: serde_json::Value =
                    serde_json::from_str(&subscribe).expect("subscribe json");
                assert_eq!(
                    subscribe_value,
                    json!({
                        "method": "subscribe",
                        "subscription": {"type": "orderUpdates"}
                    })
                );

                if attempt == 0 {
                    socket.close(None).await.expect("close socket");
                    continue;
                }

                socket
                    .send(Message::Text(
                        r#"{"channel":"orderUpdates","data":{"status":"filled"}}"#
                            .to_string(),
                    ))
                    .await
                    .expect("send message");
                socket.close(None).await.expect("close socket");
            }
        });

        let client = AccountStreamClient::new(format!("ws://{address}"))
            .expect("create client");
        let config = ReconnectConfig {
            initial_backoff: Duration::from_millis(10),
            max_backoff: Duration::from_millis(50),
            heartbeat_interval: Duration::from_millis(25),
            max_attempts: Some(5),
        };
        let mut connection = client
            .connect_resilient(config)
            .await
            .expect("connect");
        connection
            .authenticate(AccountAuth {
                user: "0xabc".to_string(),
                signature: "0xsig".to_string(),
                timestamp: 123,
            })
            .await
            .expect("auth");
        connection
            .subscribe(AccountSubscription::OrderUpdates)
            .await
            .expect("subscribe");

        let message = connection
            .next_message()
            .await
            .expect("read message")
            .expect("message present");
        let decoded = AccountStreamMessage::from_value(json!({
            "channel": "orderUpdates",
            "data": {"status": "filled"}
        }))
        .expect("decoded message");
        assert_eq!(message, decoded);

        server_task.await.expect("server task");
    }

    #[tokio::test]
    async fn resilient_market_sends_heartbeat_ping() {
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .expect("listener binds");
        let address = listener.local_addr().expect("listener addr");
        let server_task = tokio::spawn(async move {
            let (stream, _) = listener.accept().await.expect("accepts client");
            let mut socket = accept_async(stream).await.expect("accept websocket");
            let subscribe = socket
                .next()
                .await
                .expect("subscribe message")
                .expect("subscribe ok")
                .into_text()
                .expect("subscribe text");
            let subscribe_value: serde_json::Value =
                serde_json::from_str(&subscribe).expect("subscribe json");
            assert_eq!(
                subscribe_value,
                json!({
                    "method": "subscribe",
                    "subscription": {"type": "trades", "coin": "ETH"}
                })
            );

            let ping = socket
                .next()
                .await
                .expect("ping message")
                .expect("ping ok");
            assert!(matches!(ping, Message::Ping(_)));

            socket
                .send(Message::Text(
                    r#"{"channel":"trades","data":{"coin":"ETH","trades":[{"price":"1","size":"3"}]}}"#
                        .to_string(),
                ))
                .await
                .expect("send message");
            socket.close(None).await.expect("close socket");
        });

        let client = MarketStreamClient::new(format!("ws://{address}"))
            .expect("create client");
        let config = ReconnectConfig {
            initial_backoff: Duration::from_millis(10),
            max_backoff: Duration::from_millis(50),
            heartbeat_interval: Duration::from_millis(15),
            max_attempts: Some(3),
        };
        let mut connection = client
            .connect_resilient(config)
            .await
            .expect("connect");
        connection
            .subscribe(MarketSubscription::Trades {
                coin: "ETH".to_string(),
            })
            .await
            .expect("subscribe");

        let message = connection
            .next_message()
            .await
            .expect("read message")
            .expect("message present");
        let decoded = MarketStreamMessage::from_value(json!({
            "channel": "trades",
            "data": {"coin": "ETH", "trades": [{"price": "1", "size": "3"}]}
        }))
        .expect("decoded message");
        assert_eq!(message, decoded);

        server_task.await.expect("server task");
    }
}
