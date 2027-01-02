//! Observe the public connection with a real socket and control the drain boundary
//! from the peer. The client already owns a reader thread.
//! The host keeps the connection open after either refusal. The peer's orderly
//! close represents a later connection loss.
#![cfg(not(target_arch = "wasm32"))]

use std::collections::VecDeque;
use std::io::ErrorKind;
use std::net::{TcpListener, TcpStream};
use std::thread;
use std::time::{Duration, Instant};

use ember_client_net::{
    CanonicalHandshake, CanonicalSelection, ClientConnection, CloseKind, ConnectionProgress,
    TransportConfig, TransportStatus, WireFrame,
};
use ember_net::outer::{
    ClientMessage, Hello, JoinLobby, Joined, OUTER_VERSION, OuterError, OuterErrorCode,
    ServerMessage, VersionNotHosted, Welcome, decode_client_frame, encode_server_frame,
};
use tungstenite::protocol::CloseFrame;
use tungstenite::protocol::frame::coding::CloseCode;
use tungstenite::{Message, WebSocket};

type Client = ClientConnection<CanonicalHandshake>;
type Peer = WebSocket<TcpStream>;

const TIMEOUT: Duration = Duration::from_secs(5);

fn wait_for<T>(what: &str, mut poll: impl FnMut() -> Option<T>) -> T {
    let start = Instant::now();
    loop {
        if let Some(value) = poll() {
            return value;
        }
        assert!(start.elapsed() < TIMEOUT, "timed out waiting for {what}");
        thread::sleep(Duration::from_millis(1));
    }
}

fn request(peer: &mut Peer) -> ClientMessage {
    let Message::Text(json) = peer.read().unwrap() else {
        panic!("expected a text request");
    };
    decode_client_frame(json.as_bytes()).unwrap()
}

fn send(peer: &mut Peer, message: &ServerMessage) -> WireFrame {
    let json = String::from_utf8(encode_server_frame(message).unwrap()).unwrap();
    peer.send(Message::text(json.clone())).unwrap();
    WireFrame::Text(json)
}

fn drain(client: &mut Client) -> VecDeque<WireFrame> {
    let mut frames = VecDeque::new();
    client.drain(&mut frames);
    frames
}

fn next_batch(client: &mut Client) -> VecDeque<WireFrame> {
    wait_for("a reply", || {
        let frames = drain(client);
        (!frames.is_empty()).then_some(frames)
    })
}

fn selecting() -> (Client, Peer) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let url = format!("ws://{}", listener.local_addr().unwrap());
    let hello = Hello {
        outer_version: OUTER_VERSION,
        handle: "player".into(),
    };
    let join = JoinLobby {
        game_id: "test".into(),
        game_version: 2,
        lobby_name: "room".into(),
        password: None,
    };
    let selection = CanonicalSelection::Join(join.clone());
    let handshake = CanonicalHandshake::new(hello.clone(), selection);
    let mut client = Client::connect(&url, TransportConfig::default(), handshake).unwrap();
    let stream = wait_for("the client", || match listener.accept() {
        Ok((stream, _)) => Some(stream),
        Err(error) if error.kind() == ErrorKind::WouldBlock => None,
        Err(error) => panic!("accept failed: {error}"),
    });
    stream.set_nonblocking(false).unwrap();
    stream.set_read_timeout(Some(TIMEOUT)).unwrap();
    stream.set_write_timeout(Some(TIMEOUT)).unwrap();
    let mut peer = tungstenite::accept(stream).unwrap();
    assert_eq!(request(&mut peer), ClientMessage::Hello(hello));
    let welcome = ServerMessage::Welcome(Welcome {
        outer_version: OUTER_VERSION,
        supported_outer_versions: vec![OUTER_VERSION],
    });
    let frame = send(&mut peer, &welcome);
    assert_eq!(next_batch(&mut client), [frame]);
    assert_eq!(request(&mut peer), ClientMessage::JoinLobby(join));
    assert_eq!(client.progress(), ConnectionProgress::Selecting);
    (client, peer)
}

fn check_close(
    reply: Option<&ServerMessage>,
    while_open: &ConnectionProgress,
    diagnostics: &[&str],
) {
    for drain_before_close in [true, false] {
        let order = if drain_before_close {
            "drain before close"
        } else {
            "drain after close"
        };
        let (mut client, mut peer) = selecting();
        let mut pending = reply.map(|message| send(&mut peer, message));
        if drain_before_close {
            if let Some(frame) = pending.take() {
                assert_eq!(next_batch(&mut client), [frame]);
            } else {
                assert!(drain(&mut client).is_empty());
            }
            assert_eq!(&client.progress(), while_open);
            assert_eq!(client.diagnostics().handshake, diagnostics);
        }

        peer.close(Some(CloseFrame {
            code: CloseCode::Normal,
            reason: "session ended".into(),
        }))
        .unwrap();
        // Wait on the socket alone. Pumping the handshake here would split
        // the very batch in which the reply can be overlooked.
        let close = wait_for("remote close", || match client.transport_status() {
            TransportStatus::Closed(reason) => Some(reason),
            _ => None,
        });
        assert_eq!(close.kind, CloseKind::Remote, "{order}");
        assert_eq!(close.detail, "session ended", "{order}");
        let before_drain = client.progress();
        assert_eq!(drain(&mut client), pending.as_slice(), "{order}");

        // Closed is intended for closure alone. After a reply these two
        // snapshots record today's limitation. Closed masks the outcome
        // even before a queued reply is drained. Ordered delivery may change
        // these progress assertions. Keep the exact frames and reasons.
        let closed = ConnectionProgress::Closed(close);
        assert_eq!(before_drain, closed, "{order}");
        assert_eq!(client.progress(), closed, "{order}");
        let observed = client.diagnostics();
        assert_eq!(observed.handshake, diagnostics, "{order}");
        assert_eq!(observed.transport.frames_sent, 2, "{order}");
        assert_eq!(observed.transport.inbox_overflows, 0, "{order}");
        assert!(drain(&mut client).is_empty(), "{order}");
    }
}

#[test]
fn version_refusal_survives_orderly_close_in_the_frames_and_diagnostics() {
    let refusal = ServerMessage::VersionNotHosted(VersionNotHosted {
        requested_game: "test".into(),
        requested_version: 2,
        hosted_versions_for_game: vec![1],
    });
    check_close(
        Some(&refusal),
        &ConnectionProgress::Browsing,
        &["test/2 is not hosted; available versions: [1]"],
    );
}

#[test]
fn lobby_refusal_survives_orderly_close_even_when_progress_misses_it() {
    let refusal = ServerMessage::Error(OuterError {
        code: OuterErrorCode::LobbyFull,
        message: "room is full".into(),
    });
    // LobbyFull currently leaves progress at Selecting even on a separate drain.
    // Change the expectation below to Browsing when the client follows
    // docs/plans/one-server-interface.md:760 for a full lobby.
    check_close(
        Some(&refusal),
        &ConnectionProgress::Selecting,
        &["room is full"],
    );
}

#[test]
fn joined_survives_orderly_close_in_the_frames_when_progress_misses_admission() {
    let joined = ServerMessage::Joined(Joined {
        game_id: "test".into(),
        game_version: 2,
        lobby_name: "room".into(),
    });
    // No handshake diagnostic records admission. Only the Joined frame
    // distinguishes this combined drain from closure alone.
    check_close(Some(&joined), &ConnectionProgress::Joined, &[]);
}

#[test]
fn close_alone_has_neither_an_admission_nor_a_refusal() {
    check_close(None, &ConnectionProgress::Selecting, &[]);
}
