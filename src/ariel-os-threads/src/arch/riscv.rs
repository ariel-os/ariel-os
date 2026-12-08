// Task switching code inspired by upstream esp-hal https://github.com/esp-rs/esp-hal/blob/esp-hal-v1.3.0/esp-rtos/src/task/riscv.rs
// (Apache 2.0/MIT)

#![expect(unsafe_code)]

use esp_hal::{
    interrupt::__rtos_implementation::{request_context_switch, set_context_switch_handler},
    riscv,
    system::Cpu as EspCpu,
};
use portable_atomic::{AtomicBool, Ordering};

use crate::{Arch, SCHEDULER, Thread, cleanup};

const CONFIG_ISR_STACKSIZE: usize =
    ariel_os_utils::usize_from_env_or!("CONFIG_ISR_STACKSIZE", 2048, "ISR stack size (in bytes)");

/// Whether the context-switch handler has been registered with esp-hal.
static STARTED: AtomicBool = AtomicBool::new(false);

// Layout of the frame that the context-switch handler pushes onto the stack of the interrupted
// thread, in words.
const FRAME_RA: usize = 0;
const FRAME_A0: usize = 8;
const FRAME_MEPC: usize = 29;
const FRAME_WORDS: usize = 32;
const FRAME_SIZE: usize = FRAME_WORDS * size_of::<usize>();

const _: () = assert!(FRAME_SIZE.is_multiple_of(16));

pub struct Cpu;

#[derive(Debug, Default)]
pub struct ThreadData {
    /// Stack pointer of the thread, pointing at its saved frame.
    sp: usize,
}

impl Arch for Cpu {
    type ThreadData = ThreadData;
    const DEFAULT_THREAD_DATA: Self::ThreadData = ThreadData { sp: 0 };

    /// Stack size for the idle threads.
    /// On RISC-V (esp-hal), interrupts don't automatically change which stack they use,
    /// idle thread stack needs to be sized accordingly.
    #[cfg(feature = "idle-threads")]
    const IDLE_THREAD_STACK_SIZE: usize = CONFIG_ISR_STACKSIZE;

    fn schedule() {
        // Before `start_threading()`, the switch would have no handler. Threading start-up
        // requests a switch anyway.
        if STARTED.load(Ordering::Acquire) {
            request_context_switch(EspCpu::current());
        }
    }

    fn setup_stack(thread: &mut Thread, stack: &mut [u8], func: fn(), arg: Option<usize>) {
        let stack_start = stack.as_ptr() as usize;
        // 16 byte alignment.
        let stack_pos = (stack_start + stack.len()) & !0xF;
        let frame_pos = stack_pos - FRAME_SIZE;

        // SAFETY: `frame_pos..stack_pos` lies within `stack` and is word-aligned.
        let frame =
            unsafe { core::slice::from_raw_parts_mut(frame_pos as *mut usize, FRAME_WORDS) };
        frame.fill(0);
        frame[FRAME_RA] = cleanup as *const () as usize;
        frame[FRAME_A0] = arg.unwrap_or_default();
        frame[FRAME_MEPC] = func as usize;

        thread.data.sp = frame_pos;
        thread.stack_lowest = stack_start;
        thread.stack_highest = stack_pos;

        // Safety: This is the place to initialize stack painting.
        unsafe { thread.stack_paint_init(frame_pos) };
    }

    fn start_threading() {
        // SAFETY: `context_switch` follows the contract of the esp-hal context-switch handler:
        // it restores `t0` from `mscratch`, saves and restores every register it modifies, and
        // returns with `mret`. This is the only place registering the handler.
        unsafe { set_context_switch_handler(EspCpu::current(), context_switch) };
        STARTED.store(true, Ordering::Release);

        Self::schedule();
    }

    fn wfi() {
        riscv::asm::wfi();
    }
}

/// Context-switch handler, called by esp-hal at the lowest interrupt priority with interrupts
/// disabled and the interrupted `t0` in `mscratch`.
///
/// Pushes the context of the interrupted thread onto its stack, lets [`sched`] pick the next
/// thread, and pops the context of that thread from its stack.
///
/// `gp` is global and therefore neither saved nor restored.
#[unsafe(link_section = ".trap.rust")]
#[unsafe(naked)]
unsafe extern "C" fn context_switch() {
    core::arch::naked_asm!(
        "
        addi sp, sp, -{frame_size}

        sw ra, 0*4(sp)
        sw t1, 2*4(sp)
        csrr t1, mscratch
        sw t1, 1*4(sp)
        sw t2, 3*4(sp)
        sw t3, 4*4(sp)
        sw t4, 5*4(sp)
        sw t5, 6*4(sp)
        sw t6, 7*4(sp)
        sw a0, 8*4(sp)
        sw a1, 9*4(sp)
        sw a2, 10*4(sp)
        sw a3, 11*4(sp)
        sw a4, 12*4(sp)
        sw a5, 13*4(sp)
        sw a6, 14*4(sp)
        sw a7, 15*4(sp)
        sw s0, 16*4(sp)
        sw s1, 17*4(sp)
        sw s2, 18*4(sp)
        sw s3, 19*4(sp)
        sw s4, 20*4(sp)
        sw s5, 21*4(sp)
        sw s6, 22*4(sp)
        sw s7, 23*4(sp)
        sw s8, 24*4(sp)
        sw s9, 25*4(sp)
        sw s10, 26*4(sp)
        sw s11, 27*4(sp)
        sw tp, 28*4(sp)
        csrr t1, mepc
        sw t1, 29*4(sp)

        mv a0, sp
        call {sched}
        mv sp, a0

        lw t1, 29*4(sp)
        csrw mepc, t1

        lw ra, 0*4(sp)
        lw t0, 1*4(sp)
        lw t1, 2*4(sp)
        lw t2, 3*4(sp)
        lw t3, 4*4(sp)
        lw t4, 5*4(sp)
        lw t5, 6*4(sp)
        lw t6, 7*4(sp)
        lw a0, 8*4(sp)
        lw a1, 9*4(sp)
        lw a2, 10*4(sp)
        lw a3, 11*4(sp)
        lw a4, 12*4(sp)
        lw a5, 13*4(sp)
        lw a6, 14*4(sp)
        lw a7, 15*4(sp)
        lw s0, 16*4(sp)
        lw s1, 17*4(sp)
        lw s2, 18*4(sp)
        lw s3, 19*4(sp)
        lw s4, 20*4(sp)
        lw s5, 21*4(sp)
        lw s6, 22*4(sp)
        lw s7, 23*4(sp)
        lw s8, 24*4(sp)
        lw s9, 25*4(sp)
        lw s10, 26*4(sp)
        lw s11, 27*4(sp)
        lw tp, 28*4(sp)

        addi sp, sp, {frame_size}
        mret
        ",
        frame_size = const FRAME_SIZE,
        sched = sym sched,
    )
}

/// Probes the runqueue for the next thread and returns the stack pointer to switch to.
///
/// `sp` points at the frame of the interrupted context. It is only stored if a thread was
/// running and is switched away from.
///
/// # Panics
///
/// Panics when the scheduler returned no task to switch to, this means idle threads are not enabled.
#[esp_hal::ram]
extern "C" fn sched(sp: usize) -> usize {
    SCHEDULER.with_mut(|mut scheduler| {
        #[cfg(feature = "multi-core")]
        scheduler.add_current_thread_to_rq();

        let next_tid = scheduler.get_next_tid().expect(
            "idle threads should be enabled, the scheduler should always have a thread ready",
        );

        if let Some(current_tid_ref) = scheduler.current_tid_mut() {
            if next_tid == *current_tid_ref {
                return sp;
            }
            let current_tid = *current_tid_ref;
            *current_tid_ref = next_tid;
            scheduler.get_unchecked_mut(current_tid).data.sp = sp;
        } else {
            *scheduler.current_tid_mut() = Some(next_tid);
        }

        scheduler.get_unchecked_mut(next_tid).data.sp
    })
}
