use std::sync::atomic::AtomicBool;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::extract::ws::close_code::POLICY;
use axum::extract::ws::{CloseFrame, Message, WebSocket};
use axum::extract::{State, WebSocketUpgrade};
use axum::response::Response;
use constant_time_eq::constant_time_eq;
use futures_util::stream::{SplitSink, SplitStream};
use futures_util::{SinkExt, StreamExt};
use log::{debug, trace, warn};
use presence_rs::Presence;
use tokio::sync::{broadcast, mpsc};
use tokio::time::sleep;
use tokio::{join, select, spawn};
use tokio_util::sync::CancellationToken;

use crate::AppState;
use crate::satori::events::EventPublisher;
use crate::satori::login::get_login;
use crate::satori::types::{Event, WsOp, WsReadyBody};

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

fn authorize(token: &str, input: &Presence<String>) -> bool {
    if token.is_empty() {
        true
    } else if let Presence::Some(input) = input {
        constant_time_eq(token.as_bytes(), input.as_bytes())
    } else {
        false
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
    let last_heartbeat = Arc::new(Mutex::new(None));
    spawn(check_identify(
        authorized.clone(),
        authorize_cancel.clone(),
        send_tx.clone(),
    ));
    let mut handle_op = async |op: WsOp| match op {
        WsOp::Identify(identify) => {
            if !authorizing {
                warn!("Multiple IDENTIFY received.");
            }
            authorizing = false;
            if !authorize(&state.settings.token, &identify.token) {
                warn!("Invalid WebSocket token received.");
                if let Err(err) = send_tx
                    .send(Message::Close(Some(CloseFrame {
                        code: POLICY,
                        reason: "Invalid token.".into(),
                    })))
                    .await
                {
                    warn!("Enqueue WebSocket message failed: {err}");
                }
                return;
            }
            debug!("Authorized WebSocket.");
            authorized.store(true, Relaxed);
            authorize_cancel.cancel();
            if let Err(err) = send_tx
                .send(Message::Text(
                    serde_json::to_string(&WsOp::Ready(WsReadyBody {
                        logins: vec![get_login()],
                        proxy_urls: Vec::new(),
                    }))
                    .unwrap()
                    .into(),
                ))
                .await
            {
                warn!("Enqueue WebSocket message failed: {err}");
            };
            spawn(check_heartbeat(
                last_heartbeat.clone(),
                disconnect.clone(),
                send_tx.clone(),
            ));
            spawn(send_events(
                state.bot_events.subscribe(),
                disconnect.clone(),
                send_tx.clone(),
            ));
            if let Presence::Some(sn) = identify.sn {
                recovery_events(&state.bot_events, sn, send_tx.clone()).await;
            }
        }
        WsOp::Ping => {
            trace!("WebSocket received PING.");
            *last_heartbeat.lock().unwrap() = Some(Instant::now());
            if let Err(err) = send_tx
                .send(Message::Text(
                    serde_json::to_string(&WsOp::Pong).unwrap().into(),
                ))
                .await
            {
                warn!("Enqueue WebSocket message failed: {err}");
            }
        }
        _ => warn!("{:?} should not be received.", op),
    };
    loop {
        select! {
            message = stream.next() => {
                let Some(Ok(message)) = message else {
                    break;
                };
                match message {
                    Message::Text(data) => {
                        match serde_json::from_str(&data) {
                            Ok(op) => handle_op(op).await,
                            Err(err) => warn!("Unable to deserialize payload: {err}"),
                        };
                    }
                    Message::Binary(data) => {
                        match serde_json::from_slice(&data) {
                            Ok(op) => handle_op(op).await,
                            Err(err) => warn!("Unable to deserialize payload: {err}"),
                        };
                    }
                    _ => {} // Axum automatically handle ping, pong or close.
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
                warn!("IDENTIFY not received");
                if let Err(err) = send_queue
                    .send(Message::Close(Some(CloseFrame {
                        code: POLICY,
                        reason: "IDENTIFY not received".into(),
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

async fn check_heartbeat(
    last_heartbeat: Arc<Mutex<Option<Instant>>>,
    cancel: CancellationToken,
    send_tx: mpsc::Sender<Message>,
) {
    let mut running = true;
    select! {
        _ = sleep(Duration::from_secs(30)) => (),
        _ = cancel.cancelled() => running = false,
    };
    let next_heartbeat_duration = async || match *last_heartbeat.lock().unwrap() {
        Some(last_heartbeat) => {
            let elapsed = Instant::now() - last_heartbeat;
            let max_elapsed = Duration::from_secs(30);
            if elapsed > max_elapsed {
                None
            } else {
                Some(max_elapsed - elapsed)
            }
        }
        None => None,
    };
    while running {
        let Some(duration) = next_heartbeat_duration().await else {
            warn!("PING not received.");
            if let Err(err) = send_tx
                .send(Message::Close(Some(CloseFrame {
                    code: POLICY,
                    reason: "PING not received.".into(),
                })))
                .await
            {
                warn!("Enqueue WebSocket message failed: {err}")
            };
            break;
        };
        select! {
            _ = sleep(duration) => (),
            _ = cancel.cancelled() => running = false,
        }
    }
    debug!("Stopping check_heartbeat.");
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
                let serialized = match serde_json::to_string(&WsOp::Event(Box::new(event))) {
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

async fn recovery_events(publisher: &EventPublisher, sn: u32, send_tx: mpsc::Sender<Message>) {
    for event in publisher.recovery_from(sn) {
        let serialized = match serde_json::to_string(&WsOp::Event(Box::new(event))) {
            Ok(data) => data,
            Err(err) => {
                warn!("Failed to serialize event: {:?}", err);
                continue;
            }
        };
        if let Err(err) = send_tx.send(Message::Text(serialized.into())).await {
            warn!("Failed to send event: {:?}", err);
        }
    }
}
