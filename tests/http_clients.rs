#![cfg(any(feature = "http", feature = "async"))]

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener};
use std::thread::{self, JoinHandle};

use rs_mailkit::HttpRequest;

#[cfg(feature = "http")]
use rs_mailkit::{HttpClient, UreqHttpClient};

#[cfg(feature = "async")]
use rs_mailkit::{AsyncHttpClient, ReqwestAsyncHttpClient};

fn request_end(data: &[u8]) -> Option<usize> {
    data.windows(4).position(|window| window == b"\r\n\r\n")
}

fn read_request(stream: &mut std::net::TcpStream) {
    let mut data = Vec::new();
    let mut buffer = [0u8; 4096];

    loop {
        let read = match stream.read(&mut buffer) {
            Ok(0) | Err(_) => break,
            Ok(read) => read,
        };
        data.extend_from_slice(&buffer[..read]);

        if let Some(end) = request_end(&data) {
            let headers = String::from_utf8_lossy(&data[..end]);
            let content_length = headers
                .lines()
                .find_map(|line| {
                    let lower = line.to_ascii_lowercase();
                    lower
                        .strip_prefix("content-length:")
                        .and_then(|value| value.trim().parse::<usize>().ok())
                })
                .unwrap_or(0);
            if data.len() >= end + 4 + content_length {
                break;
            }
        }
    }
}

fn spawn_server(status_line: &'static str, body: &'static str) -> (SocketAddr, JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let handle = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        read_request(&mut stream);
        let response = format!(
            "HTTP/1.1 {status_line}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        let _ = stream.write_all(response.as_bytes());
        let _ = stream.flush();
    });
    (address, handle)
}

fn request(address: SocketAddr) -> HttpRequest {
    HttpRequest {
        url: format!("http://{address}/test"),
        headers: vec![("Content-Type".to_string(), "application/json".to_string())],
        body: "{\"ping\":true}".to_string(),
    }
}

#[cfg(feature = "http")]
#[test]
fn ureq_returns_successful_responses() {
    let (address, handle) = spawn_server("200 OK", "{\"ok\":true}");
    let client = UreqHttpClient::new();
    let response = client.execute(request(address)).unwrap();

    assert_eq!(response.status, 200);
    assert_eq!(response.body, "{\"ok\":true}");
    handle.join().unwrap();
}

#[cfg(feature = "http")]
#[test]
fn ureq_does_not_treat_non_2xx_responses_as_transport_errors() {
    let (address, handle) = spawn_server("400 Bad Request", "{\"error\":true}");
    let client = UreqHttpClient::new();
    let response = client.execute(request(address)).unwrap();

    assert_eq!(response.status, 400);
    assert_eq!(response.body, "{\"error\":true}");
    handle.join().unwrap();
}

#[cfg(feature = "async")]
#[tokio::test]
async fn reqwest_does_not_treat_non_2xx_responses_as_transport_errors() {
    let (address, handle) = spawn_server("400 Bad Request", "{\"error\":true}");
    let client = ReqwestAsyncHttpClient::new().unwrap();
    let response = client.execute(request(address)).await.unwrap();

    assert_eq!(response.status, 400);
    assert_eq!(response.body, "{\"error\":true}");
    handle.join().unwrap();
}
