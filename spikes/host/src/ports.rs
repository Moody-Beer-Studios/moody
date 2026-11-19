//! Handing a mach port to the helper: the workgroup's, which lets the helper's audio thread
//! join the workgroup of the host's. The host checks a name in with the bootstrap server;
//! the helper looks it up, asks, and is sent the port.

use std::ffi::CString;

type Port = u32;

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct Header {
    bits: u32,
    size: u32,
    remote: Port,
    local: Port,
    voucher: Port,
    id: i32,
}

/// A message that carries one port.
#[repr(C, packed(4))]
#[derive(Default, Clone, Copy)]
struct Carrier {
    header: Header,
    descriptors: u32,
    port: Port,
    pad: u32,
    pad2: u16,
    disposition: u8,
    kind: u8,
}

const SEND: i32 = 1;
const RECEIVE: i32 = 2;
const TIMEOUT: i32 = 0x100;
const COMPLEX: u32 = 0x8000_0000;
const MOVE_SEND_ONCE: u32 = 18;
const COPY_SEND: u32 = 19;
const MAKE_SEND_ONCE: u32 = 21;

unsafe extern "C" {
    static bootstrap_port: Port;
    static mach_task_self_: Port;
    fn bootstrap_check_in(bootstrap: Port, name: *const libc::c_char, port: *mut Port) -> i32;
    fn bootstrap_look_up(bootstrap: Port, name: *const libc::c_char, port: *mut Port) -> i32;
    fn mach_port_allocate(task: Port, right: u32, name: *mut Port) -> i32;
    fn mach_msg(msg: *mut Header, option: i32, send: u32, receive: u32, on: Port, timeout_ms: u32, notify: Port) -> i32;
    fn os_workgroup_copy_port(wg: *mut libc::c_void, port: *mut Port) -> i32;
    fn os_workgroup_create_with_port(name: *const libc::c_char, port: Port) -> *mut libc::c_void;
}

/// Room for a message and the trailer the kernel adds on receipt.
#[repr(C, align(8))]
struct Inbox([u8; 256]);

/// The host's end: a name the helper can find, for as long as this lives.
pub struct Rendezvous {
    port: Port,
    pub name: String,
}

impl Rendezvous {
    pub fn new(tag: u32) -> Option<Rendezvous> {
        let name = format!("audio.moody.spike.{}.{tag}", std::process::id());
        let c = CString::new(name.as_str()).unwrap();
        let mut port = 0;
        // SAFETY: registers a name of our own and gives its receive right.
        (unsafe { bootstrap_check_in(bootstrap_port, c.as_ptr(), &mut port) } == 0).then_some(Rendezvous { port, name })
    }

    /// Waits (five seconds at most) for the helper to ask, and sends it `port`.
    pub fn give(&self, port: Port) -> bool {
        let mut inbox = Inbox([0; 256]);
        // SAFETY: the buffer is as large as said; the reply goes to the port the asker sent.
        unsafe {
            let asked = inbox.0.as_mut_ptr() as *mut Header;
            if mach_msg(asked, RECEIVE | TIMEOUT, 0, 256, self.port, 5000, 0) != 0 {
                return false;
            }
            let mut msg = Carrier {
                header: Header {
                    bits: COMPLEX | MOVE_SEND_ONCE,
                    size: size_of::<Carrier>() as u32,
                    remote: (*asked).remote,
                    id: 1,
                    ..Header::default()
                },
                descriptors: 1,
                port,
                disposition: COPY_SEND as u8,
                ..Carrier::default()
            };
            mach_msg(&mut msg.header, SEND, size_of::<Carrier>() as u32, 0, 0, 0, 0) == 0
        }
    }
}

/// The helper's end: asks whoever checked `name` in for its port.
pub fn fetch(name: &str) -> Option<Port> {
    let c = CString::new(name).unwrap();
    // SAFETY: plain mach calls on ports of our own; the buffers are as large as said.
    unsafe {
        let (mut server, mut mine) = (0, 0);
        if bootstrap_look_up(bootstrap_port, c.as_ptr(), &mut server) != 0
            || mach_port_allocate(mach_task_self_, 1, &mut mine) != 0
        {
            return None;
        }
        let mut ask = Header {
            bits: COPY_SEND | (MAKE_SEND_ONCE << 8),
            size: size_of::<Header>() as u32,
            remote: server,
            local: mine,
            ..Header::default()
        };
        if mach_msg(&mut ask, SEND, size_of::<Header>() as u32, 0, 0, 0, 0) != 0 {
            return None;
        }
        let mut inbox = Inbox([0; 256]);
        if mach_msg(inbox.0.as_mut_ptr() as *mut Header, RECEIVE | TIMEOUT, 0, 256, mine, 5000, 0) != 0 {
            return None;
        }
        let got = *(inbox.0.as_ptr() as *const Carrier);
        (got.header.bits & COMPLEX != 0 && got.descriptors == 1).then_some(got.port)
    }
}

/// The port that stands for a workgroup, to hand to another process.
pub fn port_of(wg: *mut libc::c_void) -> Option<Port> {
    let mut port = 0;
    // SAFETY: a live workgroup.
    (unsafe { os_workgroup_copy_port(wg, &mut port) } == 0).then_some(port)
}

/// The workgroup a port from `port_of` stands for, in this process.
pub fn workgroup(port: Port) -> Option<*mut libc::c_void> {
    // SAFETY: a port received for this.
    let wg = unsafe { os_workgroup_create_with_port(c"moody-spike-helper".as_ptr(), port) };
    (!wg.is_null()).then_some(wg)
}
