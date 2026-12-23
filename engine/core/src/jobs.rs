//! Background work with one interface on every platform.
//!
//! Native builds run jobs on worker threads. The browser build has no threads it can rely on
//! (GitHub Pages cannot send the headers `SharedArrayBuffer` needs), so there the same jobs wait
//! in a queue and [`Jobs::pump`] runs them on the main thread within a time budget. Jobs must
//! therefore be short, and must not depend on the order in which they finish.

use std::{collections::VecDeque, sync::{Arc, Condvar, Mutex, atomic::{AtomicBool, AtomicUsize, Ordering}}};

type Job = Box<dyn FnOnce() + Send>;
struct Shared { q: Mutex<VecDeque<Job>>, cv: Condvar, stop: AtomicBool, live: AtomicUsize }
pub struct Jobs { s: Arc<Shared>, threads: usize }
/// The result of a job, once there is one.
pub struct Handle<T>(Arc<Mutex<Option<T>>>);
impl<T> Handle<T> {
    pub fn try_take(&self) -> Option<T> { self.0.lock().unwrap().take() }
}

impl Jobs {
    /// `threads == 0` runs everything in [`Jobs::pump`]; that is also what happens on the web.
    pub fn new(threads: usize) -> Jobs {
        let s = Arc::new(Shared { q: Mutex::new(VecDeque::new()), cv: Condvar::new(), stop: AtomicBool::new(false), live: AtomicUsize::new(0) });
        // A page has no threads of its own.
        let threads = if cfg!(target_arch = "wasm32") { 0 } else { threads };
        #[cfg(not(target_arch = "wasm32"))]
        for i in 0..threads {
            let s = s.clone();
            let _ = std::thread::Builder::new().name(format!("inf-job-{i}")).spawn(move || loop {
                let job = {
                    let mut q = s.q.lock().unwrap();
                    loop {
                        if s.stop.load(Ordering::Acquire) { return }
                        if let Some(j) = q.pop_front() { break j }
                        q = s.cv.wait(q).unwrap();
                    }
                };
                job();
            });
        }
        Jobs { s, threads }
    }
    pub fn threads(&self) -> usize { self.threads }
    /// Jobs queued or running.
    pub fn pending(&self) -> usize { self.s.live.load(Ordering::Acquire) }
    pub fn spawn<T: Send + 'static>(&self, f: impl FnOnce() -> T + Send + 'static) -> Handle<T> {
        let slot = Arc::new(Mutex::new(None));
        let (out, s) = (slot.clone(), self.s.clone());
        self.s.live.fetch_add(1, Ordering::AcqRel);
        self.s.q.lock().unwrap().push_back(Box::new(move || {
            let v = f();
            *out.lock().unwrap() = Some(v);
            s.live.fetch_sub(1, Ordering::AcqRel);
        }));
        self.s.cv.notify_one();
        Handle(slot)
    }
    /// Runs queued jobs here while `go_on()` says there is time. Does nothing when threads exist.
    pub fn pump(&self, mut go_on: impl FnMut() -> bool) {
        if self.threads > 0 { return }
        while go_on() {
            let Some(j) = self.s.q.lock().unwrap().pop_front() else { return };
            j();
        }
    }
    /// Splits `data` into chunks and processes them, in parallel where there are threads. Each
    /// chunk must depend only on its own index and shared read-only state, so the result is the
    /// same whatever the thread count.
    pub fn for_chunks<T: Send>(&self, data: &mut [T], chunk: usize, f: impl Fn(usize, &mut [T]) + Sync) {
        let chunk = chunk.max(1);
        #[cfg(not(target_arch = "wasm32"))]
        if self.threads > 1 && data.len() > chunk {
            let work = Mutex::new(data.chunks_mut(chunk).enumerate());
            std::thread::scope(|s| {
                for _ in 0..self.threads.min(8) {
                    s.spawn(|| loop {
                        let next = work.lock().unwrap().next();
                        let Some((i, c)) = next else { return };
                        f(i * chunk, c);
                    });
                }
            });
            return;
        }
        for (i, c) in data.chunks_mut(chunk).enumerate() { f(i * chunk, c) }
    }
}
impl Drop for Jobs {
    fn drop(&mut self) { self.s.stop.store(true, Ordering::Release); self.s.cv.notify_all() }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn pumped_and_threaded_jobs_give_the_same_results() {
        for t in [0, 3] {
            let j = Jobs::new(t);
            let h: Vec<_> = (0..50u64).map(|i| j.spawn(move || crate::mix64(i))).collect();
            while j.pending() > 0 { j.pump(|| true); std::thread::yield_now() }
            for (i, h) in h.iter().enumerate() { assert_eq!(h.try_take(), Some(crate::mix64(i as u64))) }
        }
    }
    #[test] fn the_budget_is_respected() {
        let j = Jobs::new(0);
        for _ in 0..10 { j.spawn(|| ()); }
        let mut left = 4;
        j.pump(|| { left -= 1; left >= 0 });
        assert_eq!(j.pending(), 6);
    }
    #[test] fn chunked_loops_cover_every_element() {
        for t in [0, 4] {
            let mut v = vec![0usize; 1003];
            Jobs::new(t).for_chunks(&mut v, 64, |o, c| for (i, x) in c.iter_mut().enumerate() { *x = o + i });
            assert!(v.iter().enumerate().all(|(i, x)| i == *x));
        }
    }
}
