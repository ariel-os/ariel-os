//! Provides a thread runqueue.

#![cfg_attr(not(any(test, context = "native")), no_std)]
#![deny(missing_docs)]
#![expect(clippy::cast_possible_truncation)]

mod runqueue;
pub use runqueue::{RunQueue, RunqueueId, ThreadId};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_rq_basic() {
        let mut runqueue: RunQueue<8, 32> = RunQueue::new();

        runqueue.add(ThreadId::new(0), RunqueueId::new(0));
        runqueue.add(ThreadId::new(1), RunqueueId::new(0));
        runqueue.add(ThreadId::new(2), RunqueueId::new(0));

        assert_eq!(runqueue.get_next(), Some(ThreadId::new(0)));

        runqueue.advance(RunqueueId::new(0));

        assert_eq!(runqueue.get_next(), Some(ThreadId::new(1)));
        runqueue.advance(RunqueueId::new(0));

        assert_eq!(runqueue.get_next(), Some(ThreadId::new(2)));
        assert_eq!(runqueue.get_next(), Some(ThreadId::new(2)));

        runqueue.advance(RunqueueId::new(0));
        assert_eq!(runqueue.get_next(), Some(ThreadId::new(0)));

        runqueue.advance(RunqueueId::new(0));
        assert_eq!(runqueue.get_next(), Some(ThreadId::new(1)));

        runqueue.advance(RunqueueId::new(0));
        assert_eq!(runqueue.get_next(), Some(ThreadId::new(2)));
    }

    #[test]
    fn test_rq_all32() {
        let mut runqueue: RunQueue<8, 32> = RunQueue::new();

        for i in 0..=31 {
            runqueue.add(ThreadId::new(i), RunqueueId::new(0));
        }

        for i in 0..=31 {
            assert_eq!(runqueue.get_next(), Some(ThreadId::new(i)));
            runqueue.advance(RunqueueId::new(0));
        }

        for i in 0..=31 {
            assert_eq!(runqueue.get_next(), Some(ThreadId::new(i)));
            runqueue.advance(RunqueueId::new(0));
        }
    }

    #[test]
    fn test_rq_basic_twoprio() {
        let mut runqueue: RunQueue<8, 32> = RunQueue::new();

        runqueue.add(ThreadId::new(0), RunqueueId::new(0));
        runqueue.add(ThreadId::new(1), RunqueueId::new(0));
        runqueue.add(ThreadId::new(3), RunqueueId::new(0));

        runqueue.add(ThreadId::new(2), RunqueueId::new(1));
        runqueue.add(ThreadId::new(4), RunqueueId::new(1));

        assert_eq!(runqueue.get_next(), Some(ThreadId::new(2)));
        runqueue.pop_head(ThreadId::new(2), RunqueueId::new(1));
        assert_eq!(runqueue.get_next(), Some(ThreadId::new(4)));
        runqueue.pop_head(ThreadId::new(4), RunqueueId::new(1));
        assert_eq!(runqueue.get_next(), Some(ThreadId::new(0)));
        runqueue.pop_head(ThreadId::new(0), RunqueueId::new(0));
        assert_eq!(runqueue.get_next(), Some(ThreadId::new(1)));
        runqueue.pop_head(ThreadId::new(1), RunqueueId::new(0));
        assert_eq!(runqueue.get_next(), Some(ThreadId::new(3)));
        runqueue.pop_head(ThreadId::new(3), RunqueueId::new(0));
        assert_eq!(runqueue.get_next(), None);
    }
    #[test]
    fn test_push_twice() {
        let mut runqueue: RunQueue<8, 32> = RunQueue::new();

        runqueue.add(ThreadId::new(0), RunqueueId::new(0));
        runqueue.add(ThreadId::new(1), RunqueueId::new(0));

        assert_eq!(runqueue.get_next(), Some(ThreadId::new(0)));
        runqueue.pop_head(ThreadId::new(0), RunqueueId::new(0));
        assert_eq!(runqueue.get_next(), Some(ThreadId::new(1)));

        runqueue.add(ThreadId::new(0), RunqueueId::new(0));

        assert_eq!(runqueue.get_next(), Some(ThreadId::new(1)));

        runqueue.advance(RunqueueId::new(0));
        assert_eq!(runqueue.get_next(), Some(ThreadId::new(0)));
    }

    #[test]
    fn test_rq_del() {
        let mut runqueue: RunQueue<8, 32> = RunQueue::new();

        runqueue.add(ThreadId::new(0), RunqueueId::new(1));
        runqueue.add(ThreadId::new(1), RunqueueId::new(1));
        runqueue.add(ThreadId::new(2), RunqueueId::new(0));

        assert_eq!(runqueue.get_next(), Some(ThreadId::new(0)));

        // Delete thread that isn't head.
        runqueue.del(ThreadId::new(1));
        assert_eq!(runqueue.get_next(), Some(ThreadId::new(0)));

        // Delete head.
        runqueue.del(ThreadId::new(0));
        assert_eq!(runqueue.get_next(), Some(ThreadId::new(2)));

        // Delete invalid thread.
        runqueue.del(ThreadId::new(3));
        assert_eq!(runqueue.get_next(), Some(ThreadId::new(2)));

        // Delete last thread in runqueue.
        runqueue.del(ThreadId::new(2));
        assert_eq!(runqueue.get_next(), None);
    }

    #[test]
    fn iter() {
        let mut runqueue: RunQueue<8, 32> = RunQueue::new();

        runqueue.add(ThreadId::new(0), RunqueueId::new(0));
        runqueue.add(ThreadId::new(1), RunqueueId::new(2));
        runqueue.add(ThreadId::new(2), RunqueueId::new(2));
        runqueue.add(ThreadId::new(3), RunqueueId::new(3));

        let (head, rq) = runqueue.get_next_with_rq().unwrap();
        assert_eq!(head, ThreadId::new(3));
        assert_eq!(rq, RunqueueId::new(3));
        let mut iter = runqueue.iter_from(head, rq);

        assert_eq!(iter.next(), Some(ThreadId::new(1)));
        assert_eq!(iter.next(), Some(ThreadId::new(2)));
        assert_eq!(iter.next(), Some(ThreadId::new(0)));

        assert!(iter.next().is_none());
        assert!(iter.next().is_none());

        let mut iter2 = runqueue.iter_from(ThreadId::new(1), RunqueueId::new(2));
        assert_eq!(iter2.next(), Some(ThreadId::new(2)));
        assert_eq!(iter2.next(), Some(ThreadId::new(0)));
        assert!(iter2.next().is_none());
    }

    #[test]
    fn filter() {
        let mut runqueue: RunQueue<8, 32> = RunQueue::new();

        runqueue.add(ThreadId::new(0), RunqueueId::new(0));
        runqueue.add(ThreadId::new(1), RunqueueId::new(2));
        runqueue.add(ThreadId::new(2), RunqueueId::new(2));
        runqueue.add(ThreadId::new(3), RunqueueId::new(3));

        assert_eq!(runqueue.get_next_filter(|_| true), Some(ThreadId::new(3)));
        assert_eq!(runqueue.get_next_filter(|_| false), None);
        assert_eq!(
            runqueue.get_next_filter(|t| *t == ThreadId::new(0)),
            Some(ThreadId::new(0))
        );
        assert_eq!(
            runqueue.get_next_filter(|t| *t != ThreadId::new(0)),
            Some(ThreadId::new(3))
        );
        assert_eq!(
            runqueue.get_next_filter(|t| usize::from(*t) % 2 == 0),
            Some(ThreadId::new(2))
        );
        assert_eq!(
            runqueue.get_next_filter(|t| usize::from(*t) < 2),
            Some(ThreadId::new(1))
        );
    }

    #[test]
    fn iter_from_max_priority() {
        const N_QUEUES: usize = usize::BITS as usize;
        let max_rq = RunqueueId::new(u8::try_from(usize::BITS - 1).unwrap());
        let mut runqueue: RunQueue<N_QUEUES, 32> = RunQueue::new();

        runqueue.add(ThreadId::new(0), RunqueueId::new(0));
        runqueue.add(ThreadId::new(1), max_rq);
        runqueue.add(ThreadId::new(2), max_rq);

        let (head, rq) = runqueue.get_next_with_rq().unwrap();
        assert_eq!(head, ThreadId::new(1));
        assert_eq!(rq, max_rq);

        let mut iter = runqueue.iter_from(head, rq);
        assert_eq!(iter.next(), Some(ThreadId::new(2)));
        assert_eq!(iter.next(), Some(ThreadId::new(0)));
        assert_eq!(iter.next(), None);

        assert_eq!(
            runqueue.get_next_filter(|t| *t == ThreadId::new(0)),
            Some(ThreadId::new(0))
        );

        // Iterating from a lower priority must still exclude higher-priority queues.
        let mut low_iter = runqueue.iter_from(ThreadId::new(0), RunqueueId::new(0));
        assert_eq!(low_iter.next(), None);
    }

    #[test]
    fn add_already_queued_does_not_corrupt_bitcache() {
        let mut runqueue: RunQueue<8, 32> = RunQueue::new();

        runqueue.add(ThreadId::new(0), RunqueueId::new(0));
        // Thread 0 is already in queue 0, so adding it to queue 2 must be a no-op.
        runqueue.add(ThreadId::new(0), RunqueueId::new(2));

        assert!(!runqueue.is_empty(RunqueueId::new(0)));
        assert!(runqueue.is_empty(RunqueueId::new(2)));
        assert_eq!(
            runqueue.get_next_with_rq(),
            Some((ThreadId::new(0), RunqueueId::new(0)))
        );
        assert_eq!(runqueue.pop_next(), Some(ThreadId::new(0)));
        assert_eq!(runqueue.get_next(), None);
    }
}
