use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{Html, Json};
use axum::routing::get;
use axum::Router;
use hyperliquid_sdk::{MarketStreamClient, MarketSubscription};
use reqwest::Client as ReqwestClient;
use serde::Deserialize;
use serde_json::{json, Value};
use std::convert::Infallible;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::sync::mpsc;
use tokio_stream::wrappers::ReceiverStream;
use tokio_stream::StreamExt;
use tower_http::services::ServeDir;

#[derive(Clone)]
struct AppState {
    http_client: ReqwestClient,
    fixtures_dir: PathBuf,
    assets_dir: PathBuf,
    http_url: String,
    ws_url: String,
}

#[derive(Debug, Deserialize)]
struct InfoQuery {
    mode: Option<String>,
}

#[derive(Debug, Deserialize)]
struct StreamQuery {
    mode: Option<String>,
    coin: Option<String>,
    channel: Option<String>,
}

#[derive(Clone, Copy, Debug)]
enum DemoMode {
    Mock,
    Live,
}

impl DemoMode {
    fn from_option(value: Option<&str>) -> Self {
        match value {
            Some("live") => Self::Live,
            _ => Self::Mock,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Mock => "mock",
            Self::Live => "live",
        }
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let http_url = std::env::var("HYPERLIQUID_HTTP_URL")
        .unwrap_or_else(|_| "https://api.hyperliquid.xyz".to_string());
    let ws_url = std::env::var("HYPERLIQUID_WS_URL")
        .unwrap_or_else(|_| "wss://api.hyperliquid.xyz/ws".to_string());
    let http_client = ReqwestClient::builder()
        .timeout(Duration::from_secs(15))
        .build()?;
    let assets_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets");
    let fixtures_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../hyperliquid-sdk/tests/fixtures");

    let state = Arc::new(AppState {
        http_client,
        fixtures_dir,
        assets_dir: assets_dir.clone(),
        http_url: http_url.clone(),
        ws_url,
    });

    let app = Router::new()
        .route("/", get(index_handler))
        .route("/api/info/:name", get(info_handler))
        .route("/api/stream", get(stream_handler))
        .nest_service("/assets", ServeDir::new(assets_dir))
        .with_state(state);

    let listener = tokio::net::TcpListener::bind("127.0.0.1:3000").await?;
    println!("hyperliquid demo running at http://127.0.0.1:3000");
    axum::serve(listener, app).await?;
    Ok(())
}

async fn index_handler(State(state): State<Arc<AppState>>) -> Result<Html<String>, StatusCode> {
    let path = state.assets_dir.join("index.html");
    let contents = tokio::fs::read_to_string(path)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Html(contents))
}

async fn info_handler(
    State(state): State<Arc<AppState>>,
    Path(name): Path<String>,
    Query(query): Query<InfoQuery>,
) -> Result<Json<Value>, StatusCode> {
    let mode = DemoMode::from_option(query.mode.as_deref());
    let data = match mode {
        DemoMode::Mock => load_fixture(&state, &name).await?,
        DemoMode::Live => fetch_live_info(&state, &name).await?,
    };

    Ok(Json(json!({
        "name": name,
        "mode": mode.label(),
        "data": data,
    })))
}

async fn stream_handler(
    State(state): State<Arc<AppState>>,
    Query(query): Query<StreamQuery>,
) -> Sse<impl tokio_stream::Stream<Item = Result<Event, Infallible>>> {
    let mode = DemoMode::from_option(query.mode.as_deref());
    let coin = query.coin.unwrap_or_else(|| "BTC".to_string());
    let channel = query.channel.unwrap_or_else(|| "trades".to_string());

    let (tx, rx) = mpsc::channel(32);
    let stream_state = state.clone();
    tokio::spawn(async move {
        match mode {
            DemoMode::Mock => {
                run_mock_stream(tx, channel, coin).await;
            }
            DemoMode::Live => {
                run_live_stream(tx, stream_state, channel, coin).await;
            }
        }
    });

    let stream = ReceiverStream::new(rx).map(Ok);
    Sse::new(stream).keep_alive(
        KeepAlive::new()
            .interval(Duration::from_secs(10))
            .text("keepalive"),
    )
}

async fn load_fixture(state: &AppState, name: &str) -> Result<Value, StatusCode> {
    let fixture = fixture_name(name).ok_or(StatusCode::NOT_FOUND)?;
    let path = state.fixtures_dir.join(fixture);
    let contents = tokio::fs::read_to_string(path)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    serde_json::from_str(&contents).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn fetch_live_info(state: &AppState, name: &str) -> Result<Value, StatusCode> {
    let payload = match info_request_payload(name) {
        Some(payload) => payload,
        None => return Err(StatusCode::NOT_FOUND),
    };

    let url = format!("{}/info", state.http_url.trim_end_matches('/'));
    let response = state
        .http_client
        .post(url)
        .json(&payload)
        .send()
        .await
        .map_err(|error| {
            eprintln!("live info request failed: {error}");
            StatusCode::BAD_GATEWAY
        })?;

    let status = response.status();
    let body = response
        .json::<Value>()
        .await
        .map_err(|error| {
            eprintln!("live info decode failed: {error}");
            StatusCode::BAD_GATEWAY
        })?;

    if status.is_success() {
        Ok(body)
    } else {
        eprintln!("live info upstream status {}: {}", status, body);
        Err(StatusCode::BAD_GATEWAY)
    }
}

fn info_request_payload(name: &str) -> Option<Value> {
    match name {
        "spot-meta" => Some(json!({ "type": "spotMeta" })),
        "spot-meta-and-asset-ctxs" => Some(json!({ "type": "spotMetaAndAssetCtxs" })),
        "perp-meta" => Some(json!({ "type": "meta" })),
        "perp-meta-and-asset-ctxs" => Some(json!({ "type": "metaAndAssetCtxs" })),
        "perps-at-open-interest-cap" => Some(json!({ "type": "perpsAtOpenInterestCap" })),
        "predicted-fundings" => Some(json!({ "type": "predictedFundings" })),
        _ => None,
    }
}

async fn run_mock_stream(tx: mpsc::Sender<Event>, channel: String, coin: String) {
    let mut interval = tokio::time::interval(Duration::from_secs(1));
    let mut counter = 0u64;

    loop {
        interval.tick().await;
        counter += 1;
        let price = 52000.0 + (counter as f64 * 3.1);
        let payload = json!({
            "channel": channel,
            "data": {
                "coin": coin,
                "seq": counter,
                "price": format!("{price:.2}"),
                "size": 0.01,
                "side": if counter % 2 == 0 { "buy" } else { "sell" },
                "timestamp": unix_ms(),
            },
        });

        let event = Event::default().data(payload.to_string());
        if tx.send(event).await.is_err() {
            break;
        }
    }
}

async fn run_live_stream(
    mut tx: mpsc::Sender<Event>,
    state: Arc<AppState>,
    channel: String,
    coin: String,
) {
    let client = match MarketStreamClient::new(&state.ws_url) {
        Ok(client) => client,
        Err(error) => {
            send_error(&mut tx, format!("invalid websocket url: {error}")).await;
            return;
        }
    };

    let mut connection = match client.connect().await {
        Ok(connection) => connection,
        Err(error) => {
            send_error(&mut tx, format!("websocket connect failed: {error}")).await;
            return;
        }
    };

    let subscription = match channel.as_str() {
        "orderbook" => MarketSubscription::OrderBook { coin: coin.clone() },
        "tickers" => MarketSubscription::Tickers {
            coin: Some(coin.clone()),
        },
        _ => MarketSubscription::Trades { coin: coin.clone() },
    };

    if let Err(error) = connection.subscribe(subscription).await {
        send_error(&mut tx, format!("subscription failed: {error}")).await;
        return;
    }

    loop {
        match connection.next_message().await {
            Ok(Some(message)) => {
                let payload = json!({
                    "channel": message.channel,
                    "data": message.data,
                });
                if tx
                    .send(Event::default().data(payload.to_string()))
                    .await
                    .is_err()
                {
                    break;
                }
            }
            Ok(None) => {
                send_error(&mut tx, "connection closed".to_string()).await;
                break;
            }
            Err(error) => {
                send_error(&mut tx, format!("stream error: {error}")).await;
                break;
            }
        }
    }
}

async fn send_error(tx: &mut mpsc::Sender<Event>, message: String) {
    let payload = json!({
        "error": message,
        "timestamp": unix_ms(),
    });
    let _ = tx.send(Event::default().data(payload.to_string())).await;
}

fn fixture_name(name: &str) -> Option<&'static str> {
    match name {
        "spot-meta" => Some("spot-meta.json"),
        "spot-meta-and-asset-ctxs" => Some("spot-meta-and-asset-ctxs.json"),
        "perp-meta" => Some("perp-meta.json"),
        "perp-meta-and-asset-ctxs" => Some("perp-meta-and-asset-ctxs.json"),
        "perps-at-open-interest-cap" => Some("perps-at-open-interest-cap.json"),
        "predicted-fundings" => Some("predicted-fundings.json"),
        _ => None,
    }
}

fn unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or_default()
}
