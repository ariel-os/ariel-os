#![expect(unsafe_code)]

use esp_hal::{
    peripherals::CPU_CTRL,
    system::{Cpu, CpuControl, Stack},
};

use super::{CoreId, ISR_STACKSIZE_CORE1, Multicore, StackLimits};
use crate::arch::{Arch as _, Cpu as ArchCpu, request_switch_on};

impl From<Cpu> for CoreId {
    fn from(value: Cpu) -> Self {
        match value {
            Cpu::ProCpu => CoreId(0),
            Cpu::AppCpu => CoreId(1),
        }
    }
}

fn esp_cpu(id: CoreId) -> Cpu {
    match id.0 {
        0 => Cpu::ProCpu,
        1 => Cpu::AppCpu,
        _ => unreachable!(),
    }
}

pub struct Chip;

impl Multicore for Chip {
    const CORES: u32 = 2;
    type Stack = Stack<ISR_STACKSIZE_CORE1>;

    fn core_id() -> CoreId {
        Cpu::current().into()
    }

    fn startup_other_cores(stack: &'static mut Self::Stack) {
        let start_threading = move || {
            ArchCpu::start_threading();
            // The requested context switch leaves this context; the core stops if it returns.
            loop {
                ArchCpu::wfi();
            }
        };

        // SAFETY: only the scheduler starts the second core, once.
        let mut cpu_ctrl = CpuControl::new(unsafe { CPU_CTRL::steal() });
        let guard = cpu_ctrl
            .start_app_core(stack, start_threading)
            .expect("the second core should not be running yet");

        // Dropping the guard would stop the other core.
        core::mem::forget(guard)
    }

    fn schedule_on_core(id: CoreId) {
        if !request_switch_on(esp_cpu(id)) {
            // If a scheduling attempt is already pending, there must have been multiple
            // changes in the runqueue at the same time.
            // Trigger the scheduler on the other core as well to make sure that both schedulers
            // have the most recent runqueue state.
            request_switch_on(esp_cpu(CoreId(id.0 ^ 1)));
        }
    }
}

impl<const SIZE: usize> StackLimits for Stack<SIZE> {
    fn limits(&self) -> (usize, usize) {
        let lowest = self.mem.as_ptr() as usize;
        let highest = lowest + self.len();
        (lowest, highest)
    }
}
