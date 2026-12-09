use crate::Thread;

/// Arch-specific implementations for the scheduler.
pub trait Arch {
    const DEFAULT_THREAD_DATA: Self::ThreadData;

    /// Stack size for the idle threads.
    #[cfg(feature = "idle-threads")]
    const IDLE_THREAD_STACK_SIZE: usize = 256;

    type ThreadData;

    /// Sets up the stack for newly created threads and returns the sp.
    ///
    /// After running this, the stack should look as if the thread was
    /// interrupted by an ISR.
    ///
    /// It sets up the stack so when the context is switched to this thread,
    /// it starts executing `func` with argument `arg`.
    /// Furthermore, it sets up the link-register with the [`crate::cleanup`] function that
    /// will be executed after the thread function returned.
    fn setup_stack(thread: &mut Thread, stack: &mut [u8], func: fn(), arg: Option<usize>);

    /// Trigger a context switch.
    fn schedule();

    /// Setup and initiate the first context switch.
    fn start_threading();

    /// Prompts the CPU to enter deep sleep until an interrupt occurs.
    #[allow(dead_code, reason = "used in scheduler implementation")]
    fn wfi();

    /// Mark thread `running`.
    #[cfg(feature = "infini-core")]
    fn set_running(_thread_id: crate::ThreadId) {}

    /// Mark thread `stopped`.
    #[cfg(feature = "infini-core")]
    fn set_stopped(_thread_id: crate::ThreadId) {}
}

cfg_select! {
    context = "cortex-m" => {
        mod cortex_m;
        pub use cortex_m::Cpu;
    }
    context = "riscv" => {
        mod riscv;
        pub use riscv::Cpu;
        #[cfg(feature = "multi-core")]
        pub(crate) use riscv::request_switch_on;
    }
    context = "xtensa" => {
        mod xtensa;
        pub use xtensa::Cpu;
        #[cfg(feature = "multi-core")]
        pub(crate) use xtensa::request_switch_on;
    }
    context = "native" => {
        mod native;
        pub use native::Cpu;
    }
    _ => {
        pub struct Cpu;
        impl Arch for Cpu {
            type ThreadData = ();
            const DEFAULT_THREAD_DATA: Self::ThreadData = ();

            fn setup_stack(_: &mut Thread, _: &mut [u8], _: fn(), _: Option<usize>) {
                unimplemented!()
            }
            fn start_threading() {
                unimplemented!()
            }
            fn schedule() {
                unimplemented!()
            }
            fn wfi() {
                unimplemented!()
            }
        }
    }
}

pub type ThreadData = <Cpu as Arch>::ThreadData;

pub fn schedule() {
    Cpu::schedule();
}
