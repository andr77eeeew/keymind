pub const READ: u8 = 1 << 0;
pub const WRITE: u8 = 1 << 1;
pub const ADMIN: u8 = READ | WRITE | 1 << 7;

pub fn allowed(flags: u8, needed: u8) -> bool {
    flags & needed == needed
}

pub fn toggle(flags: &mut u8, flag: u8) {
    *flags ^= flag;
}
