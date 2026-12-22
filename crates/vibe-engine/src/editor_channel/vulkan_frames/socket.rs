//! Private, per-Play Unix socket carrying one atomic record of descriptors per set.

use std::io;
use std::mem::{size_of, zeroed};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::SLOTS;

const MAX_RECORD: usize = 2048;
// Space for ancillary headers and more descriptors than permitted, even with alignment padding.
const CONTROL_WORDS: usize = 32;

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub(in crate::editor_channel) struct Allocation {
    pub size: u64,
    pub memory_type: u32,
}

#[derive(Serialize, Deserialize)]
pub(in crate::editor_channel) struct Record {
    pub key: String,
    pub set: u32,
    pub width: u32,
    pub height: u32,
    pub allocations: [Allocation; SLOTS],
}

pub(in crate::editor_channel) struct Transfer {
    pub record: Record,
    pub fds: Vec<OwnedFd>,
}

pub(in crate::editor_channel) struct Service {
    listener: OwnedFd,
    directory: PathBuf,
    path: PathBuf,
    pid: u32,
}

impl Service {
    pub(in crate::editor_channel) fn new(pid: u32) -> io::Result<Self> {
        // sun_path is 108 bytes on Linux. A random name independent of the key, in a directory
        // private from creation, fits even when the user's TMPDIR is very long.
        let directory =
            PathBuf::from("/tmp").join(format!("vge-{}", uuid::Uuid::new_v4().simple()));
        std::fs::DirBuilder::new().mode(0o700).create(&directory)?;
        let path = directory.join("frames");
        match listen(&path) {
            Ok(listener) => Ok(Self {
                listener,
                directory,
                path,
                pid,
            }),
            Err(error) => {
                let _ = std::fs::remove_file(&path);
                let _ = std::fs::remove_dir(&directory);
                Err(error)
            }
        }
    }

    pub(in crate::editor_channel) fn path(&self) -> &Path {
        &self.path
    }

    /// The game sends the packet before announcing Frames. Only accept ready connections, and
    /// bound the work per call even if another local process floods the socket.
    pub(in crate::editor_channel) fn receive(&self, key: &str, set: u32) -> io::Result<Transfer> {
        for _ in 0..16 {
            let connection = accept(&self.listener)?;
            if !is_game(&connection, self.pid)? {
                continue;
            }
            let transfer = receive(&connection)?;
            if transfer.record.key == key && transfer.record.set == set {
                return Ok(transfer);
            }
        }
        Err(io::Error::other(
            "no authenticated descriptor record for the set",
        ))
    }
}

impl Drop for Service {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
        let _ = std::fs::remove_dir(&self.directory);
    }
}

fn owned(fd: RawFd) -> io::Result<OwnedFd> {
    if fd < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: socket/accept/recvmsg returned a newly owned descriptor.
    Ok(unsafe { OwnedFd::from_raw_fd(fd) })
}

fn checked(result: libc::c_int) -> io::Result<()> {
    if result < 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

fn socket() -> io::Result<OwnedFd> {
    // SAFETY: these are valid Linux socket arguments; ownership moves to OwnedFd on success.
    owned(unsafe {
        libc::socket(
            libc::AF_UNIX,
            libc::SOCK_SEQPACKET | libc::SOCK_CLOEXEC | libc::SOCK_NONBLOCK,
            0,
        )
    })
}

fn address(path: &Path) -> io::Result<(libc::sockaddr_un, libc::socklen_t)> {
    let bytes = path.as_os_str().as_bytes();
    // SAFETY: sockaddr_un is a C structure of integers and a character array; zero is valid.
    let mut address: libc::sockaddr_un = unsafe { zeroed() };
    if bytes.len() >= address.sun_path.len() || bytes.contains(&0) {
        return Err(io::Error::other("invalid Unix socket path"));
    }
    address.sun_family = libc::AF_UNIX as libc::sa_family_t;
    for (out, byte) in address.sun_path.iter_mut().zip(bytes) {
        *out = *byte as libc::c_char;
    }
    let length = std::mem::offset_of!(libc::sockaddr_un, sun_path) + bytes.len() + 1;
    Ok((address, length as libc::socklen_t))
}

fn listen(path: &Path) -> io::Result<OwnedFd> {
    let socket = socket()?;
    let (address, length) = address(path)?;
    // SAFETY: address lives through bind; socket is an owned AF_UNIX SEQPACKET socket.
    checked(unsafe { libc::bind(socket.as_raw_fd(), (&raw const address).cast(), length) })?;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
    // SAFETY: the bound socket is valid, and the backlog is positive.
    checked(unsafe { libc::listen(socket.as_raw_fd(), 16) })?;
    Ok(socket)
}

fn accept(listener: &OwnedFd) -> io::Result<OwnedFd> {
    // SAFETY: listener is a live listening socket; peer address is not required.
    owned(unsafe {
        libc::accept4(
            listener.as_raw_fd(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            libc::SOCK_CLOEXEC | libc::SOCK_NONBLOCK,
        )
    })
}

fn is_game(connection: &OwnedFd, pid: u32) -> io::Result<bool> {
    // SAFETY: ucred contains integers; getsockopt receives the size and initializes it.
    let mut credentials: libc::ucred = unsafe { zeroed() };
    let mut length = size_of::<libc::ucred>() as libc::socklen_t;
    // SAFETY: the credential and length buffers are valid for the duration of the call.
    checked(unsafe {
        libc::getsockopt(
            connection.as_raw_fd(),
            libc::SOL_SOCKET,
            libc::SO_PEERCRED,
            (&raw mut credentials).cast(),
            &raw mut length,
        )
    })?;
    // SAFETY: getuid has no arguments or preconditions.
    Ok(length as usize == size_of::<libc::ucred>()
        && credentials.pid as u32 == pid
        && credentials.uid == unsafe { libc::getuid() })
}

pub(in crate::editor_channel) fn send(
    path: &Path,
    record: &Record,
    fds: &[OwnedFd],
) -> io::Result<()> {
    let bytes = serde_json::to_vec(record).map_err(io::Error::other)?;
    if bytes.len() > MAX_RECORD || fds.len() != SLOTS {
        return Err(io::Error::other("invalid descriptor record"));
    }
    send_packet(path, bytes, fds)
}

fn connect(path: &Path) -> io::Result<OwnedFd> {
    let connection = socket()?;
    let (address, length) = address(path)?;
    // SAFETY: a valid socket and a live, initialized sockaddr_un.
    checked(unsafe { libc::connect(connection.as_raw_fd(), (&raw const address).cast(), length) })?;
    Ok(connection)
}

fn send_packet(path: &Path, mut bytes: Vec<u8>, fds: &[OwnedFd]) -> io::Result<()> {
    let connection = connect(path)?;
    let mut iov = libc::iovec {
        iov_base: bytes.as_mut_ptr().cast(),
        iov_len: bytes.len(),
    };
    let fd_bytes = size_of::<RawFd>() * fds.len();
    // SAFETY: CMSG_SPACE is arithmetic on a bounded descriptor payload size.
    let control_bytes = unsafe { libc::CMSG_SPACE(fd_bytes as u32) } as usize;
    let mut control = vec![0usize; control_bytes.div_ceil(size_of::<usize>())];
    let mut message = header(&mut iov, &mut control);
    // SAFETY: the aligned control buffer is large enough for the header and FDs; all
    // descriptors remain owned by fds until sendmsg returns. SEQPACKET sends a single record.
    let sent = unsafe {
        message.msg_controllen = control_bytes;
        let cmsg = libc::CMSG_FIRSTHDR(&raw const message);
        (*cmsg).cmsg_level = libc::SOL_SOCKET;
        (*cmsg).cmsg_type = libc::SCM_RIGHTS;
        (*cmsg).cmsg_len = libc::CMSG_LEN(fd_bytes as u32) as usize;
        let data = libc::CMSG_DATA(cmsg).cast::<RawFd>();
        for (index, fd) in fds.iter().enumerate() {
            data.add(index).write(fd.as_raw_fd());
        }
        libc::sendmsg(
            connection.as_raw_fd(),
            &raw const message,
            libc::MSG_NOSIGNAL,
        )
    };
    if sent < 0 {
        return Err(io::Error::last_os_error());
    }
    if sent as usize != bytes.len() {
        return Err(io::Error::other("incomplete descriptor send"));
    }
    Ok(())
}

fn header(iov: &mut libc::iovec, control: &mut [usize]) -> libc::msghdr {
    // SAFETY: msghdr is a C structure with nullable pointers and integer lengths.
    let mut header: libc::msghdr = unsafe { zeroed() };
    header.msg_iov = iov;
    header.msg_iovlen = 1;
    header.msg_control = control.as_mut_ptr().cast();
    header.msg_controllen = std::mem::size_of_val(control);
    header
}

fn receive(connection: &OwnedFd) -> io::Result<Transfer> {
    let mut bytes = [0u8; MAX_RECORD];
    let mut iov = libc::iovec {
        iov_base: bytes.as_mut_ptr().cast(),
        iov_len: bytes.len(),
    };
    let mut control = [0usize; CONTROL_WORDS];
    let mut message = header(&mut iov, &mut control);
    // SAFETY: iov and the aligned control buffer are live, and recvmsg fills at most their sizes.
    let size = unsafe {
        libc::recvmsg(
            connection.as_raw_fd(),
            &raw mut message,
            libc::MSG_CMSG_CLOEXEC,
        )
    };
    if size < 0 {
        return Err(io::Error::last_os_error());
    }
    // Take ownership of every delivered FD even if the record is malformed or truncated.
    let fds = descriptors(&message);
    if message.msg_flags & (libc::MSG_TRUNC | libc::MSG_CTRUNC) != 0 || fds.len() != SLOTS {
        return Err(io::Error::other(
            "truncated descriptor record or wrong descriptor count",
        ));
    }
    let record = serde_json::from_slice(&bytes[..size as usize]).map_err(io::Error::other)?;
    Ok(Transfer { record, fds })
}

fn descriptors(message: &libc::msghdr) -> Vec<OwnedFd> {
    let mut fds = Vec::new();
    // SAFETY: recvmsg populated the aligned control buffer and bounded msg_controllen;
    // CMSG_NXTHDR walks its complete headers. SCM_RIGHTS payloads contain newly owned FDs.
    unsafe {
        let mut cmsg = libc::CMSG_FIRSTHDR(message);
        while !cmsg.is_null() {
            if (*cmsg).cmsg_level == libc::SOL_SOCKET && (*cmsg).cmsg_type == libc::SCM_RIGHTS {
                let count = ((*cmsg).cmsg_len - libc::CMSG_LEN(0) as usize) / size_of::<RawFd>();
                let data = libc::CMSG_DATA(cmsg).cast::<RawFd>();
                for index in 0..count {
                    fds.push(OwnedFd::from_raw_fd(data.add(index).read()));
                }
            }
            cmsg = libc::CMSG_NXTHDR(message, cmsg);
        }
    }
    fds
}

#[cfg(test)]
mod tests;
