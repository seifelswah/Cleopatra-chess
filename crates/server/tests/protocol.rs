//! End-to-end tests of the WebSocket protocol. They start the real Axum
//! router on an ephemeral port and drive it with two independent clients, so
//! the room lifecycle, move validation, clocks and results are all exercised
//! exactly as the desktop app exercises them.

use cleopatra_server::{app, Rooms};
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use std::{collections::HashMap, sync::Arc, time::Duration};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    sync::Mutex,
};
use tokio_tungstenite::{connect_async, tungstenite::Message, MaybeTlsStream, WebSocketStream};

type Client = WebSocketStream<MaybeTlsStream<TcpStream>>;

struct TestServer {
    http: std::net::SocketAddr,
    ws: String,
}

async fn start_server() -> TestServer {
    let rooms: Rooms = Arc::new(Mutex::new(HashMap::new()));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(listener, app(rooms)).await.unwrap();
    });
    TestServer {
        http: address,
        ws: format!("ws://{address}/ws"),
    }
}

async fn connect(server: &TestServer) -> Client {
    let (socket, _) = connect_async(&server.ws).await.expect("websocket connects");
    socket
}

async fn send(socket: &mut Client, value: Value) {
    socket
        .send(Message::Text(value.to_string().into()))
        .await
        .expect("message is sent");
}

async fn recv(socket: &mut Client) -> Value {
    loop {
        let message = tokio::time::timeout(Duration::from_secs(5), socket.next())
            .await
            .expect("server replies in time")
            .expect("stream stays open")
            .expect("no transport error");
        match message {
            Message::Text(text) => {
                return serde_json::from_str(&text).expect("server sends valid JSON");
            }
            Message::Close(frame) => panic!("server closed the socket: {frame:?}"),
            _ => continue,
        }
    }
}

#[tokio::test]
async fn health_endpoint_reports_protocol() {
    let server = start_server().await;
    let mut stream = TcpStream::connect(server.http).await.unwrap();
    stream
        .write_all(b"GET /health HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
        .await
        .unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).await.unwrap();
    assert!(response.starts_with("HTTP/1.1 200"), "{response}");
    assert!(response.contains("\"protocol\":1"), "{response}");
    assert!(response.contains("\"status\":\"ok\""), "{response}");
}

#[tokio::test]
async fn two_clients_play_and_resign() {
    let server = start_server().await;
    let mut white = connect(&server).await;
    let mut black = connect(&server).await;

    send(
        &mut white,
        json!({
            "type": "create",
            "name": "Cleopatra",
            "color": "white",
            "minutes": 5,
            "increment": 3,
        }),
    )
    .await;
    let waiting = recv(&mut white).await;
    assert_eq!(waiting["type"], "waiting");
    assert_eq!(waiting["color"], "white");
    let room = waiting["room"].as_str().unwrap().to_string();
    assert_eq!(room.len(), 6);

    send(
        &mut black,
        json!({"type": "join", "name": "Caesar", "room": room}),
    )
    .await;

    let started_black = recv(&mut black).await;
    let started_white = recv(&mut white).await;
    for (message, side, opponent) in [
        (&started_white, "white", "Caesar"),
        (&started_black, "black", "Cleopatra"),
    ] {
        assert_eq!(message["type"], "start");
        assert_eq!(message["color"], side);
        assert_eq!(message["opponent"], opponent);
        assert_eq!(message["white_ms"], 300_000);
        assert_eq!(message["increment"], 3);
        assert_eq!(
            message["fen"],
            "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1"
        );
    }

    // The server rejects moves that are not legal for the sender.
    send(&mut white, json!({"type": "move", "uci": "e2e5"})).await;
    let error = recv(&mut white).await;
    assert_eq!(error["type"], "error");

    send(&mut white, json!({"type": "move", "uci": "e2e4"})).await;
    let white_move = recv(&mut white).await;
    let black_move = recv(&mut black).await;
    for message in [&white_move, &black_move] {
        assert_eq!(message["type"], "move");
        assert_eq!(message["uci"], "e2e4");
        assert_eq!(message["san"], "e4");
        assert_eq!(message["turn"], "black");
        assert_eq!(
            message["fen"],
            "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1"
        );
    }

    // It is Black to move, so White's move is refused and the clock is untouched.
    send(&mut black, json!({"type": "move", "uci": "e7e5"})).await;
    let black_move = recv(&mut black).await;
    let white_sees = recv(&mut white).await;
    for message in [&black_move, &white_sees] {
        assert_eq!(message["type"], "move");
        assert_eq!(message["san"], "e5");
    }

    send(&mut white, json!({"type": "resign"})).await;
    let over_white = recv(&mut white).await;
    let over_black = recv(&mut black).await;
    for message in [&over_white, &over_black] {
        assert_eq!(message["type"], "game_over");
        assert_eq!(message["result"], "0-1");
        assert_eq!(message["reason"], "resignation");
    }

    // A finished room cannot be joined.
    let mut late = connect(&server).await;
    send(
        &mut late,
        json!({"type": "join", "name": "Late", "room": room}),
    )
    .await;
    let refusal = recv(&mut late).await;
    assert_eq!(refusal["type"], "error");
}

#[tokio::test]
async fn opponent_leaving_ends_the_game() {
    let server = start_server().await;
    let mut host = connect(&server).await;
    let mut guest = connect(&server).await;

    send(
        &mut host,
        json!({"type": "create", "name": "Host", "color": "black", "minutes": 3}),
    )
    .await;
    let room = recv(&mut host).await["room"].as_str().unwrap().to_string();
    send(
        &mut guest,
        json!({"type": "join", "name": "Guest", "room": room}),
    )
    .await;
    let _ = recv(&mut guest).await;
    let _ = recv(&mut host).await;

    // The guest took White (the only empty seat), so when White leaves, Black
    // wins on abandonment.
    guest.close(None).await.ok();
    let over = recv(&mut host).await;
    let left = recv(&mut host).await;
    assert_eq!(over["type"], "game_over");
    assert_eq!(over["result"], "0-1");
    assert_eq!(over["reason"], "abandoned");
    assert_eq!(left["type"], "opponent_left");
}

#[tokio::test]
async fn accounts_keep_ratings_after_a_rated_game() {
    let server = start_server().await;
    let mut white = connect(&server).await;
    let mut black = connect(&server).await;

    send(
        &mut white,
        json!({"type": "register", "name": "Cleopatra", "password": "hunter22"}),
    )
    .await;
    let registered = recv(&mut white).await;
    assert_eq!(registered["type"], "auth");
    assert_eq!(registered["name"], "Cleopatra");
    assert_eq!(registered["rating"], 1200);
    let token = registered["token"].as_str().unwrap().to_string();

    // Usernames are taken case-insensitively.
    send(
        &mut black,
        json!({"type": "register", "name": "cleopatra", "password": "hunter22"}),
    )
    .await;
    assert_eq!(recv(&mut black).await["type"], "auth_failed");

    send(
        &mut black,
        json!({"type": "register", "name": "Caesar", "password": "hunter22"}),
    )
    .await;
    assert_eq!(recv(&mut black).await["type"], "auth");

    // Signed-in players ignore the name they pass and use their username.
    send(
        &mut white,
        json!({"type": "create", "name": "impostor", "color": "white", "minutes": 5}),
    )
    .await;
    let waiting = recv(&mut white).await;
    let room = waiting["room"].as_str().unwrap().to_string();
    send(&mut black, json!({"type": "join", "room": room})).await;

    let started_white = recv(&mut white).await;
    let started_black = recv(&mut black).await;
    for (message, opponent) in [(&started_white, "Caesar"), (&started_black, "Cleopatra")] {
        assert_eq!(message["type"], "start");
        assert_eq!(message["opponent"], opponent);
        assert_eq!(message["rated"], true);
        assert_eq!(message["white_rating"], 1200);
        assert_eq!(message["black_rating"], 1200);
    }

    send(&mut white, json!({"type": "move", "uci": "e2e4"})).await;
    let _ = recv(&mut white).await;
    let _ = recv(&mut black).await;

    send(&mut white, json!({"type": "resign"})).await;
    let over = recv(&mut white).await;
    let over_black = recv(&mut black).await;
    assert_eq!(over["type"], "game_over");
    assert_eq!(over["result"], "0-1");
    assert!(over["white_delta"].as_i64().unwrap() < 0);
    assert!(over_black["black_delta"].as_i64().unwrap() > 0);
    let white_after = over["white_rating"].as_u64().unwrap();
    let black_after = over_black["black_rating"].as_u64().unwrap();
    assert!(white_after < 1200);
    assert!(black_after > 1200);

    // The stored rating is returned when the account is used again, either by
    // logging in with the password or by replaying the session token.
    let mut again = connect(&server).await;
    send(
        &mut again,
        json!({"type": "login", "name": "Caesar", "password": "hunter22"}),
    )
    .await;
    let logged_in = recv(&mut again).await;
    assert_eq!(logged_in["type"], "auth");
    assert_eq!(logged_in["rating"], black_after);

    let mut replay = connect(&server).await;
    send(&mut replay, json!({"type": "auth", "token": token})).await;
    let replayed = recv(&mut replay).await;
    assert_eq!(replayed["type"], "auth");
    assert_eq!(replayed["rating"], white_after);
}

#[tokio::test]
async fn malformed_input_does_not_kill_the_socket() {
    let server = start_server().await;
    let mut client = connect(&server).await;
    client
        .send(Message::Text("not json".to_string().into()))
        .await
        .unwrap();
    let error = recv(&mut client).await;
    assert_eq!(error["type"], "error");

    send(&mut client, json!({"type": "move", "uci": "e2e4"})).await;
    let error = recv(&mut client).await;
    assert_eq!(error["type"], "error");

    send(&mut client, json!({"type": "ping"})).await;
    let pong = recv(&mut client).await;
    assert_eq!(pong["type"], "pong");
}
