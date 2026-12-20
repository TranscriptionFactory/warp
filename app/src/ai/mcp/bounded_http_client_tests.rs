use std::convert::Infallible;
use std::time::Duration;

use axum::body::{Body, Bytes};
use axum::http::{HeaderValue, Response as HttpResponse};
use axum::routing::any;
use axum::Router;
use rmcp::model::{ClientRequest, InitializeRequest, RequestId};

use super::*;

async fn serve_response(
    content_type: &'static str,
    content_length: Option<usize>,
    body: impl Fn() -> Body + Clone + Send + Sync + 'static,
) -> anyhow::Result<Arc<str>> {
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0)).await?;
    let address = listener.local_addr()?;
    let app = Router::new().route(
        "/mcp",
        any(move || {
            let body = body();
            async move {
                let mut response = HttpResponse::new(body);
                response
                    .headers_mut()
                    .insert(CONTENT_TYPE, HeaderValue::from_static(content_type));
                if let Some(length) = content_length {
                    response.headers_mut().insert(
                        reqwest::header::CONTENT_LENGTH,
                        HeaderValue::from_str(&length.to_string()).unwrap(),
                    );
                }
                response
            }
        }),
    );
    tokio::spawn(async move { axum::serve(listener, app).await });
    Ok(format!("http://{address}/mcp").into())
}

fn client(limit: usize) -> BoundedHttpClient {
    BoundedHttpClient {
        client: reqwest::Client::builder().no_proxy().build().unwrap(),
        max_response_size: limit,
    }
}

fn initialize_request() -> ClientJsonRpcMessage {
    ClientJsonRpcMessage::request(
        ClientRequest::InitializeRequest(InitializeRequest::new(Default::default())),
        RequestId::Number(0),
    )
}

const JSON_REPLY: &str = r#"{"jsonrpc":"2.0","id":0,"result":{}}"#;

#[tokio::test]
async fn json_response_at_limit_parses() -> anyhow::Result<()> {
    let url = serve_response(JSON_MIME_TYPE, None, || Body::from(JSON_REPLY)).await?;
    let response = client(JSON_REPLY.len())
        .post_message(url, initialize_request(), None, None)
        .await?;
    assert!(matches!(response, StreamableHttpPostResponse::Json(..)));
    Ok(())
}

#[tokio::test]
async fn chunked_json_over_limit_is_rejected() -> anyhow::Result<()> {
    let url = serve_response(JSON_MIME_TYPE, None, || {
        Body::from_stream(stream::iter([
            Ok::<_, Infallible>(Bytes::from_static(JSON_REPLY.as_bytes())),
            Ok(Bytes::from_static(b" ")),
        ]))
    })
    .await?;
    let error = client(JSON_REPLY.len())
        .post_message(url, initialize_request(), None, None)
        .await
        .expect_err("oversized JSON must not be parsed");
    assert!(matches!(error, HttpError::UnexpectedServerResponse(_)));
    assert!(error.to_string().contains("maximum size"));
    Ok(())
}

#[tokio::test]
async fn oversized_content_length_is_rejected_before_body_arrives() -> anyhow::Result<()> {
    let url = serve_response(JSON_MIME_TYPE, Some(100), || {
        Body::from_stream(stream::pending::<Result<Bytes, Infallible>>())
    })
    .await?;
    let response = tokio::time::timeout(
        Duration::from_secs(2),
        client(10).client.get(url.as_ref()).send(),
    )
    .await??;
    assert_eq!(response.content_length(), Some(100));
    let error = tokio::time::timeout(Duration::from_secs(2), read_bounded_body(response, 10))
        .await?
        .expect_err("oversized declared body must be rejected");
    assert!(error.to_string().contains("maximum size"));
    Ok(())
}

#[test]
fn sse_limit_resets_at_blank_lines_across_chunks() {
    let mut size = SseEventSize::default();
    for chunk in [b"data: a\r\n\r".as_slice(), b"\ndata: b\n", b"\n", b"data: c\n"] {
        size.observe(chunk, 12).unwrap();
    }
    assert!(size.observe(b"data: d\n", 12).is_err());
}

#[test]
fn sse_bare_carriage_returns_do_not_reset_limit() {
    let mut size = SseEventSize::default();
    assert!(size.observe(b"data: a\r\rdata: b", 12).is_err());
}

#[tokio::test]
async fn oversized_sse_response_ends_post_and_get_streams() -> anyhow::Result<()> {
    let url = serve_response(EVENT_STREAM_MIME_TYPE, None, || {
        Body::from_stream(stream::iter([
            Ok::<_, Infallible>(Bytes::from_static(b"data: 123456")),
            Ok(Bytes::from_static(b"78901234567890")),
        ]))
    })
    .await?;
    let client = client(16);
    let response = client
        .post_message(url.clone(), initialize_request(), None, None)
        .await?;
    let StreamableHttpPostResponse::Sse(post_stream, _) = response else {
        panic!("expected SSE response");
    };
    let get_stream = client.get_stream(url, "session".into(), None, None).await?;

    for mut events in [post_stream, get_stream] {
        let error = events.next().await.expect("expected size error").unwrap_err();
        assert!(error.to_string().contains("maximum size"));
        assert!(events.next().await.is_none());
    }
    Ok(())
}

#[tokio::test]
async fn multiple_sse_events_can_exceed_limit_in_total() -> anyhow::Result<()> {
    let url = serve_response(EVENT_STREAM_MIME_TYPE, None, || {
        Body::from("data: a\n\ndata: b\n\n")
    })
    .await?;
    let mut events = client(9).get_stream(url, "session".into(), None, None).await?;
    assert_eq!(events.next().await.unwrap()?.data.as_deref(), Some("a"));
    assert_eq!(events.next().await.unwrap()?.data.as_deref(), Some("b"));
    assert!(events.next().await.is_none());
    Ok(())
}
