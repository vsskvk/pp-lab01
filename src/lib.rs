pub mod counter;
pub mod litmus;
pub mod spsc;

#[derive(Clone, Copy)]
pub enum Order {
    Relaxed,
    SeqCst,
}

// 128 байт также разделяют строки на ARM64 с 128-байтной строкой кэша.
#[cfg_attr(target_arch = "aarch64", repr(align(128)))]
#[cfg_attr(not(target_arch = "aarch64"), repr(align(64)))]
struct CacheAligned<T>(T);
