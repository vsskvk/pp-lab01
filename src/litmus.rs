use std::hint::spin_loop;
use std::io;
use std::sync::atomic::{AtomicU8, Ordering};
use std::thread;

use crate::counter::{MemoryOrder, Relaxed, SeqCst};
use crate::{CacheAligned, Order};

const START: u8 = 1;
const DONE: u8 = 2;
const STOP: u8 = 4;

#[derive(Default)]
pub struct Outcomes {
    pub both_zero: u64,
    pub r1_only: u64,
    pub r2_only: u64,
    pub both_one: u64,
}

pub fn run(iterations: u64, order: Order) -> io::Result<Outcomes> {
    match order {
        Order::Relaxed => run_with_order::<Relaxed>(iterations),
        Order::SeqCst => run_with_order::<SeqCst>(iterations),
    }
}

fn run_with_order<M: MemoryOrder>(iterations: u64) -> io::Result<Outcomes> {
    let mut outcomes = Outcomes::default();
    if iterations == 0 {
        return Ok(outcomes);
    }

    let x = CacheAligned(AtomicU8::new(0));
    let y = CacheAligned(AtomicU8::new(0));
    let first = CacheAligned(AtomicU8::new(0));
    let second = CacheAligned(AtomicU8::new(0));

    thread::scope(|scope| {
        let first_worker = thread::Builder::new().spawn_scoped(scope, || {
            worker::<M>(iterations, &first.0, &x.0, &y.0, 0x9e37_79b9_7f4a_7c15);
        })?;
        let second_worker = thread::Builder::new().spawn_scoped(scope, || {
            worker::<M>(iterations, &second.0, &y.0, &x.0, 0xc2b2_ae3d_27d4_eb4f);
        });
        let second_worker = match second_worker {
            Ok(worker) => worker,
            Err(error) => {
                first.0.store(STOP, Ordering::Release);
                first_worker.join().expect("сбой первого потока litmus");
                return Err(error);
            }
        };

        for _ in 0..iterations {
            x.0.store(0, Ordering::Relaxed);
            y.0.store(0, Ordering::Relaxed);
            first.0.store(START, Ordering::Release);
            second.0.store(START, Ordering::Release);

            match (read_result(&first.0), read_result(&second.0)) {
                (0, 0) => outcomes.both_zero += 1,
                (1, 0) => outcomes.r1_only += 1,
                (0, 1) => outcomes.r2_only += 1,
                (1, 1) => outcomes.both_one += 1,
                _ => unreachable!(),
            }
        }
        first_worker.join().expect("сбой первого потока litmus");
        second_worker.join().expect("сбой второго потока litmus");
        Ok(outcomes)
    })
}

fn worker<M: MemoryOrder>(
    iterations: u64,
    flag: &AtomicU8,
    own: &AtomicU8,
    other: &AtomicU8,
    mut random: u64,
) {
    for _ in 0..iterations {
        loop {
            match flag.load(Ordering::Acquire) {
                START => break,
                STOP => return,
                _ => spin_loop(),
            }
        }

        // Вероятность выхода на каждой итерации около 1/16.
        loop {
            random ^= random << 13;
            random ^= random >> 7;
            random ^= random << 17;
            if random & 15 == 0 {
                break;
            }
            spin_loop();
        }

        own.store(1, M::ORDERING);
        let result = other.load(M::ORDERING);
        flag.store(DONE + result, Ordering::Release);
    }
}

fn read_result(flag: &AtomicU8) -> u8 {
    loop {
        let state = flag.load(Ordering::Acquire);
        if state >= DONE {
            return state - DONE;
        }
        spin_loop();
    }
}
