//! The seccomp filter that keeps Unix sockets from the sandboxed program.
//!
//! `socket(AF_UNIX, ...)` fails with `EPERM`; every other call is allowed.
//! `socketpair` stays allowed for streams and seqpackets, since Node and
//! libuv use stream pairs for a child's stdio, and those connect only their
//! own two ends. A datagram pair is refused: its ends can `sendto` any named
//! datagram socket. `io_uring` is refused too: it can create sockets without
//! the `socket` system call.
//!
//! macOS gets its own sandbox in a later phase; there these do nothing.

#[cfg(target_os = "linux")]
pub(crate) use linux::{install, protect_bridge, verify};
#[cfg(not(target_os = "linux"))]
pub(crate) use other::{install, protect_bridge, verify};

#[cfg(target_os = "linux")]
mod linux {
    use std::collections::BTreeMap;
    use std::env;
    use std::os::unix::net::UnixDatagram;

    use rustix::process::{DumpableBehavior, set_dumpable_behavior};
    use seccompiler::{
        BpfProgram, SeccompAction, SeccompCmpArgLen, SeccompCmpOp, SeccompCondition, SeccompFilter,
        SeccompRule, TargetArch,
    };

    /// On `x86_64`, the bit that marks an x32 system call. x32 shares the
    /// `x86_64` audit architecture, so the filter lists its numbers too.
    const X32_SYSCALL_BIT: i64 = 0x4000_0000;

    /// The `io_uring` calls, all refused.
    const IO_URING: [i64; 3] = [
        libc::SYS_io_uring_setup,
        libc::SYS_io_uring_enter,
        libc::SYS_io_uring_register,
    ];

    /// Installs the filter on this thread, the only one. It holds across
    /// `exec` and passes to every child, and can't be removed.
    pub(crate) fn install() -> Result<(), String> {
        let program =
            build().map_err(|error| format!("couldn't build the seccomp filter: {error}"))?;
        seccompiler::apply_filter(&program)
            .map_err(|error| format!("couldn't install the seccomp filter: {error}"))
    }

    /// Installs the filter, then checks that it refuses a Unix socket.
    pub(crate) fn verify() -> Result<(), String> {
        install()?;
        match UnixDatagram::unbound() {
            Ok(_) => Err("the seccomp filter didn't refuse a Unix socket".to_owned()),
            Err(error) if error.raw_os_error() == Some(libc::EPERM) => Ok(()),
            Err(error) => Err(format!("couldn't test the seccomp filter: {error}")),
        }
    }

    /// Keeps the program from tracing the bridge, or reading and writing its
    /// memory, to open a Unix socket through it. A process that isn't
    /// dumpable can be traced only with `CAP_SYS_PTRACE`, which nothing in
    /// the sandbox has.
    pub(crate) fn protect_bridge() -> Result<(), String> {
        set_dumpable_behavior(DumpableBehavior::NotDumpable)
            .map_err(|error| format!("couldn't keep the program from tracing the bridge: {error}"))
    }

    /// A condition on the low 32 bits of argument `index`.
    fn condition(
        index: u8,
        operator: SeccompCmpOp,
        value: i32,
    ) -> Result<SeccompCondition, seccompiler::Error> {
        Ok(SeccompCondition::new(
            index,
            SeccompCmpArgLen::Dword,
            operator,
            u64::from(value.unsigned_abs()),
        )?)
    }

    fn build() -> Result<BpfProgram, seccompiler::Error> {
        let unix_domain = SeccompRule::new(vec![condition(0, SeccompCmpOp::Eq, libc::AF_UNIX)?])?;
        // The type with the flags `socketpair` takes in the same argument
        // masked off, so `SOCK_DGRAM | SOCK_CLOEXEC` is still a datagram.
        let flags = libc::SOCK_CLOEXEC | libc::SOCK_NONBLOCK;
        let unix_datagram = SeccompRule::new(vec![
            condition(0, SeccompCmpOp::Eq, libc::AF_UNIX)?,
            condition(
                1,
                SeccompCmpOp::MaskedEq(u64::from(!flags.unsigned_abs())),
                libc::SOCK_DGRAM,
            )?,
        ])?;
        let rules: BTreeMap<i64, Vec<SeccompRule>> = numbers(libc::SYS_socket)
            .into_iter()
            .map(|number| (number, vec![unix_domain.clone()]))
            .chain(
                numbers(libc::SYS_socketpair)
                    .into_iter()
                    .map(|number| (number, vec![unix_datagram.clone()])),
            )
            .chain(
                IO_URING
                    .into_iter()
                    .flat_map(numbers)
                    .map(|number| (number, Vec::new())),
            )
            .collect();
        // A call the filter doesn't list is allowed; a listed call whose
        // rule matches, or that has no rule, fails with `EPERM`. A call from
        // another architecture, such as a 32-bit one on `x86_64`, kills the
        // process.
        let filter = SeccompFilter::new(
            rules,
            SeccompAction::Allow,
            SeccompAction::Errno(libc::EPERM.unsigned_abs()),
            TargetArch::try_from(env::consts::ARCH)?,
        )?;
        Ok(BpfProgram::try_from(filter)?)
    }

    /// The numbers a system call goes by on this architecture.
    fn numbers(call: i64) -> Vec<i64> {
        if cfg!(target_arch = "x86_64") {
            vec![call, call | X32_SYSCALL_BIT]
        } else {
            vec![call]
        }
    }
}

#[cfg(not(target_os = "linux"))]
mod other {
    #[expect(clippy::unnecessary_wraps, reason = "the Linux version can fail")]
    pub(crate) fn install() -> Result<(), String> {
        Ok(())
    }

    #[expect(clippy::unnecessary_wraps, reason = "the Linux version can fail")]
    pub(crate) fn verify() -> Result<(), String> {
        Ok(())
    }

    #[expect(clippy::unnecessary_wraps, reason = "the Linux version can fail")]
    pub(crate) fn protect_bridge() -> Result<(), String> {
        Ok(())
    }
}
