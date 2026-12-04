//! Wii U (Cafe OS) platform glue: what Horizon's dependencies expect the OS to provide.
//!
//! `horizon-core` links this crate on Cafe (`use horizon_cafe as _;`), so every Wii U executable and
//! test binary has it. On other targets it is empty.
//!
//! - `getrandom` has no Cafe backend, so `.cargo/config.toml` selects its custom backend for
//!   `powerpc-nintendo-cafe`, and this crate defines the function it calls. Both getrandom 0.3 and 0.4
//!   call the same symbol. The bytes come from std's random source, which on Cafe is `NSSGetRandom`
//!   (nlibnss, the console's cryptographic generator).
//! - Cemu reports success from `NSSGetRandom` but leaves the buffer as it was (zeros). A request of 8
//!   bytes or more that comes back all zero (and any after one) is therefore refilled from a time-seeded generator, with a
//!   warning: fine for testing in Cemu, not secret. A real console never takes that path.
#![cfg_attr(target_os = "cafe", feature(random, thread_spawn_hook))]

#[cfg(target_os = "cafe")]
mod system;
#[cfg(target_os = "cafe")]
pub use system::start;

#[cfg(target_os = "cafe")]
#[unsafe(no_mangle)]
// SAFETY (for callers, i.e. getrandom): `dest` is valid for writes of `len` bytes.
unsafe extern "Rust" fn __getrandom_v03_custom(
    dest: *mut u8,
    len: usize,
) -> Result<(), getrandom::Error> {
    use std::random::{Rng, SystemRng};
    // SAFETY: getrandom passes a buffer of `len` writable bytes.
    let bytes = unsafe { std::slice::from_raw_parts_mut(dest, len) };
    bytes.fill(0);
    SystemRng.fill_bytes(bytes);
    // Fewer zeros than 8 can be chance, unless the generator is known to make nothing else (RSA's
    // padding asks for single bytes until one isn't zero).
    static EMULATED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    use std::sync::atomic::Ordering::Relaxed;
    if bytes.iter().all(|&b| b == 0) && (len >= 8 || EMULATED.load(Relaxed)) {
        EMULATED.store(true, Relaxed);
        emulator_fallback(bytes);
    }
    Ok(())
}

/// SplitMix64 over the clock, a counter and a stack address: unpredictable enough that two calls
/// differ, which is all an emulator test needs.
#[cfg(target_os = "cafe")]
fn emulator_fallback(bytes: &mut [u8]) {
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};
    static CALLS: AtomicU32 = AtomicU32::new(0);
    if CALLS.fetch_add(1, Ordering::Relaxed) == 0 {
        eprintln!(
            "horizon-cafe: the OS random generator returned only zeros (Cemu); using a time-seeded \
             fallback that is NOT cryptographically secure"
        );
    }
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    let here = &nanos as *const u64 as usize as u64;
    let mut state = nanos ^ here.rotate_left(32) ^ u64::from(CALLS.load(Ordering::Relaxed)) << 48;
    for chunk in bytes.chunks_mut(8) {
        state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        chunk.copy_from_slice(&z.to_le_bytes()[..chunk.len()]);
    }
}
