//! Integration tests for a server that stops answering once it has answered
//! the message content: its reply to `DATA` is final, so the async SMTP
//! transport must return it without waiting forever for the reply to `QUIT`.
//!
//! A scripted fake SMTP server bound to `127.0.0.1:0` keeps the tests
//! self-contained. It answers the message content with the given reply, then
//! never answers `QUIT` and holds the connection open until the client drops
//! it.

#![cfg(all(
    feature = "smtp-transport",
    feature = "builder",
    any(feature = "tokio1", feature = "async-std1")
))]

use std::{
    io::{BufRead, BufReader, Write},
    net::{TcpListener, TcpStream},
    time::Duration,
};

use lettre::{
    Message,
    transport::smtp::{Error, response::Response},
};

/// Longer than the transport may wait for the reply to `QUIT`, and much
/// shorter than forever.
const SEND_LIMIT: Duration = Duration::from_secs(30);

/// Starts a server that answers the message content with `reply` and then
/// never answers `QUIT`. Returns its port.
fn start_server(reply: &'static str) -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();

    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(stream) = stream else { break };
            std::thread::spawn(move || handle_conn(stream, reply));
        }
    });

    port
}

fn handle_conn(stream: TcpStream, reply: &str) {
    let mut w = stream.try_clone().unwrap();
    let mut r = BufReader::new(stream);
    let mut send = |line: &str| {
        let _ = w.write_all(line.as_bytes());
        let _ = w.flush();
    };

    send("220 fake ESMTP\r\n");

    let mut line = String::new();
    loop {
        line.clear();
        match r.read_line(&mut line) {
            Ok(0) | Err(_) => return,
            Ok(_) => {}
        }

        let upper = line.trim_end().to_ascii_uppercase();
        if upper.starts_with("EHLO") {
            send("250 fake greets you\r\n");
        } else if upper.starts_with("DATA") {
            send("354 End data with <CR><LF>.<CR><LF>\r\n");
            loop {
                line.clear();
                match r.read_line(&mut line) {
                    Ok(0) | Err(_) => return,
                    Ok(_) if line == ".\r\n" => break,
                    Ok(_) => {}
                }
            }
            send(reply);
        } else if upper.starts_with("QUIT") {
            // Never answer: wait for the client to give up and close.
        } else {
            send("250 Ok\r\n");
        }
    }
}

fn message() -> Message {
    Message::builder()
        .from("Sender <sender@example.com>".parse().unwrap())
        .to("Rcpt <rcpt@example.com>".parse().unwrap())
        .subject("Stalled QUIT")
        .body(String::from("Hello"))
        .unwrap()
}

#[cfg(feature = "tokio1")]
mod tokio1 {
    use lettre::{AsyncSmtpTransport, AsyncTransport, Tokio1Executor};
    use tokio1_crate as tokio;

    use super::*;

    async fn send(reply: &'static str) -> Result<Response, Error> {
        let transport: AsyncSmtpTransport<Tokio1Executor> =
            AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous("127.0.0.1")
                .port(start_server(reply))
                .build();

        tokio::time::timeout(SEND_LIMIT, transport.send(message()))
            .await
            .expect("send must not wait forever for the reply to QUIT")
    }

    #[tokio::test]
    async fn accepted_message_is_reported_despite_stalled_quit() {
        let result = send("250 2.0.0 Ok: queued as 42\r\n").await;

        let response = result.expect("the message was accepted");
        assert_eq!(response.first_line(), Some("2.0.0 Ok: queued as 42"));
    }

    #[tokio::test]
    async fn rejected_message_is_reported_despite_stalled_quit() {
        let result = send("550 5.7.1 Rejected\r\n").await;

        let err = result.expect_err("the message was rejected");
        assert!(err.is_permanent(), "expected the 550, got {err:?}");
    }
}

#[cfg(feature = "async-std1")]
mod asyncstd1 {
    use lettre::{AsyncSmtpTransport, AsyncStd1Executor, AsyncTransport};

    use super::*;

    async fn send(reply: &'static str) -> Result<Response, Error> {
        let transport: AsyncSmtpTransport<AsyncStd1Executor> =
            AsyncSmtpTransport::<AsyncStd1Executor>::builder_dangerous("127.0.0.1")
                .port(start_server(reply))
                .build();

        async_std::future::timeout(SEND_LIMIT, transport.send(message()))
            .await
            .expect("send must not wait forever for the reply to QUIT")
    }

    #[async_std::test]
    async fn accepted_message_is_reported_despite_stalled_quit() {
        let result = send("250 2.0.0 Ok: queued as 42\r\n").await;

        let response = result.expect("the message was accepted");
        assert_eq!(response.first_line(), Some("2.0.0 Ok: queued as 42"));
    }

    #[async_std::test]
    async fn rejected_message_is_reported_despite_stalled_quit() {
        let result = send("550 5.7.1 Rejected\r\n").await;

        let err = result.expect_err("the message was rejected");
        assert!(err.is_permanent(), "expected the 550, got {err:?}");
    }
}
