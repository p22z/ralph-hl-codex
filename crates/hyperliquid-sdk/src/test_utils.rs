use mockito::{Mock, Server, ServerGuard};
use std::fs;
use std::path::{Path, PathBuf};

pub struct MockServer {
    server: ServerGuard,
}

impl MockServer {
    pub async fn new() -> Self {
        Self {
            server: Server::new_async().await,
        }
    }

    pub fn url(&self) -> String {
        self.server.url()
    }

    pub async fn mock_json(
        &mut self,
        method: &str,
        path: &str,
        status: usize,
        fixture: &str,
    ) -> Mock {
        let body = load_fixture(fixture);
        self.server
            .mock(method, path)
            .with_status(status)
            .with_header("content-type", "application/json")
            .with_body(body)
            .create_async()
            .await
    }
}

pub fn load_fixture(fixture: &str) -> String {
    let path = fixture_path(fixture);
    fs::read_to_string(&path).unwrap_or_else(|err| {
        panic!(
            "failed to read fixture {} at {}: {}",
            fixture,
            path.display(),
            err
        )
    })
}

fn fixture_path(fixture: &str) -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    root.join("tests").join("fixtures").join(fixture)
}

#[cfg(test)]
mod tests {
    use super::MockServer;
    use crate::{HttpClient, HttpClientConfig};
    use serde_json::json;

    #[tokio::test]
    async fn mock_server_serves_fixture_body() {
        let mut server = MockServer::new().await;
        let mock = server
            .mock_json("POST", "/fixture", 200, "sample-response.json")
            .await;

        let client = HttpClient::new(HttpClientConfig::new(server.url())).expect("client builds");
        let response: serde_json::Value = client
            .post_json("/fixture", &json!({ "ping": true }))
            .await
            .expect("fixture response");

        assert_eq!(
            response,
            json!({ "status": "ok", "response": { "value": 42 } })
        );
        mock.assert_async().await;
    }
}
