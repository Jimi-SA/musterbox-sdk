use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use crate::mock_http::MockHttpRequest;

#[derive(Debug, Clone)]
pub struct EndpointConfig {
    pub path: String,
    pub method: String,
    pub response_status: u16,
    pub response_body: Vec<u8>,
    pub response_headers: HashMap<String, String>,
    pub latency_ms: u64,
}

#[derive(Debug, Clone, Default)]
pub struct HeadlessServerConfig {
    pub port: u16,
    pub endpoints: Vec<EndpointConfig>,
}

struct HeadlessResponse {
    status_code: u16,
    headers: HashMap<String, String>,
    body: Vec<u8>,
}

struct InnerServer {
    requests: Arc<Mutex<Vec<MockHttpRequest>>>,
    shutdown: Arc<Mutex<bool>>,
}

pub struct HeadlessServer {
    inner: Arc<InnerServer>,
    port: u16,
    thread: Option<thread::JoinHandle<()>>,
}

pub struct HeadlessServerHandle {
    requests: Arc<Mutex<Vec<MockHttpRequest>>>,
}

impl HeadlessServer {
    pub fn start(config: HeadlessServerConfig) -> Result<(Self, HeadlessServerHandle), String> {
        let listener = TcpListener::bind(format!("127.0.0.1:{}", config.port))
            .map_err(|e| format!("failed to bind: {e}"))?;
        let port = listener
            .local_addr()
            .map_err(|e| format!("addr: {e}"))?
            .port();

        let requests = Arc::new(Mutex::new(Vec::new()));
        let shutdown = Arc::new(Mutex::new(false));

        let inner = Arc::new(InnerServer {
            requests: Arc::clone(&requests),
            shutdown: Arc::clone(&shutdown),
        });

        let endpoints = Arc::new(config.endpoints);
        let server_shutdown = Arc::clone(&shutdown);
        let server_requests = Arc::clone(&requests);

        #[allow(clippy::suspicious_operation_groupings)]
        let thread = thread::spawn(move || {
            listener.set_nonblocking(true).ok();
            for stream in listener.incoming() {
                if *server_shutdown.lock().unwrap() {
                    break;
                }
                match stream {
                    Ok(stream) => {
                        stream.set_nonblocking(false).ok();
                        let req = parse_http_request(&stream);
                        let resp = find_matching_endpoint(&req, &endpoints);
                        if let Some(latency) = resp.as_ref().ok().and_then(|_| {
                            endpoints
                                .iter()
                                .find(|e| (e.path == req.url) && (e.method == req.method))
                                .map(|e: &EndpointConfig| e.latency_ms)
                        }) {
                            if latency > 0 {
                                thread::sleep(Duration::from_millis(latency));
                            }
                        }
                        server_requests.lock().unwrap().push(req);
                        match resp {
                            Ok(r) => send_http_response(&stream, &r),
                            Err(body) => {
                                let not_found = HeadlessResponse {
                                    status_code: 404,
                                    headers: HashMap::new(),
                                    body,
                                };
                                send_http_response(&stream, &not_found);
                            }
                        }
                    }
                    Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(10));
                    }
                    Err(_) => break,
                }
            }
        });

        let handle = HeadlessServerHandle {
            requests: Arc::clone(&requests),
        };

        Ok((
            Self {
                inner,
                port,
                thread: Some(thread),
            },
            handle,
        ))
    }

    pub fn url(&self) -> String {
        format!("http://127.0.0.1:{}", self.port)
    }

    pub fn port(&self) -> u16 {
        self.port
    }
}

impl Drop for HeadlessServer {
    fn drop(&mut self) {
        *self.inner.shutdown.lock().unwrap() = true;
        if let Some(thread) = self.thread.take() {
            thread.join().ok();
        }
    }
}

impl HeadlessServerHandle {
    pub fn requests(&self) -> Vec<MockHttpRequest> {
        self.requests.lock().unwrap().clone()
    }

    pub fn request_count(&self) -> usize {
        self.requests.lock().unwrap().len()
    }

    pub fn reset(&self) {
        self.requests.lock().unwrap().clear();
    }

    pub fn find_requests_by_path(&self, path: &str) -> Vec<MockHttpRequest> {
        self.requests()
            .into_iter()
            .filter(|r| r.url == path)
            .collect()
    }

    pub fn assert_request_count(&self, expected: usize) {
        let count = self.request_count();
        assert_eq!(count, expected, "expected {expected} requests, got {count}");
    }
}

#[allow(clippy::suspicious_operation_groupings)]
fn find_matching_endpoint(
    req: &MockHttpRequest,
    endpoints: &[EndpointConfig],
) -> Result<HeadlessResponse, Vec<u8>> {
    for ep in endpoints {
        if (ep.path == req.url) && (ep.method == req.method) {
            return Ok(HeadlessResponse {
                status_code: ep.response_status,
                headers: ep.response_headers.clone(),
                body: ep.response_body.clone(),
            });
        }
    }
    Err(format!("no endpoint for {} {}", req.method, req.url).into_bytes())
}

fn parse_http_request(stream: &TcpStream) -> MockHttpRequest {
    let mut reader = BufReader::new(
        stream
            .try_clone()
            .unwrap_or_else(|_| panic!("failed to clone stream")),
    );
    let mut request_line = String::new();
    reader.read_line(&mut request_line).ok();
    let parts: Vec<&str> = request_line.split_whitespace().collect();
    let method = parts.first().unwrap_or(&"").to_string();
    let url = parts.get(1).unwrap_or(&"").to_string();

    let mut headers = HashMap::new();
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).ok() != Some(0) && line != "\r\n" {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                break;
            }
            if let Some((key, value)) = trimmed.split_once(':') {
                headers.insert(key.trim().to_string(), value.trim().to_string());
            }
        } else {
            break;
        }
    }

    let content_length = headers
        .get("Content-Length")
        .and_then(|v| v.parse::<usize>().ok())
        .unwrap_or(0);

    let mut body = Vec::new();
    if content_length > 0 {
        reader
            .take(content_length as u64)
            .read_to_end(&mut body)
            .ok();
    }

    MockHttpRequest {
        method,
        url,
        headers,
        body,
    }
}

fn send_http_response(stream: &TcpStream, response: &HeadlessResponse) {
    let mut writer = stream
        .try_clone()
        .unwrap_or_else(|_| panic!("failed to clone stream"));
    let status_text = match response.status_code {
        200 => "OK",
        201 => "Created",
        204 => "No Content",
        301 => "Moved Permanently",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        429 => "Too Many Requests",
        500 => "Internal Server Error",
        502 => "Bad Gateway",
        503 => "Service Unavailable",
        _ => "Unknown",
    };

    let mut resp = format!("HTTP/1.1 {} {}\r\n", response.status_code, status_text);
    for (key, value) in &response.headers {
        resp.push_str(&format!("{key}: {value}\r\n"));
    }
    resp.push_str(&format!("Content-Length: {}\r\n", response.body.len()));
    resp.push_str("Connection: close\r\n\r\n");

    writer.write_all(resp.as_bytes()).ok();
    if !response.body.is_empty() {
        writer.write_all(&response.body).ok();
    }
    writer.flush().ok();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn default_config() -> HeadlessServerConfig {
        HeadlessServerConfig {
            port: 0,
            endpoints: vec![
                EndpointConfig {
                    path: "/health".into(),
                    method: "GET".into(),
                    response_status: 200,
                    response_body: b"ok".to_vec(),
                    response_headers: HashMap::from([("Content-Type".into(), "text/plain".into())]),
                    latency_ms: 0,
                },
                EndpointConfig {
                    path: "/api/data".into(),
                    method: "POST".into(),
                    response_status: 201,
                    response_body: br#"{"id":"abc"}"#.to_vec(),
                    response_headers: HashMap::from([(
                        "Content-Type".into(),
                        "application/json".into(),
                    )]),
                    latency_ms: 0,
                },
            ],
        }
    }

    #[test]
    fn server_starts_on_random_port() {
        let config = HeadlessServerConfig::default();
        let (server, _handle) = HeadlessServer::start(config).unwrap();
        let url = server.url();
        assert!(url.contains("127.0.0.1"));
        assert!(server.port() > 0);
    }

    #[test]
    fn handle_tracks_requests() {
        let config = default_config();
        let (server, handle) = HeadlessServer::start(config).unwrap();

        let addr = format!("127.0.0.1:{}", server.port());
        let mut stream = TcpStream::connect(&addr).unwrap();
        write!(
            stream,
            "GET /health HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n"
        )
        .unwrap();
        stream.flush().unwrap();
        let mut buf = Vec::new();
        stream.read_to_end(&mut buf).ok();

        std::thread::sleep(std::time::Duration::from_millis(50));
        assert_eq!(handle.request_count(), 1);
    }

    #[test]
    fn endpoint_config_matches_request() {
        let config = HeadlessServerConfig {
            port: 0,
            endpoints: vec![EndpointConfig {
                path: "/echo".into(),
                method: "POST".into(),
                response_status: 200,
                response_body: b"echo".to_vec(),
                response_headers: HashMap::new(),
                latency_ms: 0,
            }],
        };
        let (server, handle) = HeadlessServer::start(config).unwrap();

        let addr = format!("127.0.0.1:{}", server.port());
        let mut stream = TcpStream::connect(&addr).unwrap();
        write!(
            stream,
            "POST /echo HTTP/1.1\r\nHost: localhost\r\nContent-Length: 4\r\nConnection: close\r\n\r\ndata"
        )
        .unwrap();
        stream.flush().unwrap();
        let mut buf = Vec::new();
        stream.read_to_end(&mut buf).ok();

        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        let reqs = loop {
            let reqs = handle.find_requests_by_path("/echo");
            if !reqs.is_empty() || std::time::Instant::now() >= deadline {
                break reqs;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        };
        assert_eq!(reqs.len(), 1);
        assert_eq!(reqs[0].method, "POST");
        assert_eq!(reqs[0].body, b"data");
    }

    #[test]
    fn unregistered_path_returns_404() {
        let config = default_config();
        let (server, handle) = HeadlessServer::start(config).unwrap();

        let addr = format!("127.0.0.1:{}", server.port());
        let mut stream = TcpStream::connect(&addr).unwrap();
        write!(
            stream,
            "GET /unknown HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n"
        )
        .unwrap();
        stream.flush().unwrap();
        let mut buf = Vec::new();
        stream.read_to_end(&mut buf).ok();

        std::thread::sleep(std::time::Duration::from_millis(50));
        let response_str = String::from_utf8_lossy(&buf);
        assert!(response_str.contains("404"));
        assert_eq!(handle.request_count(), 1);
    }

    #[test]
    fn handle_reset_clears_requests() {
        let config = default_config();
        let (_server, handle) = HeadlessServer::start(config).unwrap();
        assert_eq!(handle.request_count(), 0);
        handle.reset();
        assert_eq!(handle.request_count(), 0);
    }

    #[test]
    fn multiple_endpoints_are_independent() {
        let config = default_config();
        let (_server, handle) = HeadlessServer::start(config).unwrap();
        let health_reqs = handle.find_requests_by_path("/health");
        let data_reqs = handle.find_requests_by_path("/api/data");
        assert!(health_reqs.is_empty());
        assert!(data_reqs.is_empty());
    }

    #[test]
    fn assert_request_count_passes() {
        let config = default_config();
        let (_server, handle) = HeadlessServer::start(config).unwrap();
        handle.assert_request_count(0);
    }

    #[test]
    #[should_panic(expected = "expected")]
    fn assert_request_count_panics_on_mismatch() {
        let config = default_config();
        let (server, handle) = HeadlessServer::start(config).unwrap();

        let addr = format!("127.0.0.1:{}", server.port());
        if let Ok(mut stream) = TcpStream::connect(&addr) {
            write!(
                stream,
                "GET /health HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n"
            )
            .ok();
            stream.flush().ok();
        }

        std::thread::sleep(std::time::Duration::from_millis(50));
        handle.assert_request_count(999);
    }

    #[test]
    fn server_drop_cleans_up() {
        let config = HeadlessServerConfig::default();
        let (server, _handle) = HeadlessServer::start(config).unwrap();
        let port = server.port();
        drop(server);
        let result = TcpStream::connect(format!("127.0.0.1:{port}"));
        assert!(result.is_err());
    }

    #[test]
    fn endpoint_config_accessible() {
        let ep = EndpointConfig {
            path: "/test".into(),
            method: "GET".into(),
            response_status: 200,
            response_body: b"body".to_vec(),
            response_headers: HashMap::new(),
            latency_ms: 50,
        };
        assert_eq!(ep.path, "/test");
        assert_eq!(ep.latency_ms, 50);
    }

    #[test]
    fn headless_server_config_default() {
        let config = HeadlessServerConfig::default();
        assert_eq!(config.port, 0);
        assert!(config.endpoints.is_empty());
    }
}
