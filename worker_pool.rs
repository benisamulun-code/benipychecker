use std::future::Future;
use std::sync::Arc;

use futures::future::BoxFuture;
use futures::FutureExt;
use tokio::sync::{mpsc, Semaphore};
use tokio::task::JoinHandle;

/// A simple, reusable async worker pool for running arbitrary async jobs with bounded concurrency.
///
/// - Jobs are user-provided futures (`Send + 'static`).
/// - Backpressure is applied via a bounded MPSC queue.
/// - Graceful shutdown: drop the sender and `join().await` to wait workers to finish.
pub struct WorkerPool {
    tx: mpsc::Sender<BoxFuture<'static, ()>>,
    handles: Vec<JoinHandle<()>>,
}

/// Default concurrency for helper APIs when caller doesn't specify explicit limit.
pub const DEFAULT_WORKERS: usize = 24;

impl WorkerPool {
    /// Create a worker pool with `concurrency` workers and a bounded queue with `queue` capacity.
    pub fn new(concurrency: usize, queue: usize) -> Self {
        let (tx, rx) = mpsc::channel::<BoxFuture<'static, ()>>(queue.max(1));
        let mut handles = Vec::with_capacity(concurrency.max(1));

        // mpsc::Receiver is not Clone, so share it behind a Mutex.
        let shared_rx = Arc::new(tokio::sync::Mutex::new(rx));
        for _ in 0..concurrency.max(1) {
            let rx = shared_rx.clone();
            let handle = tokio::spawn(async move {
                loop {
                    let job_opt = {
                        let mut guard = rx.lock().await;
                        guard.recv().await
                    };
                    match job_opt {
                        Some(job) => job.await,
                        None => break,
                    }
                }
            });
            handles.push(handle);
        }

        Self { tx, handles }
    }

    /// Submit an async job (future) to the pool. Applies backpressure if queue is full.
    pub async fn submit<F>(&self, fut: F)
    where
        F: Future<Output = ()> + Send + 'static,
    {
        // If receiver is closed, this returns Err — ignore, caller may decide to handle it.
        let _ = self.tx.send(fut.boxed()).await;
    }

    /// Try to submit without awaiting (drops if queue is full/closed).
    pub fn try_submit<F>(&self, fut: F)
    where
        F: Future<Output = ()> + Send + 'static,
    {
        let _ = self.tx.try_send(fut.boxed());
    }

    /// Close the queue and wait for all workers to finish outstanding jobs.
    pub async fn join(self) {
        drop(self.tx);
        for h in self.handles {
            let _ = h.await;
        }
    }
}

/// A helper to run a collection with bounded concurrency, without creating a pool explicitly.
/// Each item is processed by `op`, up to `limit` items in-flight.
pub async fn for_each_concurrent<I, F, Fut>(iter: I, limit: usize, op: F)
where
    I: IntoIterator,
    I::Item: Send + 'static,
    F: Fn(I::Item) -> Fut + Send + Sync + 'static,
    Fut: Future<Output = ()> + Send + 'static,
{
    let semaphore = Arc::new(Semaphore::new(limit.max(1)));
    let op = Arc::new(op);
    let mut handles: Vec<JoinHandle<()>> = Vec::new();

    for item in iter.into_iter() {
        let sem = semaphore.clone();
        let op_ref = op.clone();
        let permit_fut = sem.acquire_owned();
        let fut = async move {
            let _permit = permit_fut.await.expect("semaphore closed");
            (op_ref)(item).await;
        };
        handles.push(tokio::spawn(fut));
    }

    for h in handles {
        let _ = h.await;
    }
}

/// Same as `for_each_concurrent`, but uses `DEFAULT_WORKERS`.
pub async fn for_each_concurrent_default<I, F, Fut>(iter: I, op: F)
where
    I: IntoIterator,
    I::Item: Send + 'static,
    F: Fn(I::Item) -> Fut + Send + Sync + 'static,
    Fut: Future<Output = ()> + Send + 'static,
{
    for_each_concurrent(iter, DEFAULT_WORKERS, op).await
}
