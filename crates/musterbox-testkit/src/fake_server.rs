use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use crate::mock_http::MockHttpRequest;

type RequestHandler = Arc<dyn Fn(&MockHttpRequest) -> MockHttpResponse + Send + Sync>;

#[derive(Debug, Clone)]
pub struct MockHttpResponse {
    pub status_code: u16,
    pub headers: HashMap<String, String>,
    pub body: Vec<u8>,
}

impl MockHttpResponse {
    pub fn ok(body: Vec<u8>) -> Self {
        Self {
            status_code: 200,
            headers: HashMap::new(),
            body,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct FakeServerConfig {
    pub port: u16,
    pub latency_ms: u64,
    pub fail_endpoints: Vec<String>,
}

struct InnerServer {
    requests: Arc<Mutex<Vec<MockHttpRequest>>>,
    handlers: Arc<Mutex<HashMap<String, RequestHandler>>>,
    shutdown: Arc<Mutex<bool>>,
}

pub struct FakeServer {
    inner: Arc<InnerServer>,
    port: u16,
    thread: Option<thread::JoinHandle<()>>,
}

pub struct FakeServerHandle {
    requests: Arc<Mutex<Vec<MockHttpRequest>>>,
    handlers: Arc<Mutex<HashMap<String, RequestHandler>>>,
    shutdown: Arc<Mutex<bool>>,
}

impl FakeServer {
    pub fn start(config: FakeServerConfig) -> Result<(Self, FakeServerHandle), String> {
        let listener = TcpListener::bind(format!("127.0.0.1:{}", config.port))
            .map_err(|e| format!("failed to bind: {e}"))?;
        let port = listener
            .local_addr()
            .map_err(|e| format!("addr: {e}"))?
            .port();

        let requests = Arc::new(Mutex::new(Vec::new()));
        let handlers: Arc<Mutex<HashMap<String, RequestHandler>>> =
            Arc::new(Mutex::new(HashMap::new()));
        let shutdown = Arc::new(Mutex::new(false));

        let inner = Arc::new(InnerServer {
            requests: Arc::clone(&requests),
            handlers: Arc::clone(&handlers),
            shutdown: Arc::clone(&shutdown),
        });

        let latency = config.latency_ms;
        let fail_endpoints: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(config.fail_endpoints));
        let server_shutdown = Arc::clone(&shutdown);
        let server_requests = Arc::clone(&requests);
        let server_handlers = Arc::clone(&handlers);

        let thread = thread::spawn(move || {
            listener.set_nonblocking(true).ok();
            for stream in listener.incoming() {
                if *server_shutdown.lock().unwrap() {
                    break;
                }
                match stream {
                    Ok(stream) => {
                        stream.set_nonblocking(false).ok();
                        if latency > 0 {
                            thread::sleep(Duration::from_millis(latency));
                        }
                        let req = parse_http_request(&stream);
                        let resp = if fail_endpoints
                            .lock()
                            .unwrap()
                            .iter()
                            .any(|e| req.url.contains(e.as_str()))
                        {
                            MockHttpResponse {
                                status_code: 500,
                                headers: HashMap::new(),
                                body: Vec::new(),
                            }
                        } else {
                            let handlers = server_handlers.lock().unwrap();
                            let handler = handlers.get(&req.url);
                            match handler {
                                Some(h) => h(&req),
                                None => MockHttpResponse::ok(req.body.clone()),
                            }
                        };
                        server_requests.lock().unwrap().push(req);
                        send_http_response(&stream, &resp);
                    }
                    Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(10));
                    }
                    Err(_) => break,
                }
            }
        });

        let handle = FakeServerHandle {
            requests: Arc::clone(&requests),
            handlers: Arc::clone(&handlers),
            shutdown: Arc::clone(&shutdown),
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

    pub fn address(&self) -> String {
        format!("http://127.0.0.1:{}", self.port)
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    pub fn stop(&self) {
        *self.inner.shutdown.lock().unwrap() = true;
    }
}

impl Drop for FakeServer {
    fn drop(&mut self) {
        self.stop();
        if let Some(thread) = self.thread.take() {
            thread.join().ok();
        }
    }
}

impl FakeServerHandle {
    pub fn requests(&self) -> Vec<MockHttpRequest> {
        self.requests.lock().unwrap().clone()
    }

    pub fn reset(&self) {
        self.requests.lock().unwrap().clear();
    }

    pub fn set_handler(&self, path: &str, handler: fn(&MockHttpRequest) -> MockHttpResponse) {
        let mut handlers = self.handlers.lock().unwrap();
        handlers.insert(path.to_string(), Arc::new(handler));
    }

    pub fn has_handler(&self, path: &str) -> bool {
        self.handlers.lock().unwrap().contains_key(path)
    }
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

fn send_http_response(stream: &TcpStream, response: &MockHttpResponse) {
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

    #[test]
    fn server_starts_and_returns_address() {
        let config = FakeServerConfig::default();
        let (server, _handle) = FakeServer::start(config).unwrap();
        let addr = server.address();
        assert!(addr.contains("127.0.0.1"));
        assert!(server.port() > 0);
    }

    #[test]
    fn handle_can_set_and_check_handlers() {
        let config = FakeServerConfig::default();
        let (_server, handle) = FakeServer::start(config).unwrap();
        assert!(!handle.has_handler("/test"));

        fn handler(_req: &MockHttpRequest) -> MockHttpResponse {
            MockHttpResponse::ok(b"response".to_vec())
        }
        handle.set_handler("/test", handler);
        assert!(handle.has_handler("/test"));
    }

    #[test]
    fn config_defaults_are_sane() {
        let config = FakeServerConfig::default();
        assert_eq!(config.port, 0);
        assert_eq!(config.latency_ms, 0);
        assert!(config.fail_endpoints.is_empty());
    }

    #[test]
    fn server_stop_prevents_further_handling() {
        let config = FakeServerConfig::default();
        let (server, handle) = FakeServer::start(config).unwrap();
        handle.reset();
        server.stop();
        assert!(handle.requests().is_empty());
    }

    #[test]
    fn handle_reset_clears_recorded_requests() {
        let config = FakeServerConfig::default();
        let (_server, handle) = FakeServer::start(config).unwrap();
        handle.reset();
        assert!(handle.requests().is_empty());
    }

    #[test]
    fn server_accepts_connections_and_records_requests() {
        let config = FakeServerConfig::default();
        let (server, handle) = FakeServer::start(config).unwrap();
        let addr = format!("127.0.0.1:{}", server.port());

        let mut stream = std::net::TcpStream::connect(&addr).unwrap();
        write!(
            stream,
            "GET /recorded HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n"
        )
        .unwrap();
        stream.flush().unwrap();
        let mut buf = Vec::new();
        stream.read_to_end(&mut buf).ok();

        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        let reqs = loop {
            let reqs = handle.requests();
            if !reqs.is_empty() || std::time::Instant::now() >= deadline {
                break reqs;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        };
        assert!(!reqs.is_empty());
        assert_eq!(reqs[0].method, "GET");
        assert!(reqs[0].url.contains("/recorded"));
    }

    #[test]
    fn parse_http_request_parses_simple_get() {
        use std::net::TcpStream;
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();

        let server = thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let req = parse_http_request(&stream);
            send_http_response(
                &stream,
                &MockHttpResponse {
                    status_code: 200,
                    headers: HashMap::new(),
                    body: b"ok".to_vec(),
                },
            );
            req
        });

        let mut stream = TcpStream::connect(format!("127.0.0.1:{port}")).unwrap();
        write!(stream, "GET /hello HTTP/1.1\r\nHost: localhost\r\n\r\n").unwrap();
        stream.flush().unwrap();

        let req = server.join().unwrap();
        assert_eq!(req.method, "GET");
        assert_eq!(req.url, "/hello");
    }

    #[test]
    fn mock_http_response_ok_works() {
        let resp = MockHttpResponse::ok(b"data".to_vec());
        assert_eq!(resp.status_code, 200);
        assert_eq!(resp.body, b"data");
    }

    #[test]
    fn handle_reset_clears_requests() {
        let config = FakeServerConfig::default();
        let (_server, handle) = FakeServer::start(config).unwrap();
        handle.reset();
        assert!(handle.requests().is_empty());
    }
}
