use std::io;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;

use crate::Order;

pub enum Relaxed {}
pub enum SeqCst {}

pub trait MemoryOrder: sealed::Sealed {
    const ORDERING: Ordering;
}

mod sealed {
    pub trait Sealed {}
    impl Sealed for super::Relaxed {}
    impl Sealed for super::SeqCst {}
}

impl MemoryOrder for Relaxed {
    const ORDERING: Ordering = Ordering::Relaxed;
}

impl MemoryOrder for SeqCst {
    const ORDERING: Ordering = Ordering::SeqCst;
}

pub fn count<M: MemoryOrder>(threads: usize, increments: u64, cas: bool) -> io::Result<u64> {
    if threads == 0 || increments == 0 {
        return Ok(0);
    }

    let counter = AtomicU64::new(0);
    thread::scope(|scope| {
        let mut workers = Vec::new();
        for _ in 0..threads {
            let counter = &counter;
            let worker = thread::Builder::new().spawn_scoped(scope, move || {
                if cas {
                    increment_cas::<M>(counter, increments);
                } else {
                    for _ in 0..increments {
                        counter.fetch_add(1, M::ORDERING);
                    }
                }
            })?;
            workers.push(worker);
        }
        for worker in workers {
            worker.join().expect("сбой потока счётчика");
        }
        Ok::<(), io::Error>(())
    })?;
    Ok(counter.load(Ordering::Relaxed))
}

fn increment_cas<M: MemoryOrder>(counter: &AtomicU64, increments: u64) {
    let mut previous = counter.load(M::ORDERING);
    for _ in 0..increments {
        loop {
            let next = previous.wrapping_add(1);
            match counter.compare_exchange_weak(previous, next, M::ORDERING, M::ORDERING) {
                Ok(_) => {
                    previous = next;
                    break;
                }
                Err(actual) => previous = actual,
            }
        }
    }
}

pub fn count_with_order(
    threads: usize,
    increments: u64,
    order: Order,
    cas: bool,
) -> io::Result<u64> {
    match order {
        Order::Relaxed => count::<Relaxed>(threads, increments, cas),
        Order::SeqCst => count::<SeqCst>(threads, increments, cas),
    }
}
