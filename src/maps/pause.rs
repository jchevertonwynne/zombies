//! Work that can be done a little at a time, for a browser that has one thread (#743).
//!
//! A Custom Map's check takes a second or so. Natively it runs on its own thread; a Web Worker
//! can't run it in a browser (it would need its own copy of the wasm, with no `localStorage` for
//! the Map's files and none of the process's checked Maps), so the check is written with
//! [`Pause::point`]s in it and a browser runs it a frame's slice at a time through a [`Stepper`].
//! Everywhere else a `Pause` is never over budget, so the same code runs straight through ([`finish`])
//! with no cost but a branch at each point.

use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex, PoisonError};
use std::task::{Context, Poll, Waker};
use std::time::Duration;

#[cfg(not(target_arch = "wasm32"))]
use std::time::Instant;
#[cfg(target_arch = "wasm32")]
use web_time::Instant;

/// Where a job may give up the rest of its frame: the time it may run to, if it has a limit.
#[derive(Clone, Default)]
pub struct Pause(Option<Arc<Mutex<Instant>>>);

impl Pause {
    /// Never over budget: a job with this runs straight through.
    pub fn never() -> Self {
        Pause(None)
    }

    /// A pause point. If the slice this job was given is spent, yields once, so whoever is running
    /// it gets back in control and the job carries on at its next slice.
    pub async fn point(&self) {
        if self.spent() {
            Yield(false).await;
        }
    }

    fn spent(&self) -> bool {
        self.0.as_ref().is_some_and(|until| Instant::now() >= *until.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

/// Pending once, so the poller returns, then ready.
struct Yield(bool);

impl Future for Yield {
    type Output = ();
    fn poll(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<()> {
        if self.0 {
            Poll::Ready(())
        } else {
            self.0 = true;
            Poll::Pending
        }
    }
}

/// Runs `job` to its end on this thread, however often it pauses (it is given [`Pause::never`] when
/// it is meant to pause nowhere).
pub fn finish<T>(job: impl Future<Output = T>) -> T {
    let mut job = std::pin::pin!(job);
    let mut cx = Context::from_waker(Waker::noop());
    loop {
        if let Poll::Ready(done) = job.as_mut().poll(&mut cx) {
            return done;
        }
    }
}

/// A job run a slice at a time.
pub struct Stepper<T> {
    job: Option<Pin<Box<dyn Future<Output = T> + Send>>>,
    until: Arc<Mutex<Instant>>,
    /// How many slices it has taken so far.
    pub slices: usize,
}

impl<T> Stepper<T> {
    /// `make` is given the `Pause` its job must come to a `point` of.
    pub fn new<F: Future<Output = T> + Send + 'static>(make: impl FnOnce(Pause) -> F) -> Self {
        let until = Arc::new(Mutex::new(Instant::now()));
        let job = Box::pin(make(Pause(Some(Arc::clone(&until)))));
        Stepper { job: Some(job), until, slices: 0 }
    }

    /// Runs the job for about `slice` (it only stops at a `point`, so a stretch between two points
    /// can run over), and returns what it came to if it is over. Once it is, answers `None`.
    pub fn run(&mut self, slice: Duration) -> Option<T> {
        let job = self.job.as_mut()?;
        *self.until.lock().unwrap_or_else(PoisonError::into_inner) = Instant::now() + slice;
        self.slices += 1;
        match job.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
            Poll::Ready(done) => {
                self.job = None;
                Some(done)
            }
            Poll::Pending => None,
        }
    }

    /// Whether the job is over.
    pub fn is_over(&self) -> bool {
        self.job.is_none()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A job of `points` pause points that counts how many it has passed.
    async fn counting(pause: Pause, points: usize, seen: Arc<Mutex<usize>>) -> usize {
        for _ in 0..points {
            *seen.lock().unwrap() += 1;
            pause.point().await;
        }
        points
    }

    #[test]
    fn a_job_with_no_limit_runs_straight_through() {
        let seen = Arc::default();
        assert_eq!(finish(counting(Pause::never(), 50, Arc::clone(&seen))), 50);
        assert_eq!(*seen.lock().unwrap(), 50);
    }

    #[test]
    fn a_spent_slice_stops_it_at_the_next_point_and_it_goes_on_from_there() {
        let seen = Arc::new(Mutex::new(0));
        let mut stepper = Stepper::new(|pause| counting(pause, 5, Arc::clone(&seen)));
        // With nothing to spend, each slice does the work to its first point, then yields.
        let mut done = None;
        let mut progress = Vec::new();
        while done.is_none() {
            done = stepper.run(Duration::ZERO);
            progress.push(*seen.lock().unwrap());
        }
        assert_eq!(done, Some(5));
        assert_eq!(progress, [1, 2, 3, 4, 5, 5]);
        assert_eq!(stepper.slices, 6);
        assert!(stepper.is_over());
        assert_eq!(stepper.run(Duration::ZERO), None, "a finished job isn't run again");
    }

    #[test]
    fn a_long_slice_does_it_all_at_once() {
        let seen = Arc::default();
        let mut stepper = Stepper::new(|pause| counting(pause, 1000, Arc::clone(&seen)));
        assert_eq!(stepper.run(Duration::from_secs(60)), Some(1000));
        assert_eq!(stepper.slices, 1);
    }

    #[test]
    fn a_slice_is_bounded_by_its_time_not_by_the_work() {
        let seen = Arc::new(Mutex::new(0));
        let mut stepper = Stepper::new(|pause| async move {
            for _ in 0..1000 {
                std::thread::sleep(Duration::from_millis(1));
                *seen.lock().unwrap() += 1;
                pause.point().await;
            }
        });
        let start = Instant::now();
        assert!(stepper.run(Duration::from_millis(10)).is_none());
        assert!(start.elapsed() < Duration::from_millis(200), "one slice stopped at its budget");
    }
}
