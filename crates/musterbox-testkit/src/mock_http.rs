use std::collections::HashMap;
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone)]
pub struct MockHttpRequest {
    pub method: String,
    pub url: String,
    pub headers: HashMap<String, String>,
    pub body: Vec<u8>,
}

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

    pub fn json(value: serde_json::Value) -> Self {
        let body = serde_json::to_vec(&value).unwrap_or_default();
        let mut headers = HashMap::new();
        headers.insert("Content-Type".into(), "application/json".into());
        Self {
            status_code: 200,
            headers,
            body,
        }
    }

    pub fn error(status_code: u16) -> Self {
        Self {
            status_code,
            headers: HashMap::new(),
            body: Vec::new(),
        }
    }
}

#[derive(Debug, Clone)]
struct MockHttpExpectation {
    method: String,
    url_pattern: String,
    response: MockHttpResponse,
    matched: bool,
}

pub struct MockHttpTransport {
    expectations: Arc<Mutex<Vec<MockHttpExpectation>>>,
    requests: Arc<Mutex<Vec<MockHttpRequest>>>,
    default_response: Arc<Mutex<MockHttpResponse>>,
}

impl MockHttpTransport {
    pub fn new() -> Self {
        Self {
            expectations: Arc::new(Mutex::new(Vec::new())),
            requests: Arc::new(Mutex::new(Vec::new())),
            default_response: Arc::new(Mutex::new(MockHttpResponse {
                status_code: 200,
                headers: HashMap::new(),
                body: Vec::new(),
            })),
        }
    }

    pub fn expect(&self, method: &str, url_pattern: &str, response: MockHttpResponse) {
        let mut exps = self.expectations.lock().unwrap();
        exps.push(MockHttpExpectation {
            method: method.to_string(),
            url_pattern: url_pattern.to_string(),
            response,
            matched: false,
        });
    }

    pub fn expect_ok(&self, method: &str, url_pattern: &str, body: Vec<u8>) {
        self.expect(method, url_pattern, MockHttpResponse::ok(body));
    }

    pub fn expect_json(&self, method: &str, url_pattern: &str, json: serde_json::Value) {
        self.expect(method, url_pattern, MockHttpResponse::json(json));
    }

    pub fn expect_error(&self, method: &str, url_pattern: &str, status: u16) {
        self.expect(method, url_pattern, MockHttpResponse::error(status));
    }

    pub fn dispatch(&self, request: &MockHttpRequest) -> MockHttpResponse {
        self.requests.lock().unwrap().push(request.clone());

        let mut exps = self.expectations.lock().unwrap();
        for exp in exps.iter_mut() {
            if exp.method == request.method && request.url.contains(&exp.url_pattern) {
                exp.matched = true;
                return exp.response.clone();
            }
        }

        self.default_response.lock().unwrap().clone()
    }

    pub fn requests(&self) -> Vec<MockHttpRequest> {
        self.requests.lock().unwrap().clone()
    }

    pub fn clear(&self) {
        self.expectations.lock().unwrap().clear();
        self.requests.lock().unwrap().clear();
    }

    pub fn assert_request_count(&self, expected: usize) {
        let count = self.requests.lock().unwrap().len();
        assert_eq!(count, expected, "expected {expected} requests, got {count}");
    }

    pub fn assert_request_made(&self, url_contains: &str) {
        let reqs = self.requests.lock().unwrap();
        let found = reqs.iter().any(|r| r.url.contains(url_contains));
        assert!(
            found,
            "expected a request with URL containing '{url_contains}', not found in {count} requests",
            count = reqs.len()
        );
    }

    pub fn assert_no_unmatched_expectations(&self) {
        let exps = self.expectations.lock().unwrap();
        let unmatched: Vec<_> = exps.iter().filter(|e| !e.matched).collect();
        assert!(
            unmatched.is_empty(),
            "{} unmatched expectations remain",
            unmatched.len()
        );
    }

    pub fn set_default_response(&self, response: MockHttpResponse) {
        *self.default_response.lock().unwrap() = response;
    }
}

impl Default for MockHttpTransport {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_response_is_200_ok() {
        let transport = MockHttpTransport::new();
        let request = MockHttpRequest {
            method: "GET".into(),
            url: "/any".into(),
            headers: HashMap::new(),
            body: Vec::new(),
        };
        let response = transport.dispatch(&request);
        assert_eq!(response.status_code, 200);
        assert!(response.body.is_empty());
    }

    #[test]
    fn expect_matches_by_url_pattern() {
        let transport = MockHttpTransport::new();
        transport.expect_ok("GET", "/api/data", b"response body".to_vec());

        let request = MockHttpRequest {
            method: "GET".into(),
            url: "http://localhost/api/data".into(),
            headers: HashMap::new(),
            body: Vec::new(),
        };
        let response = transport.dispatch(&request);
        assert_eq!(response.status_code, 200);
        assert_eq!(response.body, b"response body");
    }

    #[test]
    fn expect_json_returns_json_response() {
        let transport = MockHttpTransport::new();
        let json = serde_json::json!({"status": "ok"});
        transport.expect_json("POST", "/api", json.clone());

        let request = MockHttpRequest {
            method: "POST".into(),
            url: "/api".into(),
            headers: HashMap::new(),
            body: Vec::new(),
        };
        let response = transport.dispatch(&request);
        assert_eq!(response.status_code, 200);
        let body: serde_json::Value = serde_json::from_slice(&response.body).unwrap();
        assert_eq!(body, json);
    }

    #[test]
    fn expect_error_returns_error_status() {
        let transport = MockHttpTransport::new();
        transport.expect_error("DELETE", "/resource", 404);

        let request = MockHttpRequest {
            method: "DELETE".into(),
            url: "/resource".into(),
            headers: HashMap::new(),
            body: Vec::new(),
        };
        let response = transport.dispatch(&request);
        assert_eq!(response.status_code, 404);
    }

    #[test]
    fn dispatch_records_requests() {
        let transport = MockHttpTransport::new();
        let request = MockHttpRequest {
            method: "GET".into(),
            url: "/test".into(),
            headers: HashMap::new(),
            body: Vec::new(),
        };
        transport.dispatch(&request);
        transport.assert_request_count(1);
    }

    #[test]
    fn assert_request_made_works() {
        let transport = MockHttpTransport::new();
        let req1 = MockHttpRequest {
            method: "GET".into(),
            url: "/api/users".into(),
            headers: HashMap::new(),
            body: Vec::new(),
        };
        let req2 = MockHttpRequest {
            method: "POST".into(),
            url: "/api/data".into(),
            headers: HashMap::new(),
            body: Vec::new(),
        };
        transport.dispatch(&req1);
        transport.dispatch(&req2);
        transport.assert_request_made("/api/users");
        transport.assert_request_made("/api/data");
    }

    #[test]
    #[should_panic(expected = "not found")]
    fn assert_request_made_fails_when_not_found() {
        let transport = MockHttpTransport::new();
        transport.assert_request_made("/nonexistent");
    }

    #[test]
    fn clear_removes_all_state() {
        let transport = MockHttpTransport::new();
        let request = MockHttpRequest {
            method: "GET".into(),
            url: "/test".into(),
            headers: HashMap::new(),
            body: Vec::new(),
        };
        transport.expect_ok("GET", "/test", vec![]);
        transport.dispatch(&request);
        transport.clear();
        transport.assert_request_count(0);
    }

    #[test]
    fn set_default_response_changes_fallback() {
        let transport = MockHttpTransport::new();
        let error_resp = MockHttpResponse::error(503);
        transport.set_default_response(error_resp);

        let request = MockHttpRequest {
            method: "PATCH".into(),
            url: "/unexpected".into(),
            headers: HashMap::new(),
            body: Vec::new(),
        };
        let response = transport.dispatch(&request);
        assert_eq!(response.status_code, 503);
    }

    #[test]
    fn assert_no_unmatched_expectations_passes_when_all_matched() {
        let transport = MockHttpTransport::new();
        transport.expect_ok("GET", "/match", vec![]);
        let request = MockHttpRequest {
            method: "GET".into(),
            url: "/match".into(),
            headers: HashMap::new(),
            body: Vec::new(),
        };
        transport.dispatch(&request);
        transport.assert_no_unmatched_expectations();
    }

    #[test]
    #[should_panic(expected = "unmatched")]
    fn assert_no_unmatched_expectations_fails_when_unmatched() {
        let transport = MockHttpTransport::new();
        transport.expect_ok("GET", "/never-called", vec![]);
        transport.assert_no_unmatched_expectations();
    }

    #[test]
    fn multiple_expectations_match_correctly() {
        let transport = MockHttpTransport::new();
        transport.expect_ok("GET", "/first", b"first response".to_vec());
        transport.expect_ok("GET", "/second", b"second response".to_vec());

        let req1 = MockHttpRequest {
            method: "GET".into(),
            url: "/first".into(),
            headers: HashMap::new(),
            body: Vec::new(),
        };
        let resp1 = transport.dispatch(&req1);
        assert_eq!(resp1.body, b"first response");

        let req2 = MockHttpRequest {
            method: "GET".into(),
            url: "/second".into(),
            headers: HashMap::new(),
            body: Vec::new(),
        };
        let resp2 = transport.dispatch(&req2);
        assert_eq!(resp2.body, b"second response");
    }

    #[test]
    fn requests_are_recorded_in_order() {
        let transport = MockHttpTransport::new();
        let req1 = MockHttpRequest {
            method: "GET".into(),
            url: "/a".into(),
            headers: HashMap::new(),
            body: b"req1".to_vec(),
        };
        let req2 = MockHttpRequest {
            method: "POST".into(),
            url: "/b".into(),
            headers: HashMap::new(),
            body: b"req2".to_vec(),
        };
        transport.dispatch(&req1);
        transport.dispatch(&req2);

        let recorded = transport.requests();
        assert_eq!(recorded.len(), 2);
        assert_eq!(recorded[0].body, b"req1");
        assert_eq!(recorded[1].body, b"req2");
    }

    #[test]
    fn mock_http_response_ok_constructor() {
        let resp = MockHttpResponse::ok(b"data".to_vec());
        assert_eq!(resp.status_code, 200);
        assert_eq!(resp.body, b"data");
    }

    #[test]
    fn mock_http_response_json_constructor() {
        let value = serde_json::json!({"key": "value"});
        let resp = MockHttpResponse::json(value.clone());
        assert_eq!(resp.status_code, 200);
        assert!(resp.headers.contains_key("Content-Type"));
        let parsed: serde_json::Value = serde_json::from_slice(&resp.body).unwrap();
        assert_eq!(parsed, value);
    }

    #[test]
    fn mock_http_response_error_constructor() {
        let resp = MockHttpResponse::error(500);
        assert_eq!(resp.status_code, 500);
        assert!(resp.body.is_empty());
    }
}
