use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::sync::atomic::Ordering::Relaxed;
use std::time::Duration;

use axum::extract::ws::close_code::POLICY;
use axum::extract::ws::{CloseFrame, Message, WebSocket};
use axum::extract::{State, WebSocketUpgrade};
use axum::response::Response;
use constant_time_eq::constant_time_eq;
use futures_util::stream::{SplitSink, SplitStream};
use futures_util::{SinkExt, StreamExt};
use log::{debug, warn};
use tokio::sync::{broadcast, mpsc};
use tokio::time::sleep;
use tokio::{join, select, spawn};
use tokio_util::sync::CancellationToken;

use crate::AppState;
use crate::error::ErrorDetail;
use crate::webui::events::Event;

pub async fn handler(State(state): State<AppState>, ws: WebSocketUpgrade) -> Response {
    ws.on_upgrade(async |ws| {
        let (send, recv) = ws.split();
        let (send_tx, send_rx) = mpsc::channel(100);
        let disconnect = CancellationToken::new();
        let send_fut = spawn(send_task(send, send_rx, disconnect.clone()));
        let recv_fut = spawn(receive_task(recv, state, send_tx, disconnect));
        let _ = join!(send_fut, recv_fut);
    })
}

fn authorize(token: &str, input: &str) -> bool {
    if token.is_empty() {
        true
    } else {
        constant_time_eq(token.as_bytes(), input.as_bytes())
    }
}

async fn send_task(
    mut sink: SplitSink<WebSocket, Message>,
    mut queue: mpsc::Receiver<Message>,
    disconnect: CancellationToken,
) {
    loop {
        let Some(message) = queue.recv().await else {
            break;
        };
        if let Err(err) = sink.send(message).await {
            warn!("Send WebSocket message failed: {err}");
            break;
        }
    }
    debug!("Stopping send_task.");
    disconnect.cancel();
}

async fn receive_task(
    mut stream: SplitStream<WebSocket>,
    state: AppState,
    send_tx: mpsc::Sender<Message>,
    disconnect: CancellationToken,
) {
    let mut authorizing = true;
    let authorized = Arc::new(AtomicBool::new(false));
    let authorize_cancel = CancellationToken::new();
    spawn(check_identify(
        authorized.clone(),
        authorize_cancel.clone(),
        send_tx.clone(),
    ));
    loop {
        select! {
            message = stream.next() => {
                let Some(Ok(message)) = message else {
                    break;
                };
                if let Message::Text(data) = message {
                    if !authorizing {
                        warn!("Multiple IDENTIFY received.");
                    }
                    authorizing = false;
                    if !authorize(&state.settings.token, &data) {
                        warn!("Invalid WebSocket token received.");
                        if let Err(err) = send_tx
                            .send(Message::Close(Some(CloseFrame {
                                code: POLICY,
                                reason: serde_json::to_string(&ErrorDetail {
                                    code: "INVALID_TOKEN".into(),
                                    message: "Token 无效。".into()
                                })
                                .unwrap()
                                .into(),
                            })))
                            .await
                        {
                            warn!("Enqueue WebSocket message failed: {err}");
                        }
                        break;
                    }
                    debug!("Authorized WebSocket.");
                    authorized.store(true, Relaxed);
                    authorize_cancel.cancel();
                    if let Err(err) = send_tx
                        .send(Message::Text(
                            serde_json::to_string(&Event::Authorized)
                            .unwrap()
                            .into(),
                        ))
                        .await
                    {
                        warn!("Enqueue WebSocket message failed: {err}");
                    };
                    spawn(send_events(
                        state.webui_events.subscribe(),
                        disconnect.clone(),
                        send_tx.clone(),
                    ));
                }
            }
            _ = disconnect.cancelled() => break,
        }
    }
    debug!("Stopping receive_task.");
    authorize_cancel.cancel();
    disconnect.cancel();
}

async fn check_identify(
    authorized: Arc<AtomicBool>,
    cancel: CancellationToken,
    send_queue: mpsc::Sender<Message>,
) {
    select! {
        _ = sleep(Duration::from_secs(30)) => {
            if !authorized.load(Relaxed) {
                warn!("Token not received");
                if let Err(err) = send_queue
                    .send(Message::Close(Some(CloseFrame {
                        code: POLICY,
                        reason: serde_json::to_string(&ErrorDetail {
                            code: "MISSING_TOKEN".into(),
                            message: "未收到 Token。".into(),
                        })
                        .unwrap()
                        .into(),
                    })))
                    .await
                {
                    warn!("Enqueue WebSocket message failed: {err}");
                }
            }
        }
        _ = cancel.cancelled() => {}
    }
    debug!("Stopping check_identify.");
}

async fn send_events(
    mut event_rx: broadcast::Receiver<Event>,
    cancellation_token: CancellationToken,
    send_tx: mpsc::Sender<Message>,
) {
    loop {
        select! {
            _ = async {
                let event = match event_rx.recv().await {
                    Ok(update) => update,
                    Err(err) => {
                        warn!("Receive channel is lagging behind: {:?}", err);
                        return;
                    }
                };
                let serialized = match serde_json::to_string(&event) {
                    Ok(data) => data,
                    Err(err) => {
                        warn!("Failed to serialize event: {:?}", err);
                        return;
                    }
                };
                match send_tx.send(Message::Text(serialized.into())).await {
                    Ok(_) => (),
                    Err(err) => warn!("Failed to send event: {:?}", err),
                }
            } => (),
            _ = cancellation_token.cancelled() => break,
        }
    }
    debug!("Stopping send_events.");
}
