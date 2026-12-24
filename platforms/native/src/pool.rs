//! Threads that grow planets and solve chambers while the picture goes on.

use inf_game::app::work::{Done, Task, run};
use std::{sync::{Arc, Mutex, mpsc::{Receiver, Sender, channel}}, thread};

pub struct Pool { orders: Sender<(u64, Task)>, results: Receiver<(u64, Done)>, pub threads: usize }
impl Pool {
    pub fn new(threads: usize) -> Pool {
        let (orders, todo) = channel::<(u64, Task)>();
        let (tell, results) = channel();
        let todo = Arc::new(Mutex::new(todo));
        let mut n = 0;
        for i in 0..threads.max(1) {
            let (todo, tell) = (todo.clone(), tell.clone());
            let work = move || loop {
                let next = { let Ok(q) = todo.lock() else { return }; q.recv() };
                let Ok((id, t)) = next else { return };
                if tell.send((id, run(&t))).is_err() { return }
            };
            if thread::Builder::new().name(format!("work {i}")).stack_size(4 << 20).spawn(work).is_ok() { n += 1 }
        }
        Pool { orders, results, threads: n }
    }
    pub fn submit(&self, id: u64, t: Task) { let _ = self.orders.send((id, t)); }
    pub fn poll(&self) -> Option<(u64, Done)> { self.results.try_recv().ok() }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn every_order_is_answered_once() {
        let p = Pool::new(3);
        for i in 0..12 { p.submit(i, Task::Web { seed: i, grid: 32, count: 1000 }) }
        let mut seen: Vec<u64> = (0..12).map(|_| loop { if let Some((id, d)) = p.poll() { assert!(matches!(d, Done::Web(_))); break id } thread::sleep(std::time::Duration::from_millis(1)) }).collect();
        seen.sort_unstable();
        assert_eq!(seen, (0..12).collect::<Vec<_>>());
        assert!(p.poll().is_none());
    }
}
