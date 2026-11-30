//! Minimal JT/T 809 main-link server: login, logout and link-test only.
//!
//! This is the Phase-2 transport seam, not a full 809 business gateway.
//! Business message forwarding and regulator interop remain future work.

use std::{io, time::Duration};

use crate::db::Db;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
};

use super::jt809::{
    Jt809Ack, Jt809BusinessEnvelope, Jt809Frame, Jt809Login, Jt809LoginResponse, Jt809Logout,
    MSG_LINKTEST_REQUEST, MSG_LINKTEST_RESPONSE, MSG_LOGIN_REQUEST, MSG_LOGIN_RESPONSE,
    MSG_LOGOUT_REQUEST, MSG_LOGOUT_RESPONSE, MSG_PLATFORM_ACK, MSG_UP_DYNAMIC, MSG_UP_PLATFORM,
    MSG_UP_WARN,
};

const MAX_FRAME_BUFFER: usize = 1024 * 1024;

/// Serve until the listener fails. Spawned by `lib.rs` when `TSP_JT809_ADDR`
/// is configured.
pub async fn serve(addr: &str) -> io::Result<()> {
    serve_with_db(addr, None).await
}

pub async fn serve_with_db(addr: &str, db: Option<Db>) -> io::Result<()> {
    let listener = TcpListener::bind(addr).await?;
    serve_listener_with_db(listener, db).await
}

pub async fn serve_listener(listener: TcpListener) -> io::Result<()> {
    serve_listener_with_db(listener, None).await
}

pub async fn serve_listener_with_db(listener: TcpListener, db: Option<Db>) -> io::Result<()> {
    loop {
        let (stream, peer) = listener.accept().await?;
        let db = db.clone();
        tokio::spawn(async move {
            if let Err(error) = handle(stream, db).await {
                tracing::warn!(%peer, %error, "JT809 main link closed");
            }
        });
    }
}

fn authorize(login: &Jt809Login) -> bool {
    let Ok(expected_user) = std::env::var("TSP_JT809_USER") else {
        // Development default: no configured account means accept. Production
        // profiles must set TSP_JT809_USER/TSP_JT809_PASSWORD.
        return true;
    };
    let Ok(user_id) = expected_user.parse::<u32>() else {
        return false;
    };
    let expected_password = std::env::var("TSP_JT809_PASSWORD").unwrap_or_default();
    login.user_id == user_id && expected_password.is_empty()
        || (login.user_id == user_id && login.password == expected_password)
}

async fn response(stream: &mut TcpStream, msg_id: u16, sn: u32, result: u8) -> io::Result<()> {
    let frame = Jt809Frame {
        msg_id,
        msg_sn: sn,
        encrypt: 0,
        compress: 0,
        body: Jt809LoginResponse {
            result,
            tail: Vec::new(),
        }
        .encode(),
    };
    stream.write_all(&frame.encode()).await
}

async fn acknowledge(stream: &mut TcpStream, sn: u32, result: u8) -> io::Result<()> {
    let frame = Jt809Frame {
        msg_id: MSG_PLATFORM_ACK,
        msg_sn: sn,
        encrypt: 0,
        compress: 0,
        body: Jt809Ack { ack_sn: sn, result }.encode(),
    };
    stream.write_all(&frame.encode()).await
}

async fn handle(mut stream: TcpStream, db: Option<Db>) -> io::Result<()> {
    let mut buffer = Vec::new();
    let mut chunk = [0u8; 4096];
    loop {
        let read = tokio::time::timeout(Duration::from_secs(180), stream.read(&mut chunk))
            .await
            .map_err(|_| io::Error::new(io::ErrorKind::TimedOut, "JT809 idle timeout"))??;
        if read == 0 {
            return Ok(());
        }
        buffer.extend_from_slice(&chunk[..read]);
        if buffer.len() > MAX_FRAME_BUFFER {
            return Err(io::Error::other("JT809 frame buffer limit"));
        }
        loop {
            let Some(start) = buffer.iter().position(|byte| *byte == 0x5b) else {
                buffer.clear();
                break;
            };
            let Some(relative_end) = buffer[start + 1..].iter().position(|byte| *byte == 0x5d)
            else {
                if start > 0 {
                    buffer.drain(..start);
                }
                break;
            };
            let end = start + 1 + relative_end;
            let raw: Vec<u8> = buffer[start..=end].to_vec();
            buffer.drain(..=end);
            let frame = match Jt809Frame::decode(&raw) {
                Ok(frame) => frame,
                Err(error) => {
                    tracing::debug!(%error, "invalid JT809 frame");
                    continue;
                }
            };
            match frame.msg_id {
                MSG_LOGIN_REQUEST => {
                    let login = Jt809Login::decode(&frame.body);
                    let result = if login.as_ref().is_ok_and(authorize) {
                        0
                    } else {
                        1
                    };
                    response(&mut stream, MSG_LOGIN_RESPONSE, frame.msg_sn, result).await?;
                }
                MSG_LINKTEST_REQUEST => {
                    response(&mut stream, MSG_LINKTEST_RESPONSE, frame.msg_sn, 0).await?;
                }
                MSG_LOGOUT_REQUEST => {
                    // Decode for validation, then acknowledge and close.
                    if Jt809Logout::decode(&frame.body).is_err() {
                        response(&mut stream, MSG_LOGOUT_RESPONSE, frame.msg_sn, 1).await?;
                    } else {
                        response(&mut stream, MSG_LOGOUT_RESPONSE, frame.msg_sn, 0).await?;
                    }
                    return Ok(());
                }
                MSG_UP_DYNAMIC | MSG_UP_PLATFORM | MSG_UP_WARN => {
                    let result = if let Ok(envelope) = Jt809BusinessEnvelope::decode(&frame.body) {
                        let body_hex = envelope
                            .data
                            .iter()
                            .map(|byte| format!("{byte:02x}"))
                            .collect::<String>();
                        match &db {
                            Some(db) => {
                                if let Err(error) = db
                                    .record_jt809_inbound(
                                        frame.msg_id,
                                        envelope.sub_type,
                                        &body_hex,
                                    )
                                    .await
                                {
                                    tracing::warn!(%error, "failed to persist JT809 envelope");
                                    1
                                } else {
                                    0
                                }
                            }
                            None => 0,
                        }
                    } else {
                        1
                    };
                    acknowledge(&mut stream, frame.msg_sn, result).await?;
                }
                _ => {
                    tracing::debug!(
                        msg_id = format!("0x{:04x}", frame.msg_id),
                        "unsupported JT809 main-link message"
                    );
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::standards::jt809::{
        Jt809Connection, Jt809Inbound, Jt809SessionState, SUB_REALTIME_LOCATION,
    };
    use tokio::net::TcpListener;

    #[tokio::test]
    async fn login_and_linktest_are_acknowledged() {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().expect("addr");
        let server = tokio::spawn(async move { serve_listener(listener).await });
        let login = Jt809Login {
            user_id: 1,
            password: "secret".to_string(),
            center_id: 1,
            down_link_ip: "127.0.0.1".to_string(),
            down_link_port: 9001,
        };
        let mut connection = Jt809Connection::connect_and_login(&addr.to_string(), &login, 4)
            .await
            .expect("login");
        assert_eq!(
            connection.link().state(),
            Jt809SessionState::Online,
            "login response should authenticate"
        );
        let sn = connection
            .send_frame(MSG_LINKTEST_REQUEST, Vec::new())
            .await
            .expect("linktest");
        let inbound = connection.receive().await.expect("linktest response");
        assert_eq!(
            inbound,
            crate::standards::jt809::Jt809Inbound::Unknown {
                msg_id: MSG_LINKTEST_RESPONSE
            }
        );
        let _ = sn;
        let body = Jt809BusinessEnvelope {
            sub_type: SUB_REALTIME_LOCATION,
            data: vec![1, 2, 3],
        }
        .encode();
        let business_sn = connection
            .send_frame(MSG_UP_DYNAMIC, body)
            .await
            .expect("business");
        match connection.receive().await.expect("business ack") {
            Jt809Inbound::Ack(ack) => {
                assert_eq!(ack.ack_sn, business_sn);
                assert_eq!(ack.result, 0);
            }
            other => panic!("expected platform ack, got {other:?}"),
        }
        server.abort();
        let _ = server.await;
    }

    #[tokio::test]
    async fn upstream_envelope_is_persisted() {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().expect("addr");
        let db = Db::in_memory().await.expect("db");
        let server = tokio::spawn({
            let db = db.clone();
            async move { serve_listener_with_db(listener, Some(db)).await }
        });
        let login = Jt809Login {
            user_id: 1,
            password: "secret".to_string(),
            center_id: 1,
            down_link_ip: "127.0.0.1".to_string(),
            down_link_port: 9001,
        };
        let mut connection = Jt809Connection::connect_and_login(&addr.to_string(), &login, 4)
            .await
            .expect("login");
        let body = Jt809BusinessEnvelope {
            sub_type: SUB_REALTIME_LOCATION,
            data: vec![1, 2, 3],
        }
        .encode();
        connection
            .send_frame(MSG_UP_DYNAMIC, body)
            .await
            .expect("business");
        let _ = connection.receive().await.expect("ack");
        assert_eq!(db.count_jt809_inbound().await.expect("count"), 1);
        server.abort();
        let _ = server.await;
    }
}
