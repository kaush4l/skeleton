//! Reading a connection no faster than its answers are taken (RUN-21).
//!
//! In plain words: the web framework reads everything a client has sent
//! and parses every request in it at once, each with room for 96 headers
//! (about 5 KiB). A client that sends thousands of requests on one
//! connection and never reads an answer made wickd hold 15 MB for that one
//! connection. So each accepted connection is read through a pacer
//! ([`Paced`]): it hands the framework at most [`READ_STEP`] bytes while
//! the connection waits for a request, as much as a request's body may be
//! while the guard reads one, and nothing while a request is being
//! answered or its answer has not been taken. A client must take answers
//! for wickd to read more of what it sent: what it sent stays in the
//! machine's own socket buffer, outside wickd.
//!
//! Under TLS the pacer reads above it, from what TLS has decrypted (B6): a
//! body's allowance counted in TLS records would be spent on their framing
//! and leave the body's last record half read, never finished.
//!
//! It parses nothing: it counts bytes and watches three facts the web
//! layer tells it ([`Pace`]): a request is in service (`steady.rs`), its
//! body is wanted (`gate.rs`), an answer is in hand and not yet taken
//! (`steady.rs`'s `Connection`). Writing is not paced.
//!
//! Expert terms: read-side back-pressure, flow control at the transport,
//! HTTP/1.1 pipelining (RFC 9112 9.3.2).

use std::cell::{Cell, RefCell};
use std::io;
use std::pin::Pin;
use std::rc::Rc;
use std::task::{Context, Poll, Waker};

use actix_web::rt::net::{ActixStream, Ready};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};

/// How many bytes are read at a time while a connection waits for a
/// request: more than a browser's request head (about 1 KiB, a few with
/// cookies), small enough that pipelined requests read ahead stay few. A
/// head longer than this is read a step at a time, as long as no request
/// has begun.
pub const READ_STEP: usize = 4 * 1024;

/// What the web layer tells the pacer of one connection. Shared (`Rc`)
/// between the connection's reader, its [`crate::steady::Connection`] and
/// the gate, all on the connection's own worker.
#[derive(Default)]
pub struct Pace {
    /// Bytes that may still be read before the next fact changes.
    allowed: Cell<usize>,
    /// A request is being answered (from the web layer's start to its
    /// answer being ready).
    in_service: Cell<bool>,
    /// An answer is in hand and not yet wholly taken by the client.
    answer_in_hand: Cell<bool>,
    /// The reader, waiting for one of the facts to change.
    waiting: RefCell<Option<Waker>>,
    /// A step was spent while waiting for a request, and the reader was
    /// stopped once since, so the web server has parsed what it read: if
    /// it still waits for a request, its head is longer than a step.
    paused: Cell<bool>,
}

impl Pace {
    /// Wake the reader, keeping its waker: a fact can change several times
    /// within one turn of the web server (an answer taken, the next begun
    /// and taken), and each must reach it.
    fn wake(&self) {
        if let Some(waker) = self.waiting.borrow().as_ref() {
            waker.wake_by_ref();
        }
    }

    /// A request reached the web layer: read nothing more until it is
    /// answered, unless its body is wanted.
    pub fn request_started(&self) {
        self.in_service.set(true);
        self.allowed.set(0);
    }

    /// The request ended with no answer of the web layer's own (an error the
    /// web server answers): the connection may read its next request.
    pub fn request_ended(&self) {
        self.in_service.set(false);
        self.wake();
    }

    /// The guard wants the request's body: up to `most` bytes may be read.
    pub fn body_wanted(&self, most: usize) {
        self.allowed.set(most);
        self.wake();
    }

    /// The body was read (or refused): read nothing more for this request.
    pub fn body_read(&self) {
        self.allowed.set(0);
    }

    /// The request's answer is ready: it is in hand until it is taken.
    pub fn answer_ready(&self) {
        self.in_service.set(false);
        self.answer_in_hand.set(true);
        self.allowed.set(0);
    }

    /// The answer was wholly taken (or let go): the connection may wait for
    /// its next request, a step at a time.
    pub fn answer_taken(&self) {
        self.answer_in_hand.set(false);
        self.wake();
    }

    /// Waiting for a request: none is being answered and no answer is in
    /// hand.
    fn waiting_for_a_request(&self) -> bool {
        !self.in_service.get() && !self.answer_in_hand.get()
    }

    /// How many bytes may be read now. A step spent while waiting for a
    /// request first stops the reader once (`None`: stop, and be asked
    /// again at once), so the web server parses what it read and a request
    /// it found begins; asked again and still waiting, the head is longer
    /// than a step: another step.
    fn may_read(&self) -> Option<usize> {
        let waiting_for_a_request = !self.in_service.get() && !self.answer_in_hand.get();
        if waiting_for_a_request && self.allowed.get() == 0 {
            if !self.paused.replace(true) {
                return None;
            }
            self.paused.set(false);
            self.allowed.set(READ_STEP);
        }
        Some(self.allowed.get())
    }
}

/// An accepted connection, read through its [`Pace`]. Everything else
/// passes straight through to the stream inside.
pub struct Paced<T> {
    inner: T,
    pace: Rc<Pace>,
    /// Read while waiting for a request, and not yet handed on: the start
    /// of a request whose head has not ended. The web server is handed
    /// only whole heads while reading stops after them, so it never holds
    /// half a head, whose own deadline would end the connection.
    kept: Vec<u8>,
}

impl<T> Paced<T> {
    pub fn new(inner: T) -> Paced<T> {
        Paced { inner, pace: Rc::new(Pace::default()), kept: Vec::new() }
    }

    /// The stream inside (the TCP connection), for its peer and its socket.
    pub fn get_ref(&self) -> &T {
        &self.inner
    }

    /// This connection's pace, for the web layer to tell.
    pub fn pace(&self) -> Rc<Pace> {
        Rc::clone(&self.pace)
    }
}

impl<T: AsyncRead + Unpin> AsyncRead for Paced<T> {
    fn poll_read(self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &mut ReadBuf<'_>) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        let known = this.pace.waiting.borrow().as_ref().is_some_and(|w| w.will_wake(cx.waker()));
        if !known {
            this.pace.waiting.replace(Some(cx.waker().clone()));
        }
        let may = match this.pace.may_read() {
            Some(may) => may,
            None => {
                // Stopped once: the web server parses what it has, then asks
                // again (a request it found has begun by then).
                cx.waker().wake_by_ref();
                return Poll::Pending;
            }
        };
        // What was kept back goes first, when a body is wanted or the
        // connection waits for a request (never while one is answered).
        if !this.kept.is_empty() && (this.pace.waiting_for_a_request() || may > 0) {
            if let Some(end) = handed_end(&this.kept, this.pace.waiting_for_a_request()) {
                let n = end.min(buf.remaining());
                buf.put_slice(&this.kept[..n]);
                this.kept.drain(..n);
                return Poll::Ready(Ok(()));
            }
        }
        if may == 0 {
            return Poll::Pending;
        }
        let mut fresh = vec![0u8; may.min(READ_STEP.max(buf.remaining()))];
        let mut part = ReadBuf::new(&mut fresh);
        match Pin::new(&mut this.inner).poll_read(cx, &mut part) {
            Poll::Ready(Ok(())) => {
                let got = part.filled().len();
                this.pace.allowed.set(this.pace.allowed.get().saturating_sub(got));
                if got == 0 {
                    // The client closed its side: hand what is kept, then the end.
                    let n = this.kept.len().min(buf.remaining());
                    buf.put_slice(&this.kept[..n]);
                    this.kept.drain(..n);
                    return Poll::Ready(Ok(()));
                }
                this.kept.extend_from_slice(&fresh[..got]);
                let end = handed_end(&this.kept, this.pace.waiting_for_a_request()).unwrap_or(0);
                let n = end.min(buf.remaining());
                if n == 0 {
                    // Nothing whole yet: read more at once.
                    cx.waker().wake_by_ref();
                    return Poll::Pending;
                }
                buf.put_slice(&this.kept[..n]);
                this.kept.drain(..n);
                Poll::Ready(Ok(()))
            }
            other => other,
        }
    }
}

/// How much of `kept` may be handed on now. Waiting for a request: up to
/// the end of the last whole head (a blank line), or all of it when no head
/// has ended yet (the head is long, and reading goes on); else (a body is
/// wanted) all of it.
fn handed_end(kept: &[u8], waiting_for_a_request: bool) -> Option<usize> {
    if kept.is_empty() {
        return None;
    }
    if !waiting_for_a_request {
        return Some(kept.len());
    }
    let ends = |pattern: &[u8]| kept.windows(pattern.len()).rposition(|w| w == pattern).map(|at| at + pattern.len());
    match ends(b"\r\n\r\n").max(ends(b"\n\n")) {
        Some(end) => Some(end),
        None => Some(kept.len()),
    }
}

impl<T: AsyncWrite + Unpin> AsyncWrite for Paced<T> {
    fn poll_write(self: Pin<&mut Self>, cx: &mut Context<'_>, data: &[u8]) -> Poll<io::Result<usize>> {
        Pin::new(&mut self.get_mut().inner).poll_write(cx, data)
    }

    fn poll_write_vectored(self: Pin<&mut Self>, cx: &mut Context<'_>, data: &[io::IoSlice<'_>]) -> Poll<io::Result<usize>> {
        Pin::new(&mut self.get_mut().inner).poll_write_vectored(cx, data)
    }

    fn is_write_vectored(&self) -> bool {
        self.inner.is_write_vectored()
    }

    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.get_mut().inner).poll_flush(cx)
    }

    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.get_mut().inner).poll_shutdown(cx)
    }
}

impl<T: ActixStream> ActixStream for Paced<T> {
    fn poll_read_ready(&self, cx: &mut Context<'_>) -> Poll<io::Result<Ready>> {
        self.inner.poll_read_ready(cx)
    }

    fn poll_write_ready(&self, cx: &mut Context<'_>) -> Poll<io::Result<Ready>> {
        self.inner.poll_write_ready(cx)
    }
}

/// A connection's TCP stream and its pace, from what the web server hands
/// a new connection (`on_connect`): plain, or TLS (paced above it, B6).
pub fn stream_of(io: &dyn std::any::Any) -> Option<(&actix_web::rt::net::TcpStream, Rc<Pace>)> {
    use actix_web::rt::net::TcpStream;
    if let Some(plain) = io.downcast_ref::<Paced<TcpStream>>() {
        return Some((plain.get_ref(), plain.pace()));
    }
    tls_stream_of(io)
}

/// A TLS connection's TCP stream and pace (the `tls` add-on).
#[cfg(feature = "tls")]
fn tls_stream_of(io: &dyn std::any::Any) -> Option<(&actix_web::rt::net::TcpStream, Rc<Pace>)> {
    use actix_tls::accept::rustls_0_23::TlsStream;
    use actix_web::rt::net::TcpStream;
    io.downcast_ref::<Paced<TlsStream<TcpStream>>>().map(|tls| ((**tls.get_ref()).get_ref().0, tls.pace()))
}

/// Without the `tls` add-on every connection is plain.
#[cfg(not(feature = "tls"))]
fn tls_stream_of(_: &dyn std::any::Any) -> Option<(&actix_web::rt::net::TcpStream, Rc<Pace>)> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_connection_waiting_for_a_request_reads_a_step_at_a_time() {
        let pace = Pace::default();
        assert_eq!(pace.may_read(), None, "stopped once before the first step");
        assert_eq!(pace.may_read(), Some(READ_STEP));
        pace.allowed.set(0);
        assert_eq!(pace.may_read(), None, "the web server parses the step first");
        assert_eq!(pace.may_read(), Some(READ_STEP), "a head longer than a step gets another");
    }

    #[test]
    fn nothing_is_read_while_a_request_is_answered_or_its_answer_not_taken() {
        let pace = Pace::default();
        pace.request_started();
        assert_eq!(pace.may_read(), Some(0), "in service");
        pace.body_wanted(70_000);
        assert_eq!(pace.may_read(), Some(70_000), "its body is wanted");
        pace.body_read();
        assert_eq!(pace.may_read(), Some(0));
        pace.answer_ready();
        assert_eq!(pace.may_read(), Some(0), "its answer is in hand");
        pace.answer_taken();
        assert_eq!(pace.may_read(), None, "taken: the next request, after a stop");
        assert_eq!(pace.may_read(), Some(READ_STEP));
    }
}
