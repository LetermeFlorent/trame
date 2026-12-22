#[cfg(target_os = "linux")]
mod kept;
#[cfg(not(target_os = "linux"))]
mod missing;

#[cfg(target_os = "linux")]
pub use kept::Journal;
#[cfg(not(target_os = "linux"))]
pub use missing::Journal;
