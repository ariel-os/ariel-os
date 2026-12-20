use core::task::{RawWaker, RawWakerVTable, Waker};

use critical_section::CriticalSection;
use embassy_time::Duration;

use crate::{SCHEDULER, Scheduler, ThreadId, ThreadState, thread_flags::ThreadFlags};

use ariel_os_log::trace;

const THREAD_FLAG_TIMEOUT: ThreadFlags = 2; // TODO: find more appropriate value

fn wake_expired_thread(scheduler: &mut Scheduler, thread_id: ThreadId) {
    scheduler.threads[usize::from(thread_id)].deadline = None;
    if !scheduler.is_valid_tid(thread_id) {
        return;
    }
    scheduler.flag_set(thread_id, THREAD_FLAG_TIMEOUT);
    if scheduler.get_state(thread_id) != Some(ThreadState::Running) {
        scheduler.set_state(thread_id, ThreadState::Running);
    }
}

fn wake(ptr: *const ()) {
    #[expect(clippy::cast_possible_truncation)]
    let thread_id = ThreadId::new(ptr as usize as u8);
    SCHEDULER.with_mut(|mut scheduler| {
        if let Some(deadline) = scheduler.threads[usize::from(thread_id)].deadline {
            let now = embassy_time_driver::now();
            if now >= deadline {
                trace!(
                    "timer for {:?} expired, triggering thread (deadline={:?}, now={:?})",
                    thread_id, deadline, now
                );
                wake_expired_thread(&mut scheduler, thread_id);
            } else {
                trace!(
                    "timer for {:?} not due yet (deadline={:?}, now={:?})",
                    thread_id, deadline, now
                );
            }
        } else {
            trace!(
                "timer for {:?} now={:?} (no deadline set)",
                thread_id,
                embassy_time_driver::now()
            );
        }
    });
}

static VTABLE: RawWakerVTable = RawWakerVTable::new(
    // clone
    |ptr| RawWaker::new(ptr, &VTABLE),
    wake,
    wake,
    |_ptr| {},
);

fn schedule_thread_wakeup(thread_id: ThreadId, deadline: u64) {
    let raw_waker = RawWaker::new(usize::from(thread_id) as *const (), &VTABLE);
    let waker = unsafe { Waker::from_raw(raw_waker) };
    embassy_time_driver::schedule_wake(deadline, &waker);
}

/// Sets up the deadline timer.
/// Returns true if the deadline was in the future.
///
/// # Panics
/// - panics when not called from a thread
fn set_deadline(cs: CriticalSection<'_>, deadline: u64) -> bool {
    // The two `SCHEDULER.with_mut_cs()` calls are necessary because schedule_thread_wakeup() might
    // call `wake()` on the waker, which also accesses SCHEDULER.
    let thread_id = SCHEDULER.with_mut_cs(cs, |mut scheduler| {
        let thread = scheduler.current().expect("must be called from a thread");
        thread.deadline = Some(deadline);
        thread.flags &= !THREAD_FLAG_TIMEOUT;
        thread.tid
    });

    trace!("setting deadline for {:?} to {:?}", thread_id, deadline);
    schedule_thread_wakeup(thread_id, deadline);

    SCHEDULER.with_mut_cs(cs, |mut scheduler| {
        let thread = scheduler.current().expect("must be called from a thread");
        thread.deadline.is_some()
    })
}

/// Clears the current thread's deadline timer.
/// Returns true if the deadline had not been reached yet.
///
/// # Panics
/// - panics when not called from a thread
fn clear_deadline(cs: CriticalSection<'_>) -> bool {
    let (did_clear, thread_id) = SCHEDULER.with_mut_cs(cs, |mut scheduler| {
        let thread = scheduler.current().expect("must be called from a thread");
        let did_clear = thread.deadline.take().is_some();
        trace!(
            "clear_deadline() for {:?}: {} at {}",
            thread.tid,
            true,
            embassy_time_driver::now()
        );
        (did_clear, thread.tid)
    });
    if did_clear {
        schedule_thread_wakeup(thread_id, 0);
    }
    did_clear
}

/// Runs the given function with a deadline timer.
///
/// If the deadline is in the past the function will not be called.
/// If the deadline is reached before the function returns, the thread will be set to runnable
/// state, and `on_timeout()` will be called after the function returns.
///
/// Returns false if the deadline was reached, and `on_timeout()` was called.
///
/// # Safety
/// This will set the calling thread to `Runnable` after the timeout expires. Caller must ensure safety implications of that.
pub(crate) unsafe fn with_deadline(
    deadline: embassy_time::Instant,
    f: impl FnOnce(CriticalSection<'_>),
    on_timeout: impl FnOnce(CriticalSection<'_>) -> bool,
) -> bool {
    let deadline = deadline.as_ticks();
    critical_section::with(|cs| {
        if set_deadline(cs, deadline) {
            // The deadline was in the future, so we can run the function
            f(cs);
            trace!("with_deadline: cs at {}", embassy_time_driver::now());
            true
        } else {
            // The deadline was in the past, so we don't run the function
            trace!("with_deadline: deadline {} was in the past", deadline);
            false
        }
    }) && critical_section::with(|cs| {
        if clear_deadline(cs) {
            trace!("with_deadline: cleared deadline {}", deadline);
            false
        } else {
            trace!("with_deadline: timeout deadline {}", deadline);
            on_timeout(cs)
        }
    })
}

/// Runs a custom wait function with check function.
///
/// 1. Calls `check()`. If that returns true, early out returning `true`
/// 2. If `deadline` is in the past, return false
/// 3. If `deadline` is in the future, set the thread's deadline and call `wait()`.
/// 4. On return, if `deadline` has expired, call `on_timeout()`.
/// 5. Call `check()`, return its result.
///
/// # Safety
/// This will set the calling thread to `Runnable` after the timeout expires. Caller must ensure safety implications of that.
pub(crate) unsafe fn with_deadline_check(
    deadline: embassy_time::Instant,
    check: impl Fn(CriticalSection<'_>) -> bool,
    wait: impl FnOnce(CriticalSection<'_>),
    on_timeout: impl FnOnce(CriticalSection<'_>),
) -> bool {
    let deadline = deadline.as_ticks();
    let initial = critical_section::with(|cs| {
        if check(cs) {
            trace!(
                "with_deadline_check: initial check succeeded, early out for deadline={}",
                deadline
            );
            Some(true)
        } else if set_deadline(cs, deadline) {
            trace!(
                "with_deadline_check: initial check failed, calling wait() for deadline={}",
                deadline
            );
            wait(cs);
            None
        } else {
            trace!(
                "with_deadline_check: initial check failed, deadline in past, early out for deadline={}",
                deadline
            );
            Some(false)
        }
    });

    match initial {
        Some(val) => val,
        None => critical_section::with(|cs| {
            if clear_deadline(cs) {
                trace!(
                    "with_deadline_check: timeout was not hit for deadline={}",
                    deadline
                );
            } else {
                trace!(
                    "with_deadline_check: timeout was hit for deadline={}, calling on_timeout",
                    deadline
                );
                on_timeout(cs);
            }
            check(cs)
        }),
    }
}

/// Put the current thread to sleep for the given duration.
pub fn sleep(duration: Duration) {
    let deadline = embassy_time::Instant::now().saturating_add(duration);
    sleep_until(deadline);
}

/// Put the current thread to sleep until the given deadline.
pub fn sleep_until(deadline: embassy_time::Instant) {
    let deadline = deadline.as_ticks();
    let parked = critical_section::with(|cs: CriticalSection<'_>| {
        if set_deadline(cs, deadline) {
            crate::park();
            true
        } else {
            false
        }
    });
    if parked {
        critical_section::with(|cs| {
            clear_deadline(cs);
        });
    }
}

#[cfg(all(test, feature = "single-core"))]
mod tests {
    use super::*;
    use crate::RunqueueId;

    #[test]
    fn wake_expired_thread_skips_invalid_and_running_and_wakes_parked() {
        let mut scheduler = Scheduler::new();
        let invalid_tid = ThreadId::new(0);
        let running_tid = ThreadId::new(1);
        let parked_tid = ThreadId::new(2);
        let prio = RunqueueId::new(1);

        // Invalid thread with a stale deadline: deadline is cleared, but neither
        // flags nor state are modified and the thread is not added to the runqueue.
        {
            let invalid = scheduler.get_unchecked_mut(invalid_tid);
            invalid.tid = invalid_tid;
            invalid.prio = prio;
            invalid.state = ThreadState::Invalid;
            invalid.deadline = Some(42);
        }
        wake_expired_thread(&mut scheduler, invalid_tid);
        assert_eq!(scheduler.get_unchecked(invalid_tid).deadline, None);
        assert_eq!(scheduler.get_unchecked(invalid_tid).flags, 0);
        assert_eq!(scheduler.get_state(invalid_tid), None);
        assert_eq!(scheduler.runqueue.peek_head(prio), None);

        // Already-running thread: deadline is cleared and timeout flag is set,
        // without re-enqueuing or triggering `schedule()`.
        {
            let running = scheduler.get_unchecked_mut(running_tid);
            running.tid = running_tid;
            running.prio = prio;
            running.state = ThreadState::Running;
            running.deadline = Some(42);
        }
        scheduler.current_thread = Some(running_tid);
        wake_expired_thread(&mut scheduler, running_tid);
        assert_eq!(scheduler.get_unchecked(running_tid).deadline, None);
        assert_eq!(
            scheduler.get_unchecked(running_tid).flags & THREAD_FLAG_TIMEOUT,
            THREAD_FLAG_TIMEOUT
        );
        assert_eq!(scheduler.get_state(running_tid), Some(ThreadState::Running));
        assert_eq!(scheduler.runqueue.peek_head(prio), None);

        // Parked thread with equal priority: deadline is cleared, timeout flag
        // is set, state becomes `Running`, and the thread is enqueued.
        {
            let parked = scheduler.get_unchecked_mut(parked_tid);
            parked.tid = parked_tid;
            parked.prio = prio;
            parked.state = ThreadState::Parked;
            parked.deadline = Some(42);
        }
        wake_expired_thread(&mut scheduler, parked_tid);
        assert_eq!(scheduler.get_unchecked(parked_tid).deadline, None);
        assert_eq!(
            scheduler.get_unchecked(parked_tid).flags & THREAD_FLAG_TIMEOUT,
            THREAD_FLAG_TIMEOUT
        );
        assert_eq!(scheduler.get_state(parked_tid), Some(ThreadState::Running));
        assert_eq!(scheduler.runqueue.peek_head(prio), Some(parked_tid));
    }
}
