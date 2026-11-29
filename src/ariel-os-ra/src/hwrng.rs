//! Hardware RNG seeding for Renesas RA8P1.
//!
//! On RA8P1, the certified TRNG resides inside the RSIP-E50D security engine,
//! which does not expose a documented raw-register interface without Renesas FSP.
//! To seed `ariel-os-random` without FSP, this mixes the 128-bit hardware
//! unique ID (`INFO.uidr`) with clock-jitter entropy sampled across the
//! independent `MOCO` (`GPT32_0`) and `LOCO` (`AGT0`) oscillators.

use rand_core::RngCore;

struct RaEntropyRng {
    state: [u32; 4],
    counter: u32,
}

impl RaEntropyRng {
    fn new() -> Self {
        let mut state = [
            0x9E37_79B9u32,
            0x85EB_CA6Bu32,
            0xC2B2_AE35u32,
            0x27D4_EB2Fu32,
        ];

        #[cfg(all(context = "ra8p1", target_arch = "arm"))]
        {
            for (i, slot) in state.iter_mut().enumerate() {
                *slot ^= ra_metapac::INFO.uidr(i).read();
            }

            Self::enable_agt0_loco();
            for round in 0..32u32 {
                let sample = Self::sample_jitter();
                if let Some(slot) = state.get_mut((round as usize) & 3) {
                    *slot = Self::mix32(*slot ^ sample ^ round);
                }
            }
            Self::stop_agt0();
        }

        Self { state, counter: 0 }
    }

    #[inline]
    fn mix32(mut x: u32) -> u32 {
        x ^= x >> 16;
        x = x.wrapping_mul(0x7FEB_352D);
        x ^= x >> 15;
        x = x.wrapping_mul(0x846C_A68B);
        x ^ (x >> 16)
    }

    #[cfg(all(context = "ra8p1", target_arch = "arm"))]
    fn enable_agt0_loco() {
        use ra_metapac::{
            AGT0, MSTP, SYSTEM,
            agt::vals::{Cks, Tck, Tmod},
            system::vals::{Prc0, Prc1, Prkey},
        };

        critical_section::with(|_| {
            let prcr = SYSTEM.prcr_s();
            prcr.write(|w| {
                w.set_prkey(Prkey::ProtectKey);
                w.set_prc0(Prc0::NotProtected);
                w.set_prc1(Prc1::NotProtected);
            });
            // Ensure LOCO (32.768 kHz RC oscillator) is running.
            SYSTEM.lococr().write(|w| w.set_lcstp(false));
            prcr.write(|w| {
                w.set_prkey(Prkey::ProtectKey);
                w.set_prc0(Prc0::Protected);
                w.set_prc1(Prc1::Protected);
            });

            // Un-gate AGT0.
            MSTP.mstpcrd().modify(|w| w.set_mstpd5(false));
        });

        // Stop AGT0 cleanly before reconfiguring.
        AGT0.agtcr().write(|w| w.set_tstart(false));
        for _ in 0..10_000u32 {
            if !AGT0.agtcr().read().tcstf() {
                break;
            }
            core::hint::spin_loop();
        }

        AGT0.agtmr1().write(|w| {
            w.set_tmod(Tmod::Timer);
            w.set_tck(Tck::Agtlclk);
        });
        AGT0.agtmr2().write(|w| w.set_cks(Cks::Div1));
        AGT0.agt().write_value(u16::MAX);
        AGT0.agtcr().write(|w| w.set_tstart(true));
    }

    #[cfg(all(context = "ra8p1", target_arch = "arm"))]
    fn sample_jitter() -> u32 {
        use ra_metapac::{AGT0, GPT32_0};

        let start_agt = AGT0.agt().read();
        let mut acc = u32::from(start_agt);
        let mut spins = 0u32;
        while AGT0.agt().read() == start_agt && spins < 50_000 {
            spins += 1;
            acc = acc.rotate_left(5) ^ GPT32_0.gtcnt().read();
        }
        acc ^ spins.rotate_left(13)
    }

    #[cfg(all(context = "ra8p1", target_arch = "arm"))]
    fn stop_agt0() {
        use ra_metapac::{AGT0, MSTP};

        AGT0.agtcr().write(|w| w.set_tstart(false));
        critical_section::with(|_| {
            MSTP.mstpcrd().modify(|w| w.set_mstpd5(true));
        });
    }
}

impl RngCore for RaEntropyRng {
    fn next_u32(&mut self) -> u32 {
        self.counter = self.counter.wrapping_add(1);
        let [s0, s1, s2, s3] = self.state;
        let next = Self::mix32(s0 ^ s1 ^ self.counter);
        self.state = [s1, s2, s3, next];
        next
    }

    fn next_u64(&mut self) -> u64 {
        let lo = u64::from(self.next_u32());
        let hi = u64::from(self.next_u32());
        (hi << 32) | lo
    }

    fn fill_bytes(&mut self, dest: &mut [u8]) {
        for chunk in dest.chunks_mut(4) {
            let bytes = self.next_u32().to_le_bytes();
            for (dst, src) in chunk.iter_mut().zip(bytes) {
                *dst = src;
            }
        }
    }
}

/// Seeds the global Ariel OS RNG.
pub fn construct_rng(_peripherals: &mut crate::OptionalPeripherals) {
    let mut hwrng = RaEntropyRng::new();
    ariel_os_random::construct_rng(&mut hwrng);
}
