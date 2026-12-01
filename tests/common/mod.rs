#![allow(dead_code)]
#![cfg(feature = "cpaas")]

use std::collections::VecDeque;
use std::sync::{Mutex, MutexGuard};

use rs_mailkit::{HttpClient, HttpError, HttpRequest, HttpResponse};
use serde_json::Value;

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Synchronous HTTP mock that records requests and returns queued responses.
pub struct MockHttpClient {
    requests: Mutex<Vec<HttpRequest>>,
    responses: Mutex<VecDeque<Result<HttpResponse, HttpError>>>,
}

impl MockHttpClient {
    pub fn new(responses: Vec<Result<HttpResponse, HttpError>>) -> Self {
        Self {
            requests: Mutex::new(Vec::new()),
            responses: Mutex::new(responses.into()),
        }
    }

    pub fn with_response(response: Result<HttpResponse, HttpError>) -> Self {
        Self::new(vec![response])
    }

    pub fn requests(&self) -> Vec<HttpRequest> {
        lock(&self.requests).clone()
    }

    pub fn call_count(&self) -> usize {
        lock(&self.requests).len()
    }
}

impl HttpClient for MockHttpClient {
    fn execute(&self, request: HttpRequest) -> Result<HttpResponse, HttpError> {
        lock(&self.requests).push(request);
        lock(&self.responses)
            .pop_front()
            .expect("mock response queue is empty")
    }
}

pub fn json_response(status: u16, value: Value) -> Result<HttpResponse, HttpError> {
    Ok(HttpResponse {
        status,
        status_text: String::new(),
        body: value.to_string(),
    })
}

pub fn text_response(status: u16, body: impl Into<String>) -> Result<HttpResponse, HttpError> {
    Ok(HttpResponse {
        status,
        status_text: String::new(),
        body: body.into(),
    })
}

pub fn http_error(message: &str) -> Result<HttpResponse, HttpError> {
    Err(HttpError::new(message))
}

pub fn header_value(request: &HttpRequest, name: &str) -> Option<String> {
    request
        .headers
        .iter()
        .find(|(header_name, _)| header_name.eq_ignore_ascii_case(name))
        .map(|(_, value)| value.clone())
}

pub fn body_json(request: &HttpRequest) -> Value {
    serde_json::from_str(&request.body).expect("request body should be valid JSON")
}

#[cfg(feature = "async")]
pub struct MockAsyncHttpClient {
    requests: Mutex<Vec<HttpRequest>>,
    responses: Mutex<VecDeque<Result<HttpResponse, HttpError>>>,
}

#[cfg(feature = "async")]
impl MockAsyncHttpClient {
    pub fn new(responses: Vec<Result<HttpResponse, HttpError>>) -> Self {
        Self {
            requests: Mutex::new(Vec::new()),
            responses: Mutex::new(responses.into()),
        }
    }

    pub fn with_response(response: Result<HttpResponse, HttpError>) -> Self {
        Self::new(vec![response])
    }

    pub fn requests(&self) -> Vec<HttpRequest> {
        lock(&self.requests).clone()
    }

    pub fn call_count(&self) -> usize {
        lock(&self.requests).len()
    }
}

#[cfg(feature = "async")]
#[async_trait::async_trait]
impl rs_mailkit::AsyncHttpClient for MockAsyncHttpClient {
    async fn execute(&self, request: HttpRequest) -> Result<HttpResponse, HttpError> {
        lock(&self.requests).push(request);
        lock(&self.responses)
            .pop_front()
            .expect("mock response queue is empty")
    }
}
