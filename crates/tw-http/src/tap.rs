//! Live-path side of the G12 tap: wrappers that hand a copy of what passes to [`tw_record::Tap`] and never
//! wait on it (D05 §5 P11, §9.5).

use std::io;
use std::pin::Pin;
use std::task::{Context, Poll, ready};

use bytes::Bytes;
use hyper::body::{Body, Frame, SizeHint};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tw_record::ws::Direction;
use tw_record::{BodyDir, Tap};

/// A body passed through unchanged; with a tap, every data frame is also copied to the capture.
pub struct TapBody<B> {
    inner: B,
    tap: Option<(Tap, BodyDir)>,
}

impl<B> TapBody<B> {
    pub(crate) fn new(inner: B, tap: Option<(Tap, BodyDir)>) -> Self {
        Self { inner, tap }
    }
}

impl<B> Body for TapBody<B>
where
    B: Body<Data = Bytes> + Unpin,
{
    type Data = Bytes;
    type Error = B::Error;

    fn poll_frame(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, B::Error>>> {
        let polled = ready!(Pin::new(&mut self.inner).poll_frame(cx));
        if let Some((tap, dir)) = &self.tap {
            match &polled {
                Some(Ok(frame)) => {
                    if let Some(data) = frame.data_ref() {
                        tap.body(*dir, data.clone());
                    }
                }
                Some(Err(_)) => {
                    tap.body_end(*dir, false);
                    self.tap = None;
                }
                None => {
                    tap.body_end(*dir, true);
                    self.tap = None;
                }
            }
        }
        Poll::Ready(polled)
    }

    fn is_end_stream(&self) -> bool {
        self.inner.is_end_stream()
    }

    fn size_hint(&self) -> SizeHint {
        self.inner.size_hint()
    }
}

impl<B> Drop for TapBody<B> {
    fn drop(&mut self) {
        // Dropped before its end: the client left or the exchange failed.
        if let Some((tap, dir)) = self.tap.take() {
            tap.body_end(dir, false);
        }
    }
}

/// One side of a tunneled socket; bytes read from it are copied to the capture as `direction`.
pub(crate) struct TapIo<T> {
    inner: T,
    tap: Option<Tap>,
    direction: Direction,
}

impl<T> TapIo<T> {
    pub(crate) fn new(inner: T, tap: Option<Tap>, direction: Direction) -> Self {
        Self {
            inner,
            tap,
            direction,
        }
    }
}

impl<T: AsyncRead + Unpin> AsyncRead for TapIo<T> {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let before = buf.filled().len();
        let polled = Pin::new(&mut self.inner).poll_read(cx, buf);
        if let (Poll::Ready(Ok(())), Some(tap)) = (&polled, &self.tap) {
            let read = &buf.filled()[before..];
            if !read.is_empty() {
                tap.ws_data(self.direction, Bytes::copy_from_slice(read));
            }
        }
        polled
    }
}

impl<T: AsyncWrite + Unpin> AsyncWrite for TapIo<T> {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        Pin::new(&mut self.inner).poll_write(cx, buf)
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_shutdown(cx)
    }

    fn poll_write_vectored(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        bufs: &[io::IoSlice<'_>],
    ) -> Poll<io::Result<usize>> {
        Pin::new(&mut self.inner).poll_write_vectored(cx, bufs)
    }

    fn is_write_vectored(&self) -> bool {
        self.inner.is_write_vectored()
    }
}
