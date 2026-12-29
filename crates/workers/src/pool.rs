//! A few threads and a queue that says no when it is full.
use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
        mpsc::{Receiver, Sender, SyncSender, TrySendError, channel, sync_channel},
    },
    thread::JoinHandle,
};

/// Tells a job that its result is no longer wanted.
#[derive(Clone)]
pub struct Cancel {
    current: Arc<AtomicU64>,
    mine: u64,
}
impl Cancel {
    pub fn cancelled(&self) -> bool {
        self.current.load(Ordering::Acquire) > self.mine
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome<T> {
    Done(T),
    /// The job panicked. The pool goes on.
    Crashed(String),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    Full,
    /// The job belongs to a generation that has already been given up.
    Late,
}
type Job<T> = (u64, u64, Box<dyn FnOnce(&Cancel) -> T + Send>);

pub struct Pool<T> {
    jobs: Option<SyncSender<Job<T>>>,
    done: Receiver<(u64, u64, Outcome<T>)>,
    current: Arc<AtomicU64>,
    threads: Vec<JoinHandle<()>>,
    /// Results that came back after their generation was given up.
    pub dropped: u64,
}
impl<T: Send + 'static> Pool<T> {
    pub fn new(threads: usize, queue: usize) -> Self {
        let (jobs, todo) = sync_channel::<Job<T>>(queue);
        let (out, done): (Sender<_>, _) = channel();
        let (todo, current) = (Arc::new(Mutex::new(todo)), Arc::new(AtomicU64::new(0)));
        let threads = (0..threads.max(1))
            .map(|_| {
                let (todo, out, current) = (todo.clone(), out.clone(), current.clone());
                std::thread::spawn(move || {
                    loop {
                        let next = todo.lock().map(|q| q.recv());
                        let Ok(Ok((id, mine, job))) = next else { return };
                        let cancel = Cancel { current: current.clone(), mine };
                        if cancel.cancelled() {
                            continue;
                        }
                        let result = match catch_unwind(AssertUnwindSafe(|| job(&cancel))) {
                            Ok(v) => Outcome::Done(v),
                            Err(p) => Outcome::Crashed(
                                p.downcast_ref::<&str>()
                                    .map(|s| s.to_string())
                                    .or_else(|| p.downcast_ref::<String>().cloned())
                                    .unwrap_or_else(|| "no message".into()),
                            ),
                        };
                        if out.send((id, mine, result)).is_err() {
                            return;
                        }
                    }
                })
            })
            .collect();
        Self { jobs: Some(jobs), done, current, threads, dropped: 0 }
    }
    /// Never waits. `id` comes back with the result.
    pub fn submit(
        &self,
        id: u64,
        generation: u64,
        job: impl FnOnce(&Cancel) -> T + Send + 'static,
    ) -> Result<(), Refused> {
        if generation < self.current.load(Ordering::Acquire) {
            return Err(Refused::Late);
        }
        self.jobs.as_ref().unwrap().try_send((id, generation, Box::new(job))).map_err(|e| match e {
            TrySendError::Full(_) => Refused::Full,
            TrySendError::Disconnected(_) => unreachable!("the pool owns its threads"),
        })
    }
    /// Give up on every job of an earlier generation, queued or running.
    pub fn advance(&self, generation: u64) {
        self.current.fetch_max(generation, Ordering::AcqRel);
    }
    /// Results that have arrived and are still wanted.
    pub fn take(&mut self) -> Vec<(u64, Outcome<T>)> {
        let mut out = vec![];
        while let Ok((id, mine, r)) = self.done.try_recv() {
            if mine < self.current.load(Ordering::Acquire) {
                self.dropped += 1;
            } else {
                out.push((id, r));
            }
        }
        out
    }
}
impl<T> Drop for Pool<T> {
    fn drop(&mut self) {
        self.current.store(u64::MAX, Ordering::Release);
        self.jobs = None;
        for t in self.threads.drain(..) {
            _ = t.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    fn wait<T: Send + 'static>(p: &mut Pool<T>, n: usize) -> Vec<(u64, Outcome<T>)> {
        let (mut got, start) = (vec![], Instant::now());
        while got.len() < n && start.elapsed() < Duration::from_secs(5) {
            got.extend(p.take());
            std::thread::sleep(Duration::from_millis(1));
        }
        got
    }
    #[test]
    fn a_full_queue_refuses_instead_of_waiting() {
        let mut p = Pool::new(1, 1);
        let (go, gate) = channel::<()>();
        p.submit(0, 0, move |_| _ = gate.recv()).unwrap();
        while p.submit(1, 0, |_| ()).is_err() {}
        // One is running and one is waiting, or the first is still queued. Either way the next is too many.
        let mut refused = 0;
        for k in 2..5 {
            refused += (p.submit(k, 0, |_| ()) == Err(Refused::Full)) as u32;
        }
        assert!(refused >= 2);
        go.send(()).unwrap();
        assert!(wait(&mut p, 2).len() >= 2);
    }
    #[test]
    fn an_abandoned_generation_never_delivers() {
        let mut p = Pool::new(1, 4);
        let (started, running) = channel();
        p.submit(0, 1, move |c: &Cancel| {
            started.send(()).unwrap();
            while !c.cancelled() {
                std::thread::yield_now();
            }
            "old"
        })
        .unwrap();
        p.submit(1, 1, |_| "old and still queued").unwrap();
        running.recv().unwrap();
        p.advance(2);
        assert_eq!(p.submit(2, 1, |_| "late"), Err(Refused::Late));
        p.submit(3, 2, |_| "new").unwrap();
        assert_eq!(wait(&mut p, 1), [(3, Outcome::Done("new"))]);
        assert_eq!(p.dropped, 1, "the running one came back and was not used");
    }
    #[test]
    fn a_panic_is_reported_and_the_pool_goes_on() {
        let mut p: Pool<u32> = Pool::new(1, 4);
        p.submit(0, 0, |_| panic!("no mesh")).unwrap();
        p.submit(1, 0, |_| 7).unwrap();
        assert_eq!(wait(&mut p, 2), [(0, Outcome::Crashed("no mesh".into())), (1, Outcome::Done(7))]);
    }
}
