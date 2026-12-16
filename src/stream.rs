use super::*;
use hyper::body::{Body, Bytes, Frame};
use std::{
    pin::Pin,
    task::{Context, Poll},
};
use tokio::sync::mpsc;

#[derive(Clone)]
pub struct Feed {
    tx: mpsc::Sender<Bytes>,
    partial: std::sync::Arc<std::sync::Mutex<String>>,
}
impl Feed {
    pub async fn closed(&self) {
        self.tx.closed().await
    }
    pub fn partial(&self) -> String {
        self.partial.lock().unwrap().clone()
    }
}
pub async fn emit(tx: Option<&Feed>, event: Value) {
    if let Some(tx) = tx {
        let _ = tx.tx.send(format!("{event}\n").into()).await;
    }
}
struct Events(mpsc::Receiver<Bytes>);
impl Body for Events {
    type Data = Bytes;
    type Error = std::convert::Infallible;
    fn poll_frame(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, Self::Error>>> {
        self.0.poll_recv(cx).map(|v| v.map(|b| Ok(Frame::data(b))))
    }
}
pub fn open() -> (Feed, Response) {
    let (tx, rx) = mpsc::channel(64);
    (
        Feed {
            tx,
            partial: Default::default(),
        },
        (
            [
                ("content-type", "application/x-ndjson"),
                ("x-accel-buffering", "no"),
                ("cache-control", "no-store, no-transform"),
            ],
            axum::body::Body::new(Events(rx)),
        )
            .into_response(),
    )
}

// Decode complete SSE lines only: network chunks may split UTF-8 characters.
#[derive(Default)]
struct Decoder {
    pending: Vec<u8>,
    data: Vec<u8>,
}
impl Decoder {
    fn push(&mut self, chunk: &[u8]) -> Result<Vec<Value>, Code> {
        let mut events = Vec::new();
        for &c in chunk {
            if self.pending.len() + self.data.len() > 4_194_304 {
                return Err(Code::BAD_GATEWAY);
            }
            if c != b'\n' {
                self.pending.push(c);
                continue;
            }
            if self.pending.last() == Some(&b'\r') {
                self.pending.pop();
            }
            if self.pending.is_empty() && !self.data.is_empty() {
                events.push(serde_json::from_slice(&self.data).map_err(|_| Code::BAD_GATEWAY)?);
                self.data.clear();
            } else if let Some(line) = self.pending.strip_prefix(b"data:") {
                self.data.extend_from_slice(line);
                self.data.push(b'\n');
            }
            self.pending.clear();
        }
        Ok(events)
    }
}
pub async fn read(mut res: reqwest::Response, tx: &Feed) -> Result<Value, Code> {
    let mut decoder = Decoder::default();
    while let Some(chunk) = res.chunk().await.map_err(|_| Code::BAD_GATEWAY)? {
        for mut event in decoder.push(&chunk)? {
            match event["type"].as_str() {
                Some("response.output_text.delta") => {
                    if let Some(text) = event["delta"].as_str() {
                        tx.partial.lock().unwrap().push_str(text);
                        emit(Some(tx), json!({"delta":text})).await
                    }
                }
                Some("response.completed") => return Ok(event["response"].take()),
                Some("response.failed" | "response.incomplete" | "error") => {
                    return Err(Code::BAD_GATEWAY);
                }
                _ => {}
            }
        }
    }
    Err(Code::BAD_GATEWAY)
}
#[test]
fn fragmented_sse() {
    let mut d = Decoder::default();
    let mut events = Vec::new();
    for b in "event: response.output_text.delta\r\ndata: {\"delta\":\"**训练**\"}\r\n\r\ndata: {\"type\":\"response.completed\"}\n\n".as_bytes(){events.extend(d.push(&[*b]).unwrap());}
    assert_eq!(events[0]["delta"], "**训练**");
    assert_eq!(events.len(), 2);
}
