use reqwest::StatusCode;
use serde::{Deserialize, Serialize};

#[derive(Debug, thiserror::Error)]
pub enum HttpClientError {
    #[error("request build failed: {0}")]
    Build(#[from] reqwest::Error),
    #[error("request failed: {0}")]
    Transport(reqwest::Error),
    #[error("unexpected status {status}: {body}")]
    Status { status: StatusCode, body: String },
    #[error("response deserialize failed: {0}")]
    Deserialize(reqwest::Error),
}

impl HttpClientError {
    pub fn is_retryable(&self) -> bool {
        match self {
            Self::Transport(_) => true,
            Self::Status { status, .. } => status.is_server_error(),
            _ => false,
        }
    }
}

pub type HttpClientResult<T> = Result<T, HttpClientError>;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "lowercase")]
pub enum ApiResponse<T> {
    Ok {
        #[serde(rename = "response", alias = "data")]
        data: T,
    },
    Err {
        message: String,
        #[serde(default, skip_serializing_if = "Option::is_none", alias = "error")]
        code: Option<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ApiStatusError {
    #[error("hyperliquid error: {message}")]
    Error {
        message: String,
        code: Option<String>,
    },
}

pub type ApiResult<T> = Result<T, ApiStatusError>;

impl<T> ApiResponse<T> {
    pub fn into_result(self) -> ApiResult<T> {
        match self {
            ApiResponse::Ok { data } => Ok(data),
            ApiResponse::Err { message, code } => Err(ApiStatusError::Error { message, code }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{ApiResponse, ApiStatusError};
    use serde_json::json;

    #[test]
    fn ok_response_round_trip() {
        let response = ApiResponse::Ok {
            data: json!({ "ok": true }),
        };
        let encoded = serde_json::to_string(&response).expect("serialize");
        assert_eq!(encoded, r#"{"status":"ok","response":{"ok":true}}"#);
        let decoded: ApiResponse<serde_json::Value> =
            serde_json::from_str(&encoded).expect("deserialize");
        assert_eq!(decoded, response);
    }

    #[test]
    fn err_response_into_result() {
        let response: ApiResponse<serde_json::Value> =
            serde_json::from_str(r#"{"status":"err","message":"invalid","error":"rejected"}"#)
                .expect("deserialize");

        assert_eq!(
            response.into_result(),
            Err(ApiStatusError::Error {
                message: "invalid".to_string(),
                code: Some("rejected".to_string()),
            })
        );
    }
}
