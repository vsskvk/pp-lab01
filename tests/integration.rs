use pp_lab::{Order, counter, litmus, spsc};

#[test]
fn counter_matches_expected_for_both_algorithms_and_orders() {
    for threads in [0, 1, 2, 8, 16, 33] {
        for order in [Order::Relaxed, Order::SeqCst] {
            for cas in [false, true] {
                let total = counter::count_with_order(threads, 1000, order, cas).unwrap();
                assert_eq!(total, threads as u64 * 1000);
            }
        }
    }
    assert_eq!(counter::count::<counter::Relaxed>(8, 0, true).unwrap(), 0);
}

#[test]
fn litmus_counts_all_rounds_and_seqcst_forbids_two_zeroes() {
    for order in [Order::Relaxed, Order::SeqCst] {
        for iterations in [0, 1, 10_000] {
            let result = litmus::run(iterations, order).unwrap();
            assert_eq!(
                result.both_zero + result.r1_only + result.r2_only + result.both_one,
                iterations
            );
            if let Order::SeqCst = order {
                assert_eq!(result.both_zero, 0);
            }
        }
    }
}

#[test]
fn spsc_handles_empty_full_and_wraparound() {
    let mut queue = spsc::Queue::new(3).unwrap();
    assert_eq!(queue.capacity(), 4);
    let (mut producer, mut consumer) = queue.split();

    assert_eq!(consumer.try_pop(), None);
    for value in 1..=4 {
        assert!(producer.try_push(value));
    }
    assert!(!producer.try_push(5));
    assert_eq!(consumer.try_pop(), Some(1));
    assert!(producer.try_push(5));

    let (_, mut consumer) = queue.split();
    for value in 2..=5 {
        assert_eq!(consumer.try_pop(), Some(value));
    }
    assert_eq!(consumer.try_pop(), None);
}

#[test]
fn spsc_transfers_all_items_in_order() {
    for (requested, capacity, items) in [(1, 1, 10_000), (5, 8, 100_000), (0, 1, 0)] {
        let result = spsc::transfer(requested, items).unwrap();
        assert_eq!(result.capacity, capacity);
        assert_eq!(result.popped, items);
        let items = u128::from(items);
        assert_eq!(result.sum, items * (items + 1) / 2);
        assert!(result.ordered);
    }
}
