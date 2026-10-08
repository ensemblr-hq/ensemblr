//! Waiting for the program as the sandbox's pid 1.
//!
//! Processes the program leaves behind are handed to pid 1, and one that
//! isn't waited for stays a zombie. So this waits for any child, not just
//! the program, and returns when the program ends.

#[cfg(target_os = "linux")]
pub(crate) use linux::wait_for;
#[cfg(not(target_os = "linux"))]
pub(crate) use other::wait_for;

#[cfg(target_os = "linux")]
mod linux {
    use std::process::Child;

    use rustix::io::Errno;
    use rustix::process::{Pid, WaitOptions, WaitStatus, wait};

    /// Waits until `program` ends and returns its exit code, or 128 plus the
    /// signal that killed it. Other children that end are reaped and ignored.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "the other platforms wait on the child through std, which needs it"
    )]
    pub(crate) fn wait_for(program: Child) -> Result<u8, String> {
        let program = Pid::from_child(&program);
        loop {
            match wait(WaitOptions::empty()) {
                Ok(Some((pid, status))) if pid == program => return Ok(exit_code(status)),
                // `None` is only for `WNOHANG`, which isn't asked for.
                Ok(_) | Err(Errno::INTR) => {}
                Err(error) => return Err(error.to_string()),
            }
        }
    }

    fn exit_code(status: WaitStatus) -> u8 {
        let code = status
            .exit_status()
            .or_else(|| status.terminating_signal().map(|signal| 128 + signal))
            .unwrap_or(1);
        u8::try_from(code).unwrap_or(u8::MAX)
    }
}

#[cfg(not(target_os = "linux"))]
mod other {
    use std::os::unix::process::ExitStatusExt;
    use std::process::Child;

    /// Waits until `program` ends and returns its exit code, or 128 plus the
    /// signal that killed it.
    pub(crate) fn wait_for(mut program: Child) -> Result<u8, String> {
        let status = program.wait().map_err(|error| error.to_string())?;
        let code = status
            .code()
            .or_else(|| status.signal().map(|signal| 128 + signal))
            .unwrap_or(1);
        Ok(u8::try_from(code).unwrap_or(u8::MAX))
    }
}
