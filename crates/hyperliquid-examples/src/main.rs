use hyperliquid_sdk::{
    HttpClient, HttpClientConfig, InfoClient, MarketStreamClient, MarketStreamMessage,
    MarketSubscription, SpotMetaResponse,
};
use std::env;
use std::error::Error;
use std::fmt;
use tokio::time::{timeout, Duration};

const DEFAULT_HTTP_URL: &str = "https://api.hyperliquid.xyz";
const DEFAULT_WS_URL: &str = "wss://api.hyperliquid.xyz/ws";
const DEFAULT_WS_COIN: &str = "BTC";
const DEFAULT_WS_TIMEOUT_SECS: u64 = 10;

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error + Send + Sync>> {
    let mut args = env::args().skip(1);
    let command = args.next().unwrap_or_else(|| "rest".to_string());

    match command.as_str() {
        "rest" => {
            let base_url = env::var("HYPERLIQUID_HTTP_URL")
                .unwrap_or_else(|_| DEFAULT_HTTP_URL.to_string());
            let response = fetch_spot_meta(&base_url).await?;
            println!(
                "spotMeta: {} tokens, {} markets",
                response.tokens.len(),
                response.universe.len()
            );
        }
        "ws" => {
            let ws_url =
                env::var("HYPERLIQUID_WS_URL").unwrap_or_else(|_| DEFAULT_WS_URL.to_string());
            let coin = env::var("HYPERLIQUID_WS_COIN")
                .unwrap_or_else(|_| DEFAULT_WS_COIN.to_string());
            let message = fetch_market_trade(&ws_url, &coin, DEFAULT_WS_TIMEOUT_SECS).await?;
            println!("channel: {}", message.channel);
            println!("data: {}", serde_json::to_string_pretty(&message.data)?);
        }
        _ => {
            print_usage();
            return Err(ExampleError("unknown command".to_string()).into());
        }
    }

    Ok(())
}

async fn fetch_spot_meta(base_url: &str) -> Result<SpotMetaResponse, Box<dyn Error + Send + Sync>> {
    let config = HttpClientConfig::new(base_url).with_user_agent("hyperliquid-examples");
    let client = HttpClient::new(config)?;
    let info = InfoClient::new(client);
    Ok(info.spot_meta().await?)
}

async fn fetch_market_trade(
    ws_url: &str,
    coin: &str,
    timeout_secs: u64,
) -> Result<MarketStreamMessage, Box<dyn Error + Send + Sync>> {
    let client = MarketStreamClient::new(ws_url)?;
    let mut connection = client.connect().await?;
    connection
        .subscribe(MarketSubscription::Trades {
            coin: coin.to_string(),
        })
        .await?;

    let message = timeout(
        Duration::from_secs(timeout_secs),
        connection.next_message(),
    )
    .await
    .map_err(|_| ExampleError("timed out waiting for websocket message".to_string()))??;

    message.ok_or_else(|| ExampleError("websocket closed before message".to_string()).into())
}

fn print_usage() {
    eprintln!("Usage: cargo run -p hyperliquid-examples -- [rest|ws]");
    eprintln!("  rest: calls POST /info spotMeta");
    eprintln!("  ws:   subscribes to trades stream");
    eprintln!("\nEnvironment:");
    eprintln!("  HYPERLIQUID_HTTP_URL  override REST base URL");
    eprintln!("  HYPERLIQUID_WS_URL    override websocket URL");
    eprintln!("  HYPERLIQUID_WS_COIN   override websocket coin (default BTC)");
}

#[derive(Debug)]
struct ExampleError(String);

impl fmt::Display for ExampleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl Error for ExampleError {}

#[cfg(test)]
mod tests {
    use super::{fetch_market_trade, fetch_spot_meta, ExampleError};
    use futures_util::{SinkExt, StreamExt};
    use hyperliquid_sdk::MarketStreamMessage;
    use mockito::{Matcher, Server};
    use serde_json::json;
    use tokio::net::TcpListener;
    use tokio::time::Duration;
    use tokio_tungstenite::accept_async;
    use tokio_tungstenite::tungstenite::protocol::Message;

    #[tokio::test]
    async fn rest_example_hits_spot_meta() {
        let mut server = Server::new_async().await;
        let mock = server
            .mock("POST", "/info")
            .match_body(Matcher::PartialJson(json!({
                "type": "spotMeta"
            })))
            .with_status(200)
            .with_header("content-type", "application/json")
            .with_body(json!({"tokens": [], "universe": []}).to_string())
            .create_async()
            .await;

        let response = fetch_spot_meta(&server.url())
            .await
            .expect("spot meta response");
        assert!(response.tokens.is_empty());
        assert!(response.universe.is_empty());
        mock.assert_async().await;
    }

    #[tokio::test]
    async fn ws_example_receives_trade_message() {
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

            socket
                .send(Message::Text(
                    r#"{"channel":"trades","data":{"coin":"ETH","trades":[{"price":"1","size":"2"}]}}"#
                        .to_string(),
                ))
                .await
                .expect("send message");
            socket.close(None).await.expect("close socket");
        });

        let message = fetch_market_trade(&format!("ws://{address}"), "ETH", 5)
            .await
            .expect("market trade message");
        let expected = MarketStreamMessage::from_value(json!({
            "channel": "trades",
            "data": {"coin": "ETH", "trades": [{"price": "1", "size": "2"}]}
        }))
        .map_err(|_| ExampleError("decode failure".to_string()))
        .expect("expected message");
        assert_eq!(message, expected);

        tokio::time::timeout(Duration::from_secs(2), server_task)
            .await
            .expect("server finishes")
            .expect("server task ok");
    }
}
