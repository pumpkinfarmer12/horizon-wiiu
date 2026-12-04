//! 32-bit PowerPC (SysV / EABI), as used by the Wii U (PowerPC 750 "Espresso").
//!
//! DWARF register numbers follow the SVR4 PowerPC ABI, the same numbering GCC and LLVM emit:
//! r0-r31 = 0-31, f0-f31 = 32-63, lr = 65, ctr = 66, cr0-cr7 = 68-75, xer = 76.
//! CR fields are saved and restored as the whole CR word, as libgcc does.

use core::fmt;
use core::ops;
use gimli::Register;

use super::maybe_cfi;

// Match DWARF_FRAME_REGISTERS in libgcc's rs6000 port (with headroom).
pub const MAX_REG_RULES: usize = 115;

pub const LR: Register = Register(65);
pub const CTR: Register = Register(66);
pub const XER: Register = Register(76);

#[repr(C)]
#[derive(Clone, Default)]
pub struct Context {
    /// 0x000: r0-r31 (r1 is the stack pointer).
    pub gp: [usize; 32],
    /// 0x080: f0-f31, the raw 64-bit register contents.
    pub fp: [u64; 32],
    /// 0x180
    pub lr: usize,
    /// 0x184
    pub ctr: usize,
    /// 0x188
    pub cr: usize,
    /// 0x18C
    pub xer: usize,
    /// 0x190: reads and writes of registers this context does not hold land here.
    pub other: usize,
}

impl fmt::Debug for Context {
    fn fmt(&self, fmt: &mut fmt::Formatter<'_>) -> fmt::Result {
        const GP: [&str; 32] = [
            "r0", "r1", "r2", "r3", "r4", "r5", "r6", "r7", "r8", "r9", "r10", "r11", "r12", "r13",
            "r14", "r15", "r16", "r17", "r18", "r19", "r20", "r21", "r22", "r23", "r24", "r25",
            "r26", "r27", "r28", "r29", "r30", "r31",
        ];
        let mut fmt = fmt.debug_struct("Context");
        for (name, value) in GP.iter().zip(self.gp.iter()) {
            fmt.field(name, value);
        }
        fmt.field("fp", &self.fp);
        fmt.field("lr", &self.lr);
        fmt.field("ctr", &self.ctr);
        fmt.field("cr", &self.cr);
        fmt.field("xer", &self.xer);
        fmt.finish()
    }
}

impl Context {
    /// Restores a 64-bit floating-point register saved at `addr` (DWARF 32-63).
    /// Returns `false` for any other register.
    #[inline]
    pub fn load_fp(&mut self, reg: Register, addr: usize) -> bool {
        match reg {
            Register(32..=63) => {
                self.fp[(reg.0 - 32) as usize] = unsafe { (addr as *const u64).read_unaligned() };
                true
            }
            _ => false,
        }
    }
}

impl ops::Index<Register> for Context {
    type Output = usize;

    fn index(&self, reg: Register) -> &usize {
        match reg {
            Register(0..=31) => &self.gp[reg.0 as usize],
            LR => &self.lr,
            CTR => &self.ctr,
            // cr (64, old numbering) and cr0-cr7 (68-75) all name the one CR word.
            Register(64) | Register(68..=75) => &self.cr,
            XER => &self.xer,
            _ => &self.other,
        }
    }
}

impl ops::IndexMut<gimli::Register> for Context {
    fn index_mut(&mut self, reg: Register) -> &mut usize {
        match reg {
            Register(0..=31) => &mut self.gp[reg.0 as usize],
            LR => &mut self.lr,
            CTR => &mut self.ctr,
            Register(64) | Register(68..=75) => &mut self.cr,
            XER => &mut self.xer,
            _ => &mut self.other,
        }
    }
}

// Frame of save_context: 16 bytes of linkage area, then the Context (0x198 bytes padded),
// rounded up to 16. The Context starts at 16(r1), which is 8-aligned for stfd.
// Offsets below are 16 + the Context field offsets.
macro_rules! save_fp {
    () => {
        "
        stfd 0, 0x090(1)
        stfd 1, 0x098(1)
        stfd 2, 0x0A0(1)
        stfd 3, 0x0A8(1)
        stfd 4, 0x0B0(1)
        stfd 5, 0x0B8(1)
        stfd 6, 0x0C0(1)
        stfd 7, 0x0C8(1)
        stfd 8, 0x0D0(1)
        stfd 9, 0x0D8(1)
        stfd 10, 0x0E0(1)
        stfd 11, 0x0E8(1)
        stfd 12, 0x0F0(1)
        stfd 13, 0x0F8(1)
        stfd 14, 0x100(1)
        stfd 15, 0x108(1)
        stfd 16, 0x110(1)
        stfd 17, 0x118(1)
        stfd 18, 0x120(1)
        stfd 19, 0x128(1)
        stfd 20, 0x130(1)
        stfd 21, 0x138(1)
        stfd 22, 0x140(1)
        stfd 23, 0x148(1)
        stfd 24, 0x150(1)
        stfd 25, 0x158(1)
        stfd 26, 0x160(1)
        stfd 27, 0x168(1)
        stfd 28, 0x170(1)
        stfd 29, 0x178(1)
        stfd 30, 0x180(1)
        stfd 31, 0x188(1)
        "
    };
}

#[unsafe(naked)]
pub extern "C-unwind" fn save_context(f: extern "C" fn(&mut Context, *mut ()), ptr: *mut ()) {
    // r3 = f, r4 = ptr. The saved context is the caller's state as if this function had
    // returned: r1 is the caller's stack pointer and lr the return address.
    core::arch::naked_asm!(
        maybe_cfi!(".cfi_startproc"),
        "
        mflr 0
        stw 0, 4(1)
        stwu 1, -0x1B0(1)
        ",
        maybe_cfi!(
            "
            .cfi_def_cfa_offset 0x1B0
            .cfi_offset 65, 4
            "
        ),
        // r2 and r13 are the EABI small-data bases; r14-r31 are callee-saved. Store r2-r31.
        "
        stmw 2, 0x18(1)
        stw 0, 0x190(1)
        addi 5, 1, 0x1B0
        stw 5, 0x14(1)
        mfcr 5
        stw 5, 0x198(1)
        mfctr 5
        stw 5, 0x194(1)
        mfxer 5
        stw 5, 0x19C(1)
        ",
        save_fp!(),
        "
        mtctr 3
        addi 3, 1, 0x10
        bctrl

        addi 1, 1, 0x1B0
        ",
        maybe_cfi!(".cfi_def_cfa_offset 0"),
        "
        lwz 0, 4(1)
        mtlr 0
        ",
        maybe_cfi!(".cfi_restore 65"),
        "blr",
        maybe_cfi!(".cfi_endproc"),
    );
}

pub unsafe fn restore_context(ctx: &Context) -> ! {
    // Jumps to ctx.lr (the landing pad, set as the context's RA) with every register
    // loaded from ctx. r3 holds ctx until the very last load.
    unsafe {
        core::arch::asm!(
            "
            lfd 0, 0x080(3)
            lfd 1, 0x088(3)
            lfd 2, 0x090(3)
            lfd 3, 0x098(3)
            lfd 4, 0x0A0(3)
            lfd 5, 0x0A8(3)
            lfd 6, 0x0B0(3)
            lfd 7, 0x0B8(3)
            lfd 8, 0x0C0(3)
            lfd 9, 0x0C8(3)
            lfd 10, 0x0D0(3)
            lfd 11, 0x0D8(3)
            lfd 12, 0x0E0(3)
            lfd 13, 0x0E8(3)
            lfd 14, 0x0F0(3)
            lfd 15, 0x0F8(3)
            lfd 16, 0x100(3)
            lfd 17, 0x108(3)
            lfd 18, 0x110(3)
            lfd 19, 0x118(3)
            lfd 20, 0x120(3)
            lfd 21, 0x128(3)
            lfd 22, 0x130(3)
            lfd 23, 0x138(3)
            lfd 24, 0x140(3)
            lfd 25, 0x148(3)
            lfd 26, 0x150(3)
            lfd 27, 0x158(3)
            lfd 28, 0x160(3)
            lfd 29, 0x168(3)
            lfd 30, 0x170(3)
            lfd 31, 0x178(3)

            lwz 0, 0x180(3)
            mtlr 0
            lwz 0, 0x184(3)
            mtctr 0
            lwz 0, 0x188(3)
            mtcrf 255, 0
            lwz 0, 0x18C(3)
            mtxer 0

            lwz 0, 0x00(3)
            lwz 1, 0x04(3)
            lwz 2, 0x08(3)
            lmw 5, 0x14(3)
            lwz 4, 0x10(3)
            lwz 3, 0x0C(3)
            blr
            ",
            in("r3") ctx,
            options(noreturn)
        );
    }
}
