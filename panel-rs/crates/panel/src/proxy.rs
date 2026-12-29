//! Open WebUI reverse proxy (catch-all) + `/ws/*` websocket bridge.

use crate::AppState;
use axum::Json;
use axum::body::Body;
use axum::extract::ws::{Message as AxMsg, WebSocket, WebSocketUpgrade};
use axum::extract::{Path, RawQuery, Request, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use futures_util::{SinkExt, StreamExt};
use serde_json::json;
use tokio_tungstenite::tungstenite::Message as TMsg;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;

/// Hop-by-hop headers never forwarded (panel.py `HOP`).
const HOP: [&str; 10] = [
    "content-length",
    "transfer-encoding",
    "connection",
    "host",
    "keep-alive",
    "proxy-authenticate",
    "proxy-authorization",
    "te",
    "trailers",
    "upgrade",
];

fn is_hop(name: &str) -> bool {
    HOP.contains(&name)
}

/// Catch-all: everything not matched by a panel route goes to Open WebUI.
/// Streaming pass-through, bodies streamed both directions.
pub async fn webui_proxy(State(st): State<AppState>, req: Request) -> Response {
    let (parts, body) = req.into_parts();
    let path_q = parts
        .uri
        .path_and_query()
        .map(|p| p.as_str().to_string())
        .unwrap_or_else(|| "/".to_string());
    let url = format!("http://127.0.0.1:{}{}", st.cfg.webui_port, path_q);

    let mut headers = reqwest::header::HeaderMap::new();
    for (name, value) in parts.headers.iter() {
        if is_hop(name.as_str()) {
            continue;
        }
        headers.append(name.clone(), value.clone());
    }

    let req_body = reqwest::Body::wrap_stream(body.into_data_stream());
    let upstream = st
        .http
        .request(parts.method.clone(), &url)
        .headers(headers)
        .body(req_body)
        .send()
        .await;

    match upstream {
        Ok(resp) => {
            let status =
                StatusCode::from_u16(resp.status().as_u16()).unwrap_or(StatusCode::BAD_GATEWAY);
            let mut out_headers = HeaderMap::new();
            for (name, value) in resp.headers().iter() {
                if is_hop(name.as_str()) {
                    continue;
                }
                out_headers.append(name.clone(), value.clone());
            }
            let stream = resp
                .bytes_stream()
                .map(|r| r.map_err(std::io::Error::other));
            let mut res = Response::new(Body::from_stream(stream));
            *res.status_mut() = status;
            *res.headers_mut() = out_headers;
            res
        }
        Err(_) => (
            StatusCode::BAD_GATEWAY,
            Json(json!({
                "detail": format!("Open WebUI not reachable on :{}", st.cfg.webui_port)
            })),
        )
            .into_response(),
    }
}

/// `/ws/{path}` -> `ws://127.0.0.1:WEBUI_PORT/ws/{path}` bridge (socket.io).
pub async fn ws_bridge(
    State(st): State<AppState>,
    Path(path): Path<String>,
    RawQuery(query): RawQuery,
    headers: HeaderMap,
    ws: WebSocketUpgrade,
) -> Response {
    let mut url = format!("ws://127.0.0.1:{}/ws/{}", st.cfg.webui_port, path);
    if let Some(q) = query.filter(|q| !q.is_empty()) {
        url.push('?');
        url.push_str(&q);
    }
    let cookie = headers
        .get(axum::http::header::COOKIE)
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string());
    ws.on_upgrade(move |socket| bridge(socket, url, cookie))
}

async fn bridge(socket: WebSocket, url: String, cookie: Option<String>) {
    let mut req = match url.into_client_request() {
        Ok(r) => r,
        Err(_) => {
            let mut s = socket;
            let _ = s.close().await;
            return;
        }
    };
    if let Some(c) = cookie
        && let Ok(v) = c.parse()
    {
        req.headers_mut().insert("Cookie", v);
    }
    let upstream = match tokio_tungstenite::connect_async(req).await {
        Ok((ws, _)) => ws,
        Err(_) => {
            let mut s = socket;
            let _ = s.close().await;
            return;
        }
    };

    let (mut client_tx, mut client_rx) = socket.split();
    let (mut up_tx, mut up_rx) = upstream.split();

    let client_to_upstream = async {
        while let Some(Ok(msg)) = client_rx.next().await {
            let out = match msg {
                AxMsg::Text(t) => TMsg::Text(t.to_string().into()),
                AxMsg::Binary(b) => TMsg::Binary(b.to_vec().into()),
                AxMsg::Ping(p) => TMsg::Ping(p.to_vec().into()),
                AxMsg::Pong(p) => TMsg::Pong(p.to_vec().into()),
                AxMsg::Close(_) => {
                    let _ = up_tx.send(TMsg::Close(None)).await;
                    break;
                }
            };
            if up_tx.send(out).await.is_err() {
                break;
            }
        }
    };

    let upstream_to_client = async {
        while let Some(Ok(msg)) = up_rx.next().await {
            let out = match msg {
                TMsg::Text(t) => AxMsg::Text(t.as_str().into()),
                TMsg::Binary(b) => AxMsg::Binary(b),
                TMsg::Ping(p) => AxMsg::Ping(p),
                TMsg::Pong(p) => AxMsg::Pong(p),
                TMsg::Close(_) => {
                    let _ = client_tx.send(AxMsg::Close(None)).await;
                    break;
                }
                TMsg::Frame(_) => continue,
            };
            if client_tx.send(out).await.is_err() {
                break;
            }
        }
    };

    tokio::select! {
        _ = client_to_upstream => {}
        _ = upstream_to_client => {}
    }
}
