//! "Log in with Lichess": OAuth 2.0 authorization code flow with PKCE.
//!
//! Lichess needs no client registration — any unique client id works — and
//! accepts only the S256 challenge method. The redirect comes back to a
//! loopback listener on 127.0.0.1, so the app ships no secret and needs no web
//! server. Access tokens last about a year and there are no refresh tokens.

use base64::Engine;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

const CLIENT_ID: &str = "cleopatra-chess";
const AUTHORIZE: &str = "https://lichess.org/oauth";
const TOKEN: &str = "https://lichess.org/api/token";
const UA: &str = "CleopatraChess/0.1 (free open-source chess app)";
/// How long the loopback listener waits for the browser before giving up.
const TIMEOUT: Duration = Duration::from_secs(300);

pub enum Outcome {
    SignedIn { token: String, username: String },
    Failed(String),
}

pub struct PendingLogin {
    /// The authorization URL the browser must open.
    pub url: String,
    pub rx: Receiver<Outcome>,
}

/// Bind a loopback port, build the authorization URL and start listening. The
/// caller opens `url` in the browser; the answer arrives on `rx`.
pub fn start() -> Result<PendingLogin, String> {
    let listener = TcpListener::bind("127.0.0.1:0")
        .map_err(|e| format!("could not open a local port for the sign-in: {e}"))?;
    let _ = listener.set_nonblocking(true);
    let port = listener
        .local_addr()
        .map_err(|e| format!("could not read the local port: {e}"))?
        .port();
    let redirect_uri = format!("http://127.0.0.1:{port}/callback");
    let verifier = random_token(64);
    let challenge = challenge(&verifier);
    let state = random_token(16);
    let url = format!(
        "{AUTHORIZE}?response_type=code&client_id={CLIENT_ID}&redirect_uri={}\
         &code_challenge={challenge}&code_challenge_method=S256&state={state}\
         &scope=board:play",
        urlencode(&redirect_uri)
    );

    let (tx, rx) = mpsc::channel();
    let thread_state = state.clone();
    std::thread::Builder::new()
        .name("cleopatra-lichess-oauth".into())
        .spawn(move || {
            let outcome = wait_for_callback(listener, &thread_state)
                .and_then(|code| exchange(&code, &verifier, &redirect_uri))
                .and_then(|token| {
                    let username = crate::lichess::LichessClient::new()?.account(&token)?;
                    Ok((token, username))
                })
                .map(|(token, username)| Outcome::SignedIn { token, username })
                .unwrap_or_else(Outcome::Failed);
            let _ = tx.send(outcome);
        })
        .map_err(|e| format!("could not start the sign-in thread: {e}"))?;

    Ok(PendingLogin { url, rx })
}

/// Accept one request on the loopback port, answer it with a small page, and
/// hand back the authorization code.
fn wait_for_callback(listener: TcpListener, expected_state: &str) -> Result<String, String> {
    let deadline = Instant::now() + TIMEOUT;
    loop {
        match listener.accept() {
            Ok((mut stream, _)) => {
                let query = {
                    let mut reader = BufReader::new(&stream);
                    let mut line = String::new();
                    let _ = reader.read_line(&mut line);
                    line.split_whitespace()
                        .nth(1)
                        .unwrap_or("/")
                        .split_once('?')
                        .map(|(_, query)| query.to_string())
                        .unwrap_or_default()
                };
                let mut code = None;
                let mut state = None;
                let mut error = None;
                for pair in query.split('&') {
                    let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
                    match key {
                        "code" => code = Some(urldecode(value)),
                        "state" => state = Some(urldecode(value)),
                        "error" => error = Some(urldecode(value)),
                        _ => {}
                    }
                }
                let (title, body) = if error.is_some() {
                    (
                        "Sign-in cancelled",
                        "Lichess did not authorise the app. You can close this tab.",
                    )
                } else if code.is_some() {
                    (
                        "Signed in to Cleopatra Chess",
                        "You can close this tab and go back to the app.",
                    )
                } else {
                    (
                        "Unexpected response",
                        "This page only handles the return from Lichess.",
                    )
                };
                let css = |r: u8, g: u8, b: u8| format!("#{:02x}{:02x}{:02x}", r, g, b);
                let (bg_r, bg_g, bg_b) = (0x26u8, 0x26u8, 0x26u8);
                let (tx_r, tx_g, tx_b) = (0xffu8, 0xffu8, 0xffu8);
                let (mu_r, mu_g, mu_b) = (0x8eu8, 0x8eu8, 0x8eu8);
                let page = format!(
                    "<!doctype html><meta charset=\"utf-8\"><title>{title}</title>\
                     <body style=\"font-family:system-ui,sans-serif;background:{};color:{};\
                     display:flex;align-items:center;justify-content:center;height:100vh;margin:0\">\
                     <div style=\"text-align:center\"><h1 style=\"font-weight:600;font-size:20px\">\
                     {title}</h1><p style=\"color:{};font-size:14px\">{body}</p></div></body>",
                    css(bg_r, bg_g, bg_b),
                    css(tx_r, tx_g, tx_b),
                    css(mu_r, mu_g, mu_b),
                );
                let response = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\n\
                     Content-Length: {}\r\nConnection: close\r\n\r\n{page}",
                    page.len()
                );
                let _ = stream.write_all(response.as_bytes());
                let _ = stream.flush();

                if let Some(error) = error {
                    return Err(match error.as_str() {
                        "access_denied" => "Lichess sign-in was cancelled.".to_string(),
                        other => format!("Lichess sign-in failed: {other}."),
                    });
                }
                let Some(code) = code else {
                    return Err("Lichess did not return an authorization code.".to_string());
                };
                if state.as_deref() != Some(expected_state) {
                    return Err(
                        "The sign-in reply did not match this request. Try again.".to_string()
                    );
                }
                return Ok(code);
            }
            Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => {
                if Instant::now() >= deadline {
                    return Err("Timed out waiting for the browser sign-in.".to_string());
                }
                std::thread::sleep(Duration::from_millis(150));
            }
            Err(err) => return Err(format!("could not receive the sign-in reply: {err}")),
        }
    }
}

/// Trade the authorization code for an access token.
fn exchange(code: &str, verifier: &str, redirect_uri: &str) -> Result<String, String> {
    let client = reqwest::blocking::Client::builder()
        .user_agent(UA)
        .timeout(Duration::from_secs(20))
        .build()
        .map_err(|e| format!("could not build HTTP client: {e}"))?;
    let response = client
        .post(TOKEN)
        .form(&[
            ("grant_type", "authorization_code"),
            ("code", code),
            ("code_verifier", verifier),
            ("client_id", CLIENT_ID),
            ("redirect_uri", redirect_uri),
        ])
        .send()
        .map_err(|e| format!("could not reach Lichess: {e}"))?;
    if !response.status().is_success() {
        return Err(format!(
            "Lichess rejected the sign-in (HTTP {}).",
            response.status().as_u16()
        ));
    }
    let value: serde_json::Value = response
        .json()
        .map_err(|e| format!("invalid Lichess reply: {e}"))?;
    value
        .get("access_token")
        .and_then(serde_json::Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| "Lichess did not return an access token.".to_string())
}

/// `BASE64URL(SHA256(verifier))`, the only challenge method Lichess accepts.
fn challenge(verifier: &str) -> String {
    let digest = ring::digest::digest(&ring::digest::SHA256, verifier.as_bytes());
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(digest.as_ref())
}

/// A PKCE verifier: 43–128 characters from the unreserved set.
fn random_token(length: usize) -> String {
    let mut out = String::new();
    while out.len() < length {
        out.push_str(&uuid::Uuid::new_v4().simple().to_string());
    }
    out.truncate(length);
    out
}

fn urlencode(input: &str) -> String {
    let mut out = String::new();
    for byte in input.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                out.push(byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

fn urldecode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b'%' if i + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or("");
                match u8::from_str_radix(hex, 16) {
                    Ok(byte) => {
                        out.push(byte);
                        i += 3;
                    }
                    Err(_) => {
                        out.push(bytes[i]);
                        i += 1;
                    }
                }
            }
            byte => {
                out.push(byte);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Open a URL in the user's browser.
pub fn open_browser(url: &str) {
    // Android and mobile builds have no desktop opener; the variable is only
    // read by the platform blocks below.
    #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
    let _ = url;
    #[cfg(target_os = "linux")]
    {
        let _ = std::process::Command::new("xdg-open").arg(url).spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg(url).spawn();
    }
    #[cfg(target_os = "windows")]
    {
        let _ = std::process::Command::new("cmd")
            .args(["/C", "start", "", url])
            .spawn();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpStream;

    /// The worked example from RFC 7636, appendix B.
    #[test]
    fn challenge_matches_the_rfc_vector() {
        assert_eq!(
            challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
    }

    #[test]
    fn verifiers_have_the_right_shape() {
        let token = random_token(64);
        assert_eq!(token.len(), 64);
        assert!(token.chars().all(|c| c.is_ascii_hexdigit()));
        assert_ne!(random_token(16), random_token(16));
    }

    #[test]
    fn encoding_roundtrips() {
        let uri = "http://127.0.0.1:8765/callback";
        let encoded = urlencode(uri);
        assert_eq!(encoded, "http%3A%2F%2F127.0.0.1%3A8765%2Fcallback");
        assert_eq!(urldecode(&encoded), uri);
        assert_eq!(urldecode("a+b%20c"), "a b c");
    }

    /// The loopback half of the flow, exercised without a browser.
    #[test]
    fn loopback_accepts_a_matching_reply() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || wait_for_callback(listener, "state-123"));
        std::thread::sleep(Duration::from_millis(120));

        let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
        stream
            .write_all(
                b"GET /callback?code=abc123&state=state-123 HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n",
            )
            .unwrap();
        assert_eq!(server.join().unwrap().unwrap(), "abc123");
    }

    #[test]
    fn loopback_rejects_a_foreign_state() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || wait_for_callback(listener, "state-123"));
        std::thread::sleep(Duration::from_millis(120));

        let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
        stream
            .write_all(b"GET /callback?code=abc123&state=wrong HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n")
            .unwrap();
        assert!(server.join().unwrap().is_err());
    }

    #[test]
    fn loopback_reports_a_cancelled_sign_in() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || wait_for_callback(listener, "state-123"));
        std::thread::sleep(Duration::from_millis(120));

        let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
        stream
            .write_all(b"GET /callback?error=access_denied&state=state-123 HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n")
            .unwrap();
        let err = server.join().unwrap().unwrap_err();
        assert!(err.contains("cancelled"), "{err}");
    }
}
