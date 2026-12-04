//! What a program this size needs of Cafe OS, and the standard library for it (rust-wiiu's) doesn't do by itself.
//! With this, that library can be used as it is.
//!
//! `OSCreateThread` and `socket` are wrapped by the linker (`--wrap`, in the app's `.cargo/config.toml`): the
//! library's calls come here, and `__real_…` is the system's function.

use core::ffi::{c_int, c_void};

use cafe_sys::coreinit::thread::{Priority, Thread, ThreadAttributes, ThreadEntry};
use cafe_sys::nsys::net::socket::{self as net, Family, Level, Protocol, SockOpt, Type};

/// Call it first thing in `main`.
pub fn start() {
    ieee_floats();
    // Threads take this along from the thread that starts them, so it reaches all of them.
    std::thread::add_spawn_hook(|_| ieee_floats);
}

/// The system starts threads in the processor's quick mode for floating point (NI in the FPSCR), in which numbers
/// too small to be normal become zero. Java's and Rust's arithmetic is the exact kind.
fn ieee_floats() {
    const NI: u64 = 1 << 2;
    let mut state = 0u64;
    // SAFETY: reads and writes the register by way of `state`, which is 8 bytes on an 8-byte boundary. Only the
    // mode changes. (Cemu doesn't know the instruction for a single bit, `mtfsb0`.)
    unsafe {
        core::arch::asm!("mffs {f}", "stfd {f}, 0({at})", f = out(freg) _, at = in(reg_nonzero) &raw mut state, options(nostack));
        state &= !NI;
        core::arch::asm!("lfd {f}, 0({at})", "mtfsf 255, {f}", f = out(freg) _, at = in(reg_nonzero) &raw const state, options(nostack));
    }
}

unsafe extern "C" {
    fn __real_OSCreateThread(thread: *mut Thread, entry: ThreadEntry, int: c_int, ptr: *mut c_void, stack: *mut c_void, size: u32, priority: Priority, attributes: ThreadAttributes) -> cafe_sys::ffi::c_bool;
    fn __real_socket(family: Family, kind: Type, protocol: Protocol) -> c_int;
}

/// A new thread's memory is whatever the heap had there, and the system leaves the thread's slots as they are: the
/// new thread would take them for its own variables.
#[unsafe(no_mangle)]
unsafe extern "C" fn __wrap_OSCreateThread(thread: *mut Thread, entry: ThreadEntry, int: c_int, ptr: *mut c_void, stack: *mut c_void, size: u32, priority: Priority, attributes: ThreadAttributes) -> cafe_sys::ffi::c_bool {
    // SAFETY: the caller hands over memory for a thread, which holds none yet.
    unsafe {
        thread.write_bytes(0, 1);
        __real_OSCreateThread(thread, entry, int, ptr, stack, size, priority, attributes)
    }
}

/// Connections start with small buffers, too small for the chunks of a world. Larger ones count only when they are
/// asked for before connecting, and the standard library leaves no time for that.
#[unsafe(no_mangle)]
unsafe extern "C" fn __wrap_socket(family: Family, kind: Type, protocol: Protocol) -> c_int {
    // SAFETY: the system's own function, with what the caller gave; then options that are a number each.
    unsafe {
        let socket = __real_socket(family, kind, protocol);
        if socket >= 0 && kind.0 == Type::STREAM.0 {
            for (option, value) in [(SockOpt::Winscale, 1i32), (SockOpt::Tcpsack, 1), (SockOpt::Rcvbuf, 128 << 10), (SockOpt::Sndbuf, 64 << 10)] {
                // Refused, the connection is only slower.
                net::set_sockopt(socket, Level::Socket, option, (&raw const value).cast(), size_of::<i32>() as _);
            }
        }
        socket
    }
}
