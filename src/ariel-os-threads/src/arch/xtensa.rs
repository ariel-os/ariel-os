// Context switching inspired by upstream esp-hal https://github.com/esp-rs/esp-hal/blob/esp-hal-v1.3.0/esp-rtos/src/task/xtensa.rs
// (Apache 2.0/MIT)

#![expect(unsafe_code)]

use esp_hal::{
    interrupt::__rtos_implementation::{
        request_context_switch, set_context_switch_handler, set_context_switch_stack,
    },
    system::Cpu as EspCpu,
    trapframe::TrapFrame,
};
use portable_atomic::{AtomicBool, Ordering};

use crate::{Arch, SCHEDULER, cleanup};

const CONTEXT_SWITCH_STACKSIZE: usize = ariel_os_utils::usize_from_env_or!(
    "CONFIG_CONTEXT_SWITCH_STACKSIZE",
    1536,
    "context switch stack size (in bytes)"
);

const _: () = assert!(CONTEXT_SWITCH_STACKSIZE.is_multiple_of(16));

/// The stack the scheduler runs on. Its top 256 bytes hold the next context.
#[repr(C, align(16))]
struct SwitchStack([u8; CONTEXT_SWITCH_STACKSIZE]);

static mut SWITCH_STACK: SwitchStack = SwitchStack([0; CONTEXT_SWITCH_STACKSIZE]);

/// Whether the context-switch handler has been registered with esp-hal.
static STARTED: AtomicBool = AtomicBool::new(false);

// Exception mode. Restoring a context restores an exception context, so threads need this set.
const PS_EXCM: u32 = 1 << 4;
// User mode. Threads must run with this set, because the interrupt handlers do, too.
const PS_UM: u32 = 1 << 5;
// Windowed mode.
const PS_WOE: u32 = 1 << 18;
// CALLINC field value for the `call4` instruction.
const PS_CALLINC_CALL4: u32 = 1 << 16;

pub struct Cpu;

impl Arch for Cpu {
    type ThreadData = TrapFrame;
    const DEFAULT_THREAD_DATA: Self::ThreadData = TrapFrame::new();
    /// Stack size for the idle threads.
    #[cfg(feature = "idle-threads")]
    const IDLE_THREAD_STACK_SIZE: usize = 2048;

    fn schedule() {
        // Before `start_threading()`, the switch would have no handler. Threading start-up
        // requests a switch anyway.
        if STARTED.load(Ordering::Acquire) {
            request_context_switch(EspCpu::current());
        }
    }

    fn setup_stack(
        thread: &mut crate::thread::Thread,
        stack: &mut [u8],
        func: fn(),
        arg: Option<usize>,
    ) {
        let stack_start = stack.as_ptr() as usize;
        let task_stack_ptr = stack_start + stack.len();
        // 16 byte alignment.
        let stack_pos = task_stack_ptr - (task_stack_ptr % 0x10);
        // The windowed ABI spills the registers of the caller below its stack pointer.
        let base_save_area = stack_pos - 16;

        // SAFETY: the base save area lies within `stack` and is word-aligned.
        unsafe {
            core::slice::from_raw_parts_mut(base_save_area as *mut u32, 4).copy_from_slice(&[
                0,
                stack_pos as u32,
                0,
                0,
            ]);
        }

        thread.data.A1 = stack_pos as u32;
        thread.data.A6 = arg.unwrap_or_default() as u32;
        // Usually A0 holds the return address.
        // However, xtensa features so-called Windowed registers, which allow
        // to shift the used registers when calling procedure.
        // Threads start as if they had been entered with `call4`, which shifts the window by 4.
        thread.data.A4 = cleanup as *const () as u32;
        thread.data.PC = func as u32;
        thread.data.PS = PS_EXCM | PS_UM | PS_WOE | PS_CALLINC_CALL4;

        thread.stack_lowest = stack_start;
        thread.stack_highest = stack_pos;

        // Safety: This is the place to initialize stack painting.
        unsafe { thread.stack_paint_init(base_save_area) };
    }

    fn start_threading() {
        let core = EspCpu::current();
        // SAFETY: the switch stack is only used by the context switch of this core, and its
        // end is aligned to 16 bytes. `context_switch` returns a context the CPU can run. This is
        // the only place registering the handler.
        unsafe {
            set_context_switch_stack(core, &raw mut SWITCH_STACK.0);
            set_context_switch_handler(core, context_switch);
        }
        STARTED.store(true, Ordering::Release);

        Self::schedule();
    }

    fn wfi() {
        unsafe { core::arch::asm!("waiti 0") };
    }
}

/// Probes the runqueue for the next thread and switches context if needed.
///
/// Called by esp-hal on the switch stack, at the exit of the level 1 interrupt. `saved` is the
/// context of the interrupted code, `next` is free space at the top of the switch stack.
/// Returns the context to restore: `saved`, or `next` holding the context of another thread.
///
/// # Panics
///
/// Panics when the scheduler returned no task to switch to, this means idle threads are not enabled.
#[esp_hal::ram]
extern "C" fn context_switch(saved: *mut TrapFrame, next: *mut TrapFrame) -> *mut TrapFrame {
    SCHEDULER.with_mut(|mut scheduler| {
        #[cfg(feature = "multi-core")]
        scheduler.add_current_thread_to_rq();

        let next_tid = scheduler.get_next_tid().expect(
            "idle threads should be enabled, the scheduler should always have a thread ready",
        );

        if let Some(current_tid) = scheduler.current_tid() {
            if next_tid == current_tid {
                return saved;
            }
            // SAFETY: esp-hal passes a valid context of the interrupted code.
            scheduler.get_unchecked_mut(current_tid).data = unsafe { *saved };
        }
        *scheduler.current_tid_mut() = Some(next_tid);

        // SAFETY: esp-hal passes free space for one context at the top of the switch stack.
        unsafe { *next = scheduler.get_unchecked_mut(next_tid).data };
        next
    })
}
