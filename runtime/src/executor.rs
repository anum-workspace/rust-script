use std::future::Future;
use std::task::{Context, Poll, Waker};

/// Poll a RustScript-supported future to completion on the current thread.
///
/// This executor uses a no-op waker and is intended only for the current
/// RustScript async subset, which has no external wake sources.
pub fn block_on<F: Future>(future: F) -> F::Output {
    let waker = Waker::noop();
    let mut context = Context::from_waker(waker);
    let mut future = std::pin::pin!(future);
    loop {
        match future.as_mut().poll(&mut context) {
            Poll::Ready(value) => return value,
            Poll::Pending => std::thread::yield_now(),
        }
    }
}
