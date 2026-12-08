use std::cell::UnsafeCell;
use std::hint::spin_loop;
use std::io;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::Instant;

use crate::CacheAligned;

pub struct Queue {
    head: CacheAligned<AtomicUsize>,
    tail: CacheAligned<AtomicUsize>,
    slots: Vec<UnsafeCell<u64>>,
    mask: usize,
}

// SAFETY: split выдаёт по одному Producer и Consumer. Доступ к ячейкам
// упорядочен release/acquire на tail при передаче и на head при переиспользовании.
unsafe impl Sync for Queue {}

pub struct Producer<'a> {
    queue: &'a Queue,
    tail: usize,
    cached_head: usize,
}

pub struct Consumer<'a> {
    queue: &'a Queue,
    head: usize,
    cached_tail: usize,
}

impl Queue {
    pub fn new(capacity: usize) -> io::Result<Self> {
        let capacity = capacity.checked_next_power_of_two().ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidInput, "слишком большая ёмкость")
        })?;
        let mut slots = Vec::new();
        slots
            .try_reserve_exact(capacity)
            .map_err(io::Error::other)?;
        slots.resize_with(capacity, || UnsafeCell::new(0));
        Ok(Self {
            head: CacheAligned(AtomicUsize::new(0)),
            tail: CacheAligned(AtomicUsize::new(0)),
            slots,
            mask: capacity - 1,
        })
    }

    pub fn capacity(&self) -> usize {
        self.slots.len()
    }

    pub fn split(&mut self) -> (Producer<'_>, Consumer<'_>) {
        let head = *self.head.0.get_mut();
        let tail = *self.tail.0.get_mut();
        (
            Producer {
                queue: self,
                tail,
                cached_head: head,
            },
            Consumer {
                queue: self,
                head,
                cached_tail: tail,
            },
        )
    }
}

impl Producer<'_> {
    #[inline]
    pub fn try_push(&mut self, value: u64) -> bool {
        let queue = self.queue;
        if self.tail.wrapping_sub(self.cached_head) == queue.capacity() {
            self.cached_head = queue.head.0.load(Ordering::Acquire);
            if self.tail.wrapping_sub(self.cached_head) == queue.capacity() {
                return false;
            }
        }

        let slot = &queue.slots[self.tail & queue.mask];
        // SAFETY: производитель один, а чтение предыдущего значения этой ячейки
        // завершилось до release-записи head, видимой через cached_head.
        unsafe { *slot.get() = value };
        self.tail = self.tail.wrapping_add(1);
        queue.tail.0.store(self.tail, Ordering::Release);
        true
    }
}

impl Consumer<'_> {
    #[inline]
    pub fn try_pop(&mut self) -> Option<u64> {
        let queue = self.queue;
        if self.head == self.cached_tail {
            self.cached_tail = queue.tail.0.load(Ordering::Acquire);
            if self.head == self.cached_tail {
                return None;
            }
        }

        let slot = &queue.slots[self.head & queue.mask];
        // SAFETY: запись числа предшествовала release-записи tail, видимой через
        // cached_tail. Производитель не переиспользует ячейку до обновления head.
        let value = unsafe { *slot.get() };
        self.head = self.head.wrapping_add(1);
        queue.head.0.store(self.head, Ordering::Release);
        Some(value)
    }
}

pub struct Transfer {
    pub popped: u64,
    pub sum: u128,
    pub ordered: bool,
    pub capacity: usize,
    pub seconds: f64,
}

pub fn transfer(capacity: usize, items: u64) -> io::Result<Transfer> {
    let mut queue = Queue::new(capacity)?;
    let capacity = queue.capacity();
    let (mut producer, mut consumer) = queue.split();
    let started = Instant::now();
    let (sum, ordered) = thread::scope(|scope| {
        let writer = thread::Builder::new().spawn_scoped(scope, move || {
            for value in 1..=items {
                while !producer.try_push(value) {
                    spin_loop();
                }
            }
        })?;

        let mut sum = 0;
        let mut ordered = true;
        for expected in 1..=items {
            let value = loop {
                if let Some(value) = consumer.try_pop() {
                    break value;
                }
                spin_loop();
            };
            sum += u128::from(value);
            ordered &= value == expected;
        }
        writer.join().expect("сбой потока производителя");
        Ok::<_, io::Error>((sum, ordered))
    })?;

    Ok(Transfer {
        popped: items,
        sum,
        ordered,
        capacity,
        seconds: started.elapsed().as_secs_f64().max(1e-9),
    })
}
