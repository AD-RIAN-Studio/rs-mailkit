#![allow(dead_code)]

use std::sync::{Mutex, MutexGuard};

#[cfg(feature = "cpaas")]
use rs_mailkit::HttpClient;
#[cfg(any(feature = "cpaas", feature = "async"))]
use rs_mailkit::{HttpError, HttpRequest, HttpResponse};
#[cfg(feature = "cpaas")]
use serde_json::Value;
#[cfg(any(feature = "cpaas", feature = "async", feature = "smtp"))]
use std::collections::VecDeque;

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[cfg(any(feature = "cpaas", feature = "async"))]
struct MockHttpState {
    requests: Mutex<Vec<HttpRequest>>,
    responses: Mutex<VecDeque<Result<HttpResponse, HttpError>>>,
}

#[cfg(any(feature = "cpaas", feature = "async"))]
impl MockHttpState {
    fn new(responses: Vec<Result<HttpResponse, HttpError>>) -> Self {
        Self {
            requests: Mutex::new(Vec::new()),
            responses: Mutex::new(responses.into()),
        }
    }

    fn with_response(response: Result<HttpResponse, HttpError>) -> Self {
        Self::new(vec![response])
    }

    fn execute(&self, request: HttpRequest) -> Result<HttpResponse, HttpError> {
        lock(&self.requests).push(request);
        lock(&self.responses)
            .pop_front()
            .expect("mock response queue is empty")
    }

    fn requests(&self) -> Vec<HttpRequest> {
        lock(&self.requests).clone()
    }

    fn call_count(&self) -> usize {
        lock(&self.requests).len()
    }
}

#[cfg(feature = "cpaas")]
/// Synchronous HTTP mock that records requests and returns queued responses.
pub struct MockHttpClient {
    state: MockHttpState,
}

#[cfg(feature = "cpaas")]
impl MockHttpClient {
    pub fn new(responses: Vec<Result<HttpResponse, HttpError>>) -> Self {
        Self {
            state: MockHttpState::new(responses),
        }
    }

    pub fn with_response(response: Result<HttpResponse, HttpError>) -> Self {
        Self {
            state: MockHttpState::with_response(response),
        }
    }

    pub fn requests(&self) -> Vec<HttpRequest> {
        self.state.requests()
    }

    pub fn call_count(&self) -> usize {
        self.state.call_count()
    }
}

#[cfg(feature = "cpaas")]
impl HttpClient for MockHttpClient {
    fn execute(&self, request: HttpRequest) -> Result<HttpResponse, HttpError> {
        self.state.execute(request)
    }
}

#[cfg(feature = "cpaas")]
pub fn json_response(status: u16, value: Value) -> Result<HttpResponse, HttpError> {
    Ok(HttpResponse {
        status,
        status_text: String::new(),
        body: value.to_string(),
    })
}

#[cfg(feature = "cpaas")]
pub fn text_response(status: u16, body: impl Into<String>) -> Result<HttpResponse, HttpError> {
    Ok(HttpResponse {
        status,
        status_text: String::new(),
        body: body.into(),
    })
}

#[cfg(feature = "cpaas")]
pub fn http_error(message: &str) -> Result<HttpResponse, HttpError> {
    Err(HttpError::new(message))
}

#[cfg(feature = "cpaas")]
pub fn header_value(request: &HttpRequest, name: &str) -> Option<String> {
    request
        .headers
        .iter()
        .find(|(header_name, _)| header_name.eq_ignore_ascii_case(name))
        .map(|(_, value)| value.clone())
}

#[cfg(feature = "cpaas")]
pub fn body_json(request: &HttpRequest) -> Value {
    serde_json::from_str(&request.body).expect("request body should be valid JSON")
}

#[cfg(feature = "async")]
pub struct MockAsyncHttpClient {
    state: MockHttpState,
}

#[cfg(feature = "async")]
impl MockAsyncHttpClient {
    pub fn new(responses: Vec<Result<HttpResponse, HttpError>>) -> Self {
        Self {
            state: MockHttpState::new(responses),
        }
    }

    pub fn with_response(response: Result<HttpResponse, HttpError>) -> Self {
        Self {
            state: MockHttpState::with_response(response),
        }
    }

    pub fn requests(&self) -> Vec<HttpRequest> {
        self.state.requests()
    }

    pub fn call_count(&self) -> usize {
        self.state.call_count()
    }
}

#[cfg(feature = "async")]
#[async_trait::async_trait]
impl rs_mailkit::AsyncHttpClient for MockAsyncHttpClient {
    async fn execute(&self, request: HttpRequest) -> Result<HttpResponse, HttpError> {
        self.state.execute(request)
    }
}

#[cfg(feature = "smtp")]
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

#[cfg(feature = "smtp")]
use rs_mailkit::{SmtpMailMessage, SmtpSendInfo, SmtpTransportError, SmtpTransporter};

#[cfg(feature = "smtp")]
/// SMTP transporter mock that records messages and returns queued results.
pub struct MockSmtpTransporter {
    sent: Mutex<Vec<SmtpMailMessage>>,
    results: Mutex<VecDeque<Result<SmtpSendInfo, SmtpTransportError>>>,
    verify_error: Mutex<Option<SmtpTransportError>>,
    verify_calls: AtomicUsize,
    closed: AtomicBool,
}

#[cfg(feature = "smtp")]
impl MockSmtpTransporter {
    pub fn new() -> Self {
        Self {
            sent: Mutex::new(Vec::new()),
            results: Mutex::new(VecDeque::new()),
            verify_error: Mutex::new(None),
            verify_calls: AtomicUsize::new(0),
            closed: AtomicBool::new(false),
        }
    }

    pub fn queue(&self, result: Result<SmtpSendInfo, SmtpTransportError>) {
        lock(&self.results).push_back(result);
    }

    pub fn queue_info(&self, info: SmtpSendInfo) {
        self.queue(Ok(info));
    }

    pub fn queue_error(&self, error: SmtpTransportError) {
        self.queue(Err(error));
    }

    pub fn set_verify_error(&self, error: SmtpTransportError) {
        *lock(&self.verify_error) = Some(error);
    }

    pub fn sent(&self) -> Vec<SmtpMailMessage> {
        lock(&self.sent).clone()
    }

    pub fn send_count(&self) -> usize {
        lock(&self.sent).len()
    }

    pub fn verify_calls(&self) -> usize {
        self.verify_calls.load(Ordering::SeqCst)
    }

    pub fn is_closed(&self) -> bool {
        self.closed.load(Ordering::SeqCst)
    }
}

#[cfg(feature = "smtp")]
impl Default for MockSmtpTransporter {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(feature = "smtp")]
impl SmtpTransporter for MockSmtpTransporter {
    fn send(&self, message: &SmtpMailMessage) -> Result<SmtpSendInfo, SmtpTransportError> {
        let result = lock(&self.results).pop_front();
        match result {
            Some(Ok(info)) => {
                lock(&self.sent).push(message.clone());
                Ok(info)
            }
            Some(Err(error)) => Err(error),
            None => {
                lock(&self.sent).push(message.clone());
                Ok(SmtpSendInfo {
                    message_id: Some("smtp-1".to_string()),
                    response: Some("250 OK".to_string()),
                    accepted: message.envelope.to.clone(),
                })
            }
        }
    }

    fn verify(&self) -> Result<bool, SmtpTransportError> {
        self.verify_calls.fetch_add(1, Ordering::SeqCst);
        if let Some(error) = lock(&self.verify_error).take() {
            Err(error)
        } else {
            Ok(true)
        }
    }

    fn close(&self) {
        self.closed.store(true, Ordering::SeqCst);
    }
}
