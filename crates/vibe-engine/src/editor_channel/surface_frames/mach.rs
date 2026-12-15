//! The surfaces of a set go from the game to the editor as send rights of Mach ports, in one
//! message of Mach to a port that the editor registered with the system's bootstrap server
//! under a name that the editor gives the game (ADR-0112). The functions are those of the
//! system's C interface (`mach/message.h`, `servers/bootstrap.h`), declared here.

use std::ffi::CString;
use std::time::{Duration, Instant};

use super::surface::Surface;
use super::SLOTS;

/// `MACH_MSG_TYPE_MOVE_SEND`: the message moves a send right; received, it is one.
const MOVE_SEND: u32 = 17;
/// `MACH_MSG_TYPE_COPY_SEND`: the sender keeps its right to the port it sends to.
const COPY_SEND: u32 = 19;
/// `MACH_MSGH_BITS_COMPLEX`: the message carries ports.
const COMPLEX: u32 = 0x8000_0000;
/// `MACH_MSG_PORT_DESCRIPTOR`.
const PORT_DESCRIPTOR: u32 = 0;
/// `MACH_SEND_MSG | MACH_SEND_TIMEOUT`.
const SEND: i32 = 0x1 | 0x10;
/// `MACH_RCV_MSG | MACH_RCV_TIMEOUT`.
const RECEIVE: i32 = 0x2 | 0x100;
/// `MACH_RCV_TIMED_OUT`.
const RECEIVE_TIMED_OUT: i32 = 0x1000_4003;
/// `MACH_PORT_RIGHT_RECEIVE`.
const RIGHT_RECEIVE: u32 = 1;
/// The id of the message, `'vibe'`.
const MESSAGE_ID: i32 = i32::from_be_bytes(*b"vibe");
/// How long the game waits for the editor's queue of messages.
const SEND_TIME: Duration = Duration::from_secs(1);
/// The bytes of the key of the channel that a message carries at most.
const KEY_BYTES: usize = 64;

/// `mach_msg_header_t`.
#[repr(C)]
#[derive(Default)]
struct Header {
    bits: u32,
    size: u32,
    remote_port: u32,
    local_port: u32,
    voucher_port: u32,
    id: i32,
}

/// `mach_msg_port_descriptor_t` as a process sees it: the port, and in `bits` 16 bits of
/// padding, the disposition in the next 8 and the type in the last 8.
#[repr(C)]
#[derive(Default, Clone, Copy)]
struct PortDescriptor {
    name: u32,
    pad: u32,
    bits: u32,
}

/// The message: the ports of the surfaces of a set, the set's number and the key of the
/// channel, which shows that the editor's game sent it.
#[repr(C)]
struct SurfacesMessage {
    header: Header,
    /// `mach_msg_body_t`: how many descriptors follow.
    descriptors: u32,
    ports: [PortDescriptor; SLOTS],
    set: u32,
    key_bytes: u32,
    key: [u8; KEY_BYTES],
}

/// Room for a message that is received, and the trailer that the system adds.
#[repr(C)]
struct Incoming {
    message: SurfacesMessage,
    trailer: [u8; 64],
}

extern "C" {
    static mach_task_self_: u32;
    static bootstrap_port: u32;
    fn bootstrap_check_in(bootstrap: u32, name: *const std::ffi::c_char, port: *mut u32) -> i32;
    fn bootstrap_look_up(bootstrap: u32, name: *const std::ffi::c_char, port: *mut u32) -> i32;
    fn mach_msg(
        message: *mut Header,
        option: i32,
        send_size: u32,
        receive_size: u32,
        receive_port: u32,
        timeout: u32,
        notify: u32,
    ) -> i32;
    fn mach_msg_destroy(message: *mut Header);
    fn mach_port_deallocate(task: u32, name: u32) -> i32;
    fn mach_port_mod_refs(task: u32, name: u32, right: u32, delta: i32) -> i32;
}

/// The task of this process, for the functions of ports.
fn this_task() -> u32 {
    // SAFETY: the system sets the static before `main`, and never changes it.
    unsafe { mach_task_self_ }
}

/// The name of the editor's service for the channel whose key is `key`: made from the key,
/// so that each Play has its own, but without it, as the names of the bootstrap server can
/// be listed and the key lets a program speak for the game.
pub(super) fn service_name(key: &str) -> String {
    // FNV-1a, 64 bits: the same in the editor and in a game built by another compiler.
    let hash = key.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3)
    });
    format!("vibe-engine.frames.{}.{hash:016x}", std::process::id())
}

/// The key of the channel as a message carries it.
fn key_bytes(key: &str) -> Result<[u8; KEY_BYTES], String> {
    let mut bytes = [0; KEY_BYTES];
    bytes
        .get_mut(..key.len())
        .ok_or("the key of the channel is too long for a message of Mach")?
        .copy_from_slice(key.as_bytes());
    Ok(bytes)
}

/// The editor's end: a port that it receives on, registered under a name.
pub(super) struct Service {
    port: u32,
    name: String,
}

impl Service {
    /// Registers a new port of this process with the bootstrap server under `name`.
    pub(super) fn check_in(name: &str) -> Result<Self, String> {
        let text = CString::new(name).map_err(|e| e.to_string())?;
        let mut port = 0;
        // SAFETY: the name is a string that ends with a zero, shorter than the 128 bytes of
        // `name_t`; the port is written by the function.
        let result = unsafe { bootstrap_check_in(bootstrap_port, text.as_ptr(), &raw mut port) };
        if result != 0 || port == 0 {
            return Err(format!(
                "the bootstrap server refused {name}: error {result}"
            ));
        }
        Ok(Self {
            port,
            name: name.to_owned(),
        })
    }

    /// The name of the service.
    pub(super) fn name(&self) -> &str {
        &self.name
    }

    /// The surfaces of the set `set` that the game sent with the key `key`, waiting up to
    /// `wait` for them. Other messages, of an older set or without the key, are dropped.
    pub(super) fn receive(
        &self,
        set: u32,
        key: &str,
        wait: Duration,
    ) -> Result<Vec<Surface>, String> {
        let key = key_bytes(key)?;
        let deadline = Instant::now() + wait;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            let mut incoming = self.next(left)?;
            let message = &mut incoming.message;
            if is_surfaces(message) && message.key == key && message.set == set {
                return take_surfaces(message);
            }
            // SAFETY: the message was received whole; this destroys the rights it carries.
            unsafe { mach_msg_destroy(&raw mut message.header) };
        }
    }

    /// The next message, waiting up to `wait`.
    fn next(&self, wait: Duration) -> Result<Box<Incoming>, String> {
        // SAFETY: every field of the message is a number, for which zero is a value.
        let mut incoming: Box<Incoming> = Box::new(unsafe { std::mem::zeroed() });
        let size = std::mem::size_of::<Incoming>() as u32;
        let timeout = u32::try_from(wait.as_millis()).unwrap_or(u32::MAX);
        // SAFETY: the buffer has `size` bytes for the message and its trailer; the system
        // writes no more, and drops a message that is larger.
        let result = unsafe {
            let header = &raw mut incoming.message.header;
            mach_msg(header, RECEIVE, 0, size, self.port, timeout, 0)
        };
        match result {
            0 => Ok(incoming),
            RECEIVE_TIMED_OUT => Err("the game sent no IOSurfaces in time".to_owned()),
            error => Err(format!("receiving the IOSurfaces failed: error {error:#x}")),
        }
    }
}

impl Drop for Service {
    fn drop(&mut self) {
        // SAFETY: the port's receive right belongs to `self`, which gives it up once; the
        // bootstrap server forgets the name with it.
        unsafe { mach_port_mod_refs(this_task(), self.port, RIGHT_RECEIVE, -1) };
    }
}

/// Whether a received message is one of the surfaces, with a send right in each descriptor.
fn is_surfaces(message: &SurfacesMessage) -> bool {
    let header = &message.header;
    let sends = message.ports.iter().all(|port| {
        let (disposition, kind) = ((port.bits >> 16) & 0xff, port.bits >> 24);
        disposition == MOVE_SEND && kind == PORT_DESCRIPTOR
    });
    header.id == MESSAGE_ID
        && header.bits & COMPLEX != 0
        && header.size as usize == std::mem::size_of::<SurfacesMessage>()
        && message.descriptors as usize == SLOTS
        && sends
}

/// The surfaces that the ports of `message` name; the rights of the ports are given back.
fn take_surfaces(message: &SurfacesMessage) -> Result<Vec<Surface>, String> {
    let surfaces = message
        .ports
        .iter()
        .map(|port| {
            let surface = Surface::from_mach_port(port.name);
            // SAFETY: the message gave this process the send right, which the surface does not
            // need once it is open.
            unsafe { mach_port_deallocate(this_task(), port.name) };
            surface
        })
        .collect::<Vec<_>>();
    surfaces.into_iter().collect()
}

/// The game's end: a send right to the editor's service.
pub(super) struct Mailbox {
    port: u32,
}

impl Mailbox {
    /// Looks the editor's service `name` up with the bootstrap server.
    pub(super) fn look_up(name: &str) -> Result<Self, String> {
        let text = CString::new(name).map_err(|e| e.to_string())?;
        let mut port = 0;
        // SAFETY: as in `Service::check_in`.
        let result = unsafe { bootstrap_look_up(bootstrap_port, text.as_ptr(), &raw mut port) };
        if result != 0 || port == 0 {
            return Err(format!("no service {name}: error {result}"));
        }
        Ok(Self { port })
    }

    /// Sends the surfaces of the set `set` with the key `key` of the channel.
    pub(super) fn send(&self, set: u32, key: &str, surfaces: &[Surface]) -> Result<(), String> {
        let mut ports = [PortDescriptor::default(); SLOTS];
        if surfaces.len() != SLOTS {
            return Err(format!("{} surfaces, not {SLOTS}", surfaces.len()));
        }
        for (descriptor, surface) in ports.iter_mut().zip(surfaces) {
            descriptor.name = surface.mach_port()?;
            descriptor.bits = (MOVE_SEND << 16) | (PORT_DESCRIPTOR << 24);
        }
        let size = std::mem::size_of::<SurfacesMessage>() as u32;
        let mut message = SurfacesMessage {
            header: Header {
                bits: COPY_SEND | COMPLEX,
                size,
                remote_port: self.port,
                id: MESSAGE_ID,
                ..Header::default()
            },
            descriptors: SLOTS as u32,
            ports,
            set,
            key_bytes: key.len() as u32,
            key: key_bytes(key)?,
        };
        let timeout = SEND_TIME.as_millis() as u32;
        // SAFETY: the message is `size` bytes, laid out as `mach/message.h` says, and each
        // descriptor holds a send right of this process that the message moves.
        let result = unsafe { mach_msg(&raw mut message.header, SEND, size, 0, 0, timeout, 0) };
        if result != 0 {
            // SAFETY: the rights that the system did not move are still this process's.
            unsafe { mach_msg_destroy(&raw mut message.header) };
            return Err(format!("sending the IOSurfaces failed: error {result:#x}"));
        }
        Ok(())
    }
}

impl Drop for Mailbox {
    fn drop(&mut self) {
        // SAFETY: the send right belongs to `self`, which gives it up once.
        unsafe { mach_port_deallocate(this_task(), self.port) };
    }
}
