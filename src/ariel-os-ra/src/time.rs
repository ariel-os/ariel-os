//! `embassy-time-driver` implementation using `GPT32_0` at 1 MHz.

#![cfg_attr(all(context = "ra8p1", target_arch = "arm"), expect(unsafe_code))]

use core::{
    cell::RefCell,
    sync::atomic::{AtomicU32, Ordering},
    task::Waker,
};

use critical_section::{CriticalSection, Mutex};
use embassy_time_driver::Driver;
use embassy_time_queue_utils::Queue;

const GPT0_COMPARE_C_EVENT: u16 = 0x183;
const GPT0_OVERFLOW_EVENT: u16 = 0x187;
const IEL_OVERFLOW: usize = 0;
const IEL_ALARM: usize = 1;

struct GptTimeDriver {
    period: AtomicU32,
    queue: Mutex<RefCell<Queue>>,
}

impl GptTimeDriver {
    const fn new() -> Self {
        Self {
            period: AtomicU32::new(0),
            queue: Mutex::new(RefCell::new(Queue::new())),
        }
    }

    #[cfg(all(context = "ra8p1", target_arch = "arm"))]
    fn init() {
        use cortex_m::peripheral::NVIC;
        use ra_metapac::{
            GPT32_0, ICU, Interrupt, MSTP,
            gpt::vals::{Mode, Tpcs, Ud},
            icu::regs::Ielsr,
        };

        critical_section::with(|_| {
            // Un-gate GPT32_0 (PCLKD is 8 MHz on reset MOCO / 1).
            MSTP.mstpcre().modify(|w| w.set_mstpe31(false));

            // Stop counter and disable external count sources.
            GPT32_0.gtstp().write(|w| w.set_cstop(0, true));
            GPT32_0
                .gtupsr()
                .write_value(ra_metapac::gpt::regs::Gtupsr(0));
            GPT32_0
                .gtdnsr()
                .write_value(ra_metapac::gpt::regs::Gtdnsr(0));
            GPT32_0.gtber().write_value(ra_metapac::gpt::regs::Gtber(0));

            // 8 MHz / 8 = 1 MHz tick rate (matches `tick-hz-1_000_000`).
            GPT32_0.gtcr().write(|w| {
                w.set_md(Mode::SawWavePwm);
                w.set_tpcs(Tpcs::Div8);
            });

            // Latch UP count direction.
            GPT32_0.gtuddtyc().write(|w| {
                w.set_udf(true);
                w.set_ud(Ud::Up);
            });
            GPT32_0.gtuddtyc().write(|w| {
                w.set_udf(false);
                w.set_ud(Ud::Up);
            });

            GPT32_0.gtpr().write_value(u32::MAX);
            GPT32_0.gtcnt().write_value(0);
            GPT32_0.gtst().modify(|w| {
                w.set_tcfc(false);
                w.set_tcfpo(false);
            });

            // Route overflow interrupt to IEL0 and keep compare C (IEL1) disarmed.
            ICU.ielsr(IEL_OVERFLOW).write(|w| {
                w.set_iels(GPT0_OVERFLOW_EVENT);
                w.set_ir(false);
                w.set_dtce(false);
            });
            ICU.ielsr(IEL_ALARM).write_value(Ielsr(0));

            // SAFETY: `IEL0` and `IEL1` handlers are defined below and configured above.
            unsafe {
                NVIC::unpend(Interrupt::IEL0);
                NVIC::unpend(Interrupt::IEL1);
                NVIC::unmask(Interrupt::IEL0);
                NVIC::unmask(Interrupt::IEL1);
            }

            // Start GPT32_0 counting.
            GPT32_0.gtssr().write(|w| w.set_cstrt(true));
            GPT32_0.gtstr().write(|w| w.set_cstrt(0, true));
        });
    }

    #[cfg(not(all(context = "ra8p1", target_arch = "arm")))]
    fn init() {}

    fn now_cs(&self, _cs: CriticalSection<'_>) -> u64 {
        #[cfg(all(context = "ra8p1", target_arch = "arm"))]
        {
            use ra_metapac::GPT32_0;

            let mut period = u64::from(self.period.load(Ordering::Relaxed));
            let count = GPT32_0.gtcnt().read();
            if count < 0x8000_0000 && GPT32_0.gtst().read().tcfpo() {
                period += 1;
            }
            (period << 32) | u64::from(count)
        }

        #[cfg(not(all(context = "ra8p1", target_arch = "arm")))]
        {
            u64::from(self.period.load(Ordering::Relaxed)) << 32
        }
    }

    #[cfg(all(context = "ra8p1", target_arch = "arm"))]
    #[must_use]
    fn set_alarm(&self, cs: CriticalSection<'_>, timestamp: u64) -> bool {
        use cortex_m::peripheral::NVIC;
        use ra_metapac::{GPT32_0, ICU, Interrupt, icu::regs::Ielsr};

        let now = self.now_cs(cs);
        if timestamp <= now {
            ICU.ielsr(IEL_ALARM).write_value(Ielsr(0));
            return false;
        }

        let diff = timestamp - now;
        if diff >= 0x8000_0000 {
            // Far enough in the future that a 32-bit compare value could appear behind `gtcnt`;
            // `on_overflow` will re-evaluate as periods advance.
            ICU.ielsr(IEL_ALARM).write_value(Ielsr(0));
            return true;
        }

        ICU.ielsr(IEL_ALARM).write_value(Ielsr(0));
        GPT32_0
            .gtccrc()
            .write_value((timestamp & 0xFFFF_FFFF) as u32);
        GPT32_0.gtst().modify(|w| w.set_tcfc(false));
        ICU.ielsr(IEL_ALARM).write(|w| {
            w.set_iels(GPT0_COMPARE_C_EVENT);
            w.set_ir(false);
            w.set_dtce(false);
        });
        if self.now_cs(cs) >= timestamp {
            // Disarm and unpend if `timestamp` elapsed while programming registers.
            ICU.ielsr(IEL_ALARM).write_value(Ielsr(0));
            GPT32_0.gtst().modify(|w| w.set_tcfc(false));
            NVIC::unpend(Interrupt::IEL1);
            return false;
        }
        true
    }

    #[cfg(not(all(context = "ra8p1", target_arch = "arm")))]
    #[must_use]
    fn set_alarm(&self, _cs: CriticalSection<'_>, _timestamp: u64) -> bool {
        true
    }

    #[cfg(all(context = "ra8p1", target_arch = "arm"))]
    fn process_alarms(&self, cs: CriticalSection<'_>) {
        let mut next = self
            .queue
            .borrow(cs)
            .borrow_mut()
            .next_expiration(self.now_cs(cs));
        while !self.set_alarm(cs, next) {
            next = self
                .queue
                .borrow(cs)
                .borrow_mut()
                .next_expiration(self.now_cs(cs));
        }
    }

    #[cfg(all(context = "ra8p1", target_arch = "arm"))]
    fn on_overflow(&self) {
        use ra_metapac::{GPT32_0, ICU};

        critical_section::with(|cs| {
            GPT32_0.gtst().modify(|w| w.set_tcfpo(false));
            ICU.ielsr(IEL_OVERFLOW).modify(|w| w.set_ir(false));
            let _ = ICU.ielsr(IEL_OVERFLOW).read();

            self.period.fetch_add(1, Ordering::Relaxed);
            self.process_alarms(cs);
        });
    }

    #[cfg(all(context = "ra8p1", target_arch = "arm"))]
    fn on_alarm(&self) {
        use ra_metapac::{GPT32_0, ICU};

        critical_section::with(|cs| {
            GPT32_0.gtst().modify(|w| w.set_tcfc(false));
            ICU.ielsr(IEL_ALARM).modify(|w| w.set_ir(false));
            let _ = ICU.ielsr(IEL_ALARM).read();

            self.process_alarms(cs);
        });
    }
}

impl Driver for GptTimeDriver {
    fn now(&self) -> u64 {
        critical_section::with(|cs| self.now_cs(cs))
    }

    fn schedule_wake(&self, at: u64, waker: &Waker) {
        critical_section::with(|cs| {
            let mut queue = self.queue.borrow(cs).borrow_mut();
            if queue.schedule_wake(at, waker) {
                let mut next = queue.next_expiration(self.now_cs(cs));
                while !self.set_alarm(cs, next) {
                    next = queue.next_expiration(self.now_cs(cs));
                }
            }
        });
    }
}

embassy_time_driver::time_driver_impl!(static DRIVER: GptTimeDriver = GptTimeDriver::new());

pub(crate) fn init() {
    GptTimeDriver::init();
}

#[cfg(all(context = "ra8p1", target_arch = "arm"))]
mod irqs {
    use ra_metapac::Interrupt as interrupt;

    #[ra_metapac::interrupt]
    fn IEL0() {
        super::DRIVER.on_overflow();
    }

    #[ra_metapac::interrupt]
    fn IEL1() {
        super::DRIVER.on_alarm();
    }
}
