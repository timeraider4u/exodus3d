//! Background work without threads: futures polled once per frame.
//!
//! Loading must not block the browser's main thread, and the brief rules
//! out threads, so loads run as futures. The game loop polls every
//! unfinished one before each frame. A future that waits on the browser
//! (a fetch) is simply polled again next frame, so no waker is needed.

use std::cell::RefCell;
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use std::task::{Context, Waker};

type Job = Pin<Box<dyn Future<Output = ()>>>;

/// The result of work started with [`App::spawn`](crate::App::spawn),
/// once it is ready.
#[derive(Debug)]
pub struct Task<T> {
    slot: Rc<RefCell<Option<T>>>,
}

impl<T> Task<T> {
    /// Whether the result is ready (and not taken yet).
    pub fn is_ready(&self) -> bool {
        self.slot.borrow().is_some()
    }

    /// Takes the result if it is ready.
    pub fn take(&mut self) -> Option<T> {
        self.slot.borrow_mut().take()
    }
}

/// The unfinished futures.
#[derive(Default)]
pub(crate) struct Tasks {
    jobs: Vec<Job>,
}

impl std::fmt::Debug for Tasks {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Tasks")
            .field("pending", &self.jobs.len())
            .finish()
    }
}

impl Tasks {
    pub(crate) fn spawn<T: 'static>(&mut self, work: impl Future<Output = T> + 'static) -> Task<T> {
        let slot = Rc::new(RefCell::new(None));
        let out = Rc::clone(&slot);
        self.jobs.push(Box::pin(async move {
            let value = work.await;
            *out.borrow_mut() = Some(value);
        }));
        Task { slot }
    }

    /// Polls every unfinished future once and drops the finished ones.
    pub(crate) fn poll(&mut self) {
        let mut cx = Context::from_waker(Waker::noop());
        self.jobs
            .retain_mut(|job| job.as_mut().poll(&mut cx).is_pending());
    }

    pub(crate) fn pending(&self) -> usize {
        self.jobs.len()
    }
}

#[cfg(test)]
mod tests {
    use std::task::Poll;

    use super::*;

    /// A future that is pending for `n` polls.
    struct Wait(u32);

    impl Future for Wait {
        type Output = u32;
        fn poll(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<u32> {
            if self.0 == 0 {
                Poll::Ready(7)
            } else {
                self.0 -= 1;
                Poll::Pending
            }
        }
    }

    #[test]
    fn results_arrive_after_enough_polls() {
        let mut tasks = Tasks::default();
        let mut quick = tasks.spawn(async { "now" });
        let mut slow = tasks.spawn(Wait(2));
        assert_eq!(tasks.pending(), 2);
        assert!(!quick.is_ready());
        tasks.poll();
        assert_eq!(quick.take(), Some("now"));
        assert_eq!(quick.take(), None);
        assert!(!slow.is_ready());
        tasks.poll();
        tasks.poll();
        assert!(slow.is_ready());
        assert_eq!(slow.take(), Some(7));
        assert_eq!(tasks.pending(), 0);
        assert!(format!("{tasks:?}").contains("pending: 0"));
    }
}
