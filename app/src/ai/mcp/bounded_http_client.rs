use std::borrow::Cow;
use std::sync::Arc;

use futures::stream::{self, BoxStream};
use futures::StreamExt;
use reqwest::header::{ACCEPT, CONTENT_TYPE, WWW_AUTHENTICATE};
use reqwest::{Response, StatusCode};
use rmcp::model::{ClientJsonRpcMessage, ServerJsonRpcMessage};
use rmcp::transport::common::http_header::{
    EVENT_STREAM_MIME_TYPE, HEADER_LAST_EVENT_ID, HEADER_SESSION_ID, JSON_MIME_TYPE,
};
use rmcp::transport::streamable_http_client::{
    AuthRequiredError, SseError, StreamableHttpClient, StreamableHttpError,
    StreamableHttpPostResponse,
};
use sse_stream::{Sse, SseStream};

// Match the upstream rmcp limits (RUSTSEC-2026-0462).
const MAX_RESPONSE_SIZE: usize = 16 * 1024 * 1024;

type HttpError = StreamableHttpError<reqwest::Error>;
type SseResponse = BoxStream<'static, Result<Sse, SseError>>;

/// A Streamable HTTP client that bounds JSON bodies and individual SSE events.
#[derive(Clone, Debug)]
pub(super) struct BoundedHttpClient {
    client: reqwest::Client,
    max_response_size: usize,
}

impl BoundedHttpClient {
    pub(super) fn new(client: reqwest::Client) -> Self {
        Self {
            client,
            max_response_size: MAX_RESPONSE_SIZE,
        }
    }
}

async fn read_bounded_body(mut response: Response, limit: usize) -> Result<Vec<u8>, HttpError> {
    let too_large = || {
        HttpError::UnexpectedServerResponse(
            format!("HTTP response body exceeded the maximum size of {limit} bytes").into(),
        )
    };
    if response.content_length().is_some_and(|length| length > limit as u64) {
        return Err(too_large());
    }

    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        if chunk.len() > limit - body.len() {
            return Err(too_large());
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

#[derive(Default)]
struct SseEventSize {
    bytes: usize,
    line_bytes: usize,
    line_is_cr: bool,
}

impl SseEventSize {
    // Count raw bytes until a blank LF or CRLF line. Match the pinned SSE parser's
    // LF-based line splitting; a bare CR must not reset the event size.
    fn observe(&mut self, chunk: &[u8], limit: usize) -> std::io::Result<()> {
        for &byte in chunk {
            self.bytes += 1;
            if self.bytes > limit {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::InvalidData,
                    format!("SSE event exceeded the maximum size of {limit} bytes"),
                ));
            }
            if byte == b'\n' {
                if self.line_bytes == 0 || (self.line_bytes == 1 && self.line_is_cr) {
                    self.bytes = 0;
                }
                self.line_bytes = 0;
            } else {
                self.line_is_cr = self.line_bytes == 0 && byte == b'\r';
                self.line_bytes += 1;
            }
        }
        Ok(())
    }
}

fn bounded_sse_stream(response: Response, limit: usize) -> SseResponse {
    let stream = stream::unfold(
        Some((response, SseEventSize::default())),
        move |state| async move {
            let (mut response, mut size) = state?;
            match response.chunk().await {
                Ok(Some(chunk)) => match size.observe(&chunk, limit) {
                    Ok(()) => Some((Ok(chunk), Some((response, size)))),
                    Err(error) => Some((Err(error), None)),
                },
                Ok(None) => None,
                Err(error) => Some((Err(std::io::Error::other(error)), None)),
            }
        },
    );
    SseStream::from_byte_stream(stream).boxed()
}

impl StreamableHttpClient for BoundedHttpClient {
    type Error = reqwest::Error;

    async fn get_stream(
        &self,
        uri: Arc<str>,
        session_id: Arc<str>,
        last_event_id: Option<String>,
        auth_token: Option<String>,
    ) -> Result<SseResponse, HttpError> {
        let mut request = self
            .client
            .get(uri.as_ref())
            .header(ACCEPT, [EVENT_STREAM_MIME_TYPE, JSON_MIME_TYPE].join(", "))
            .header(HEADER_SESSION_ID, session_id.as_ref());
        if let Some(last_event_id) = last_event_id {
            request = request.header(HEADER_LAST_EVENT_ID, last_event_id);
        }
        if let Some(auth_token) = auth_token {
            request = request.bearer_auth(auth_token);
        }
        let response = request.send().await?;
        if response.status() == StatusCode::METHOD_NOT_ALLOWED {
            return Err(HttpError::ServerDoesNotSupportSse);
        }
        let response = response.error_for_status()?;
        match response.headers().get(CONTENT_TYPE) {
            Some(ct)
                if ct.as_bytes().starts_with(EVENT_STREAM_MIME_TYPE.as_bytes())
                    || ct.as_bytes().starts_with(JSON_MIME_TYPE.as_bytes()) =>
            {
                Ok(bounded_sse_stream(response, self.max_response_size))
            }
            content_type => Err(HttpError::UnexpectedContentType(
                content_type.map(|ct| String::from_utf8_lossy(ct.as_bytes()).into_owned()),
            )),
        }
    }

    async fn delete_session(
        &self,
        uri: Arc<str>,
        session_id: Arc<str>,
        auth_token: Option<String>,
    ) -> Result<(), HttpError> {
        // rmcp's DELETE implementation drops the response without reading its body.
        self.client.delete_session(uri, session_id, auth_token).await
    }

    async fn post_message(
        &self,
        uri: Arc<str>,
        message: ClientJsonRpcMessage,
        session_id: Option<Arc<str>>,
        auth_token: Option<String>,
    ) -> Result<StreamableHttpPostResponse, HttpError> {
        let mut request = self
            .client
            .post(uri.as_ref())
            .header(ACCEPT, [EVENT_STREAM_MIME_TYPE, JSON_MIME_TYPE].join(", "));
        if let Some(auth_token) = auth_token {
            request = request.bearer_auth(auth_token);
        }
        if let Some(session_id) = session_id {
            request = request.header(HEADER_SESSION_ID, session_id.as_ref());
        }
        let response = request.json(&message).send().await?;
        if response.status() == StatusCode::UNAUTHORIZED {
            if let Some(header) = response.headers().get(WWW_AUTHENTICATE) {
                let header = header
                    .to_str()
                    .map_err(|_| {
                        HttpError::UnexpectedServerResponse(Cow::from(
                            "invalid www-authenticate header value",
                        ))
                    })?
                    .to_string();
                return Err(HttpError::AuthRequired(AuthRequiredError {
                    www_authenticate_header: header,
                }));
            }
        }
        let status = response.status();
        // Error responses are not read.
        let response = response.error_for_status()?;
        if matches!(status, StatusCode::ACCEPTED | StatusCode::NO_CONTENT) {
            return Ok(StreamableHttpPostResponse::Accepted);
        }
        let session_id = response
            .headers()
            .get(HEADER_SESSION_ID)
            .and_then(|v| v.to_str().ok())
            .map(str::to_owned);
        match response.headers().get(CONTENT_TYPE) {
            Some(ct) if ct.as_bytes().starts_with(EVENT_STREAM_MIME_TYPE.as_bytes()) => {
                Ok(StreamableHttpPostResponse::Sse(
                    bounded_sse_stream(response, self.max_response_size),
                    session_id,
                ))
            }
            Some(ct) if ct.as_bytes().starts_with(JSON_MIME_TYPE.as_bytes()) => {
                let body = read_bounded_body(response, self.max_response_size).await?;
                let message: ServerJsonRpcMessage = serde_json::from_slice(&body)?;
                Ok(StreamableHttpPostResponse::Json(message, session_id))
            }
            content_type => Err(HttpError::UnexpectedContentType(
                content_type.map(|ct| String::from_utf8_lossy(ct.as_bytes()).into_owned()),
            )),
        }
    }
}

#[cfg(test)]
#[path = "bounded_http_client_tests.rs"]
mod tests;
