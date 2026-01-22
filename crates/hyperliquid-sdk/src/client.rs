use crate::error::{HttpClientError, HttpClientResult};
use reqwest::Method;
use serde::de::DeserializeOwned;
use serde::Serialize;
use std::sync::Arc;
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct HttpClientConfig {
    pub base_url: String,
    pub timeout: Duration,
    pub user_agent: Option<String>,
}

impl HttpClientConfig {
    pub fn new(base_url: impl Into<String>) -> Self {
        Self {
            base_url: base_url.into(),
            ..Self::default()
        }
    }

    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    pub fn with_user_agent(mut self, user_agent: impl Into<String>) -> Self {
        self.user_agent = Some(user_agent.into());
        self
    }
}

impl Default for HttpClientConfig {
    fn default() -> Self {
        Self {
            base_url: "https://api.hyperliquid.xyz".to_string(),
            timeout: Duration::from_secs(30),
            user_agent: None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct RequestContext {
    pub method: Method,
    pub path: String,
    pub idempotent: bool,
}

pub trait RetryPolicy: Send + Sync {
    fn should_retry(
        &self,
        attempt: usize,
        context: &RequestContext,
        error: &HttpClientError,
    ) -> Option<Duration>;
}

#[derive(Debug, Clone)]
pub struct DefaultRetryPolicy {
    pub max_retries: usize,
    pub base_delay: Duration,
    pub backoff_factor: f64,
}

impl DefaultRetryPolicy {
    pub fn new(max_retries: usize, base_delay: Duration) -> Self {
        Self {
            max_retries,
            base_delay,
            backoff_factor: 2.0,
        }
    }

    fn next_delay(&self, attempt: usize) -> Duration {
        let multiplier = self.backoff_factor.powi(attempt as i32);
        let delay_ms = self.base_delay.as_millis() as f64 * multiplier;
        Duration::from_millis(delay_ms.round() as u64)
    }
}

impl Default for DefaultRetryPolicy {
    fn default() -> Self {
        Self::new(3, Duration::from_millis(200))
    }
}

impl RetryPolicy for DefaultRetryPolicy {
    fn should_retry(
        &self,
        attempt: usize,
        context: &RequestContext,
        error: &HttpClientError,
    ) -> Option<Duration> {
        if attempt >= self.max_retries {
            return None;
        }

        if !error.is_retryable() {
            return None;
        }

        let can_retry = context.method != Method::POST || context.idempotent;
        if !can_retry {
            return None;
        }

        Some(self.next_delay(attempt))
    }
}

#[derive(Clone)]
pub struct HttpClient {
    client: reqwest::Client,
    config: HttpClientConfig,
    retry_policy: Arc<dyn RetryPolicy>,
}

impl HttpClient {
    pub fn new(config: HttpClientConfig) -> HttpClientResult<Self> {
        Self::with_retry_policy(config, Arc::new(DefaultRetryPolicy::default()))
    }

    pub fn with_retry_policy(
        config: HttpClientConfig,
        retry_policy: Arc<dyn RetryPolicy>,
    ) -> HttpClientResult<Self> {
        let mut builder = reqwest::Client::builder().timeout(config.timeout);

        if let Some(user_agent) = &config.user_agent {
            builder = builder.user_agent(user_agent.clone());
        }

        let client = builder.build().map_err(HttpClientError::Build)?;
        Ok(Self {
            client,
            config,
            retry_policy,
        })
    }

    pub fn config(&self) -> &HttpClientConfig {
        &self.config
    }

    pub async fn post_json<T, R>(&self, path: &str, body: &T) -> HttpClientResult<R>
    where
        T: Serialize + ?Sized,
        R: DeserializeOwned,
    {
        self.request_json(Method::POST, path, body, false).await
    }

    pub async fn post_json_idempotent<T, R>(&self, path: &str, body: &T) -> HttpClientResult<R>
    where
        T: Serialize + ?Sized,
        R: DeserializeOwned,
    {
        self.request_json(Method::POST, path, body, true).await
    }

    async fn request_json<T, R>(
        &self,
        method: Method,
        path: &str,
        body: &T,
        idempotent: bool,
    ) -> HttpClientResult<R>
    where
        T: Serialize + ?Sized,
        R: DeserializeOwned,
    {
        let url = self.build_url(path);
        let context = RequestContext {
            method: method.clone(),
            path: path.to_string(),
            idempotent,
        };

        let mut attempt = 0;
        loop {
            let response = self
                .client
                .request(method.clone(), url.clone())
                .json(body)
                .send()
                .await;

            match response {
                Ok(response) => {
                    if !response.status().is_success() {
                        let status = response.status();
                        let body = response.text().await.unwrap_or_default();
                        let error = HttpClientError::Status { status, body };

                        if let Some(delay) =
                            self.retry_policy.should_retry(attempt, &context, &error)
                        {
                            attempt += 1;
                            tokio::time::sleep(delay).await;
                            continue;
                        }

                        return Err(error);
                    }

                    return response
                        .json::<R>()
                        .await
                        .map_err(HttpClientError::Deserialize);
                }
                Err(error) => {
                    let error = HttpClientError::Transport(error);
                    if let Some(delay) = self.retry_policy.should_retry(attempt, &context, &error) {
                        attempt += 1;
                        tokio::time::sleep(delay).await;
                        continue;
                    }
                    return Err(error);
                }
            }
        }
    }

    fn build_url(&self, path: &str) -> String {
        let base = self.config.base_url.trim_end_matches('/');
        let suffix = path.trim_start_matches('/');
        format!("{base}/{suffix}")
    }
}

#[cfg(test)]
mod tests {
    use super::{DefaultRetryPolicy, HttpClient, HttpClientConfig};
    use mockito::Server;
    use serde_json::json;
    use std::sync::Arc;
    use std::time::Duration;

    #[tokio::test]
    async fn config_reflects_overrides() {
        let config = HttpClientConfig::new("https://example.com")
            .with_timeout(Duration::from_secs(12))
            .with_user_agent("hl-sdk-test");
        let client = HttpClient::new(config).expect("client builds");

        assert_eq!(client.config().base_url, "https://example.com");
        assert_eq!(client.config().timeout, Duration::from_secs(12));
        assert_eq!(client.config().user_agent.as_deref(), Some("hl-sdk-test"));
    }

    #[tokio::test]
    async fn post_json_sends_user_agent_header() {
        let mut server = Server::new_async().await;
        let mock = server
            .mock("POST", "/test")
            .match_header("user-agent", "hl-sdk-test")
            .with_status(200)
            .with_body("{}");

        let mock = mock.create_async().await;
        let config = HttpClientConfig::new(server.url()).with_user_agent("hl-sdk-test");
        let client = HttpClient::new(config).expect("client builds");
        let response: serde_json::Value = client
            .post_json("/test", &json!({ "ok": true }))
            .await
            .expect("request succeeds");

        assert_eq!(response, json!({}));
        mock.assert_async().await;
    }

    #[tokio::test]
    async fn retries_only_for_idempotent_posts() {
        let mut server = Server::new_async().await;
        let error_mock = server
            .mock("POST", "/no-retry")
            .with_status(500)
            .expect(1)
            .create_async()
            .await;

        let policy = DefaultRetryPolicy::new(2, Duration::from_millis(1));
        let client =
            HttpClient::with_retry_policy(HttpClientConfig::new(server.url()), Arc::new(policy))
                .expect("client builds");

        let result: Result<serde_json::Value, _> = client.post_json("/no-retry", &json!({})).await;
        assert!(result.is_err());
        error_mock.assert_async().await;

        let mut server = Server::new_async().await;
        let retry_mock = server
            .mock("POST", "/retry")
            .with_status(500)
            .expect(1)
            .create_async()
            .await;
        let success_mock = server
            .mock("POST", "/retry")
            .with_status(200)
            .with_body("{\"ok\":true}")
            .expect(1)
            .create_async()
            .await;

        let policy = DefaultRetryPolicy::new(1, Duration::from_millis(1));
        let client =
            HttpClient::with_retry_policy(HttpClientConfig::new(server.url()), Arc::new(policy))
                .expect("client builds");

        let response: serde_json::Value = client
            .post_json_idempotent("/retry", &json!({}))
            .await
            .expect("request retries");

        assert_eq!(response, json!({ "ok": true }));
        retry_mock.assert_async().await;
        success_mock.assert_async().await;
    }
}
