//! Incremental byte-level Server-Sent Events (SSE) parser.
//!
//! Replaces `eventsource-stream` 0.2.3 (RUSTSEC-2026-0733, panic on a leading
//! UTF-8 BOM). Operates directly on raw byte chunks so split multi-byte UTF-8
//! characters and split BOM sequences are handled safely without panicking.

use futures_util::stream::{self, Stream, StreamExt};
use std::collections::VecDeque;
use std::fmt::Display;

const UTF8_BOM: [u8; 3] = [0xEF, 0xBB, 0xBF];

#[derive(Default)]
pub(crate) struct SseParser {
    line_buf: Vec<u8>,
    data_lines: Vec<String>,
    pending_cr: bool,
    bom_state: BomState,
}

#[derive(Default)]
enum BomState {
    #[default]
    Checking,
    Done,
}

impl SseParser {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    pub(crate) fn push(&mut self, mut chunk: &[u8]) -> Vec<String> {
        let mut events = Vec::new();
        if chunk.is_empty() {
            return events;
        }

        // Strip at most one leading UTF-8 BOM even when split across chunks.
        if matches!(self.bom_state, BomState::Checking) {
            let mut prefix = Vec::with_capacity(3);
            let combined_len = self.line_buf.len() + chunk.len();
            if combined_len < UTF8_BOM.len() {
                prefix.extend_from_slice(&self.line_buf);
                prefix.extend_from_slice(chunk);
                if UTF8_BOM.starts_with(&prefix) {
                    self.line_buf.extend_from_slice(chunk);
                    return events;
                }
                self.bom_state = BomState::Done;
            } else {
                let take_from_chunk = UTF8_BOM.len().saturating_sub(self.line_buf.len());
                prefix.extend_from_slice(&self.line_buf);
                prefix.extend_from_slice(&chunk[..take_from_chunk]);
                self.bom_state = BomState::Done;
                if prefix == UTF8_BOM {
                    self.line_buf.clear();
                    chunk = &chunk[take_from_chunk..];
                    if chunk.is_empty() {
                        return events;
                    }
                }
            }
        }

        for &byte in chunk {
            if self.pending_cr {
                self.pending_cr = false;
                if byte == b'\n' {
                    continue;
                }
            }

            match byte {
                b'\r' => {
                    self.finish_line(&mut events);
                    self.pending_cr = true;
                }
                b'\n' => {
                    self.finish_line(&mut events);
                }
                _ => self.line_buf.push(byte),
            }
        }

        events
    }

    pub(crate) fn finish(&mut self) -> Vec<String> {
        let mut events = Vec::new();
        self.pending_cr = false;
        self.bom_state = BomState::Done;

        if !self.line_buf.is_empty() {
            self.finish_line(&mut events);
        }
        if !self.data_lines.is_empty() {
            events.push(self.data_lines.join("\n"));
            self.data_lines.clear();
        }
        events
    }

    fn finish_line(&mut self, events: &mut Vec<String>) {
        if self.line_buf.is_empty() {
            if !self.data_lines.is_empty() {
                events.push(self.data_lines.join("\n"));
                self.data_lines.clear();
            }
            return;
        }

        let line = String::from_utf8_lossy(&self.line_buf);
        // Ignore comments (lines beginning with ':').
        if !line.starts_with(':') {
            let (field, value) = match line.split_once(':') {
                Some((f, v)) => (f, v.strip_prefix(' ').unwrap_or(v)),
                None => (line.as_ref(), ""),
            };
            if field == "data" {
                self.data_lines.push(value.to_string());
            }
        }
        self.line_buf.clear();
    }
}

/// Convert a chunked byte stream into a stream of SSE `data` event payloads.
pub(crate) fn sse_data_stream<S, B, E>(stream: S) -> impl Stream<Item = Result<String, String>>
where
    S: Stream<Item = Result<B, E>> + Unpin,
    B: AsRef<[u8]>,
    E: Display,
{
    let state = (stream, SseParser::new(), VecDeque::<String>::new(), false);
    stream::unfold(
        state,
        |(mut inner, mut parser, mut queue, mut ended)| async move {
            loop {
                if let Some(event) = queue.pop_front() {
                    return Some((Ok(event), (inner, parser, queue, ended)));
                }
                if ended {
                    return None;
                }
                match inner.next().await {
                    Some(Ok(chunk)) => {
                        for event in parser.push(chunk.as_ref()) {
                            queue.push_back(event);
                        }
                    }
                    Some(Err(err)) => {
                        ended = true;
                        return Some((Err(err.to_string()), (inner, parser, queue, ended)));
                    }
                    None => {
                        ended = true;
                        for event in parser.finish() {
                            queue.push_back(event);
                        }
                    }
                }
            }
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_multiple_events_and_ignores_comments_and_other_fields() {
        let mut parser = SseParser::new();
        let input =
            b": keep-alive\nevent: message\nid: 1\ndata: hello\n\nretry: 1000\ndata:world\n\n";
        let events = parser.push(input);
        assert_eq!(events, vec!["hello", "world"]);
        assert!(parser.finish().is_empty());
    }

    #[test]
    fn strips_leading_utf8_bom_without_panicking() {
        let mut parser = SseParser::new();
        let mut events = parser.push(b"\xEF\xBB\xBFdata: first\n\ndata: second\n\n");
        events.extend(parser.finish());
        assert_eq!(events, vec!["first", "second"]);
    }

    #[test]
    fn strips_utf8_bom_split_byte_by_byte() {
        let input = b"\xEF\xBB\xBFdata: ok\n\n";
        let mut parser = SseParser::new();
        let mut events = Vec::new();
        for byte in input {
            events.extend(parser.push(std::slice::from_ref(byte)));
        }
        events.extend(parser.finish());
        assert_eq!(events, vec!["ok"]);
    }

    #[test]
    fn handles_split_multibyte_utf8_across_chunks() {
        let payload = "data: Привет 🌍\n\n".as_bytes();
        let mut parser = SseParser::new();
        let mut events = Vec::new();
        // Split right inside multi-byte UTF-8 sequences.
        for chunk in payload.chunks(2) {
            events.extend(parser.push(chunk));
        }
        events.extend(parser.finish());
        assert_eq!(events, vec!["Привет 🌍"]);
    }

    #[test]
    fn joins_multiline_data_and_handles_crlf_and_comments() {
        let mut parser = SseParser::new();
        let input = b": ping\r\ndata: line1\r\ndata:  line2\r\n\r\n";
        let mut events = Vec::new();
        for chunk in input.chunks(5) {
            events.extend(parser.push(chunk));
        }
        events.extend(parser.finish());
        assert_eq!(events, vec!["line1\n line2"]);
    }

    #[test]
    fn handles_trailing_event_without_blank_line_and_lone_cr() {
        let mut parser = SseParser::new();
        let mut events = parser.push(b"data: one\rdata: two\r\rdata: three");
        events.extend(parser.finish());
        assert_eq!(events, vec!["one\ntwo", "three"]);
    }

    #[tokio::test]
    async fn sse_data_stream_yields_events_and_propagates_errors() {
        let chunks: Vec<Result<&[u8], &str>> = vec![
            Ok(b"\xEF\xBB\xBFdata: a\n\n"),
            Ok(b"data: b\n\n"),
            Err("boom"),
        ];
        let items: Vec<Result<String, String>> =
            sse_data_stream(stream::iter(chunks)).collect().await;
        assert_eq!(
            items,
            vec![
                Ok("a".to_string()),
                Ok("b".to_string()),
                Err("boom".to_string()),
            ]
        );
    }
}
