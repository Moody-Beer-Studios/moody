//! A minimal CLAP host: load one plugin, run stereo audio through its main ports, send
//! parameter values. No GUI, no state, no note ports: just enough to prove hosting works
//! from the real-time thread and survives a sample-rate change.

use crate::engine::MAX_BLOCK;
use clap_sys::audio_buffer::clap_audio_buffer;
use clap_sys::entry::clap_plugin_entry;
use clap_sys::events::*;
use clap_sys::ext::audio_ports::{clap_audio_port_info, clap_plugin_audio_ports, CLAP_EXT_AUDIO_PORTS};
use clap_sys::ext::latency::{clap_plugin_latency, CLAP_EXT_LATENCY};
use clap_sys::ext::params::{clap_param_info, clap_plugin_params, CLAP_EXT_PARAMS};
use clap_sys::factory::plugin_factory::{clap_plugin_factory, CLAP_PLUGIN_FACTORY_ID};
use clap_sys::host::clap_host;
use clap_sys::plugin::clap_plugin;
use clap_sys::process::{clap_process, CLAP_PROCESS_ERROR};
use clap_sys::version::CLAP_VERSION;
use std::ffi::{c_char, c_void, CStr, CString};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

pub struct Param {
    pub id: u32,
    pub name: String,
    pub min: f64,
    pub max: f64,
    pub default: f64,
}

struct HostBox {
    host: clap_host,
    wants_callback: AtomicBool,
}

unsafe extern "C" fn host_get_extension(_: *const clap_host, _: *const c_char) -> *const c_void {
    std::ptr::null()
}
unsafe extern "C" fn host_noop(_: *const clap_host) {}
unsafe extern "C" fn host_request_callback(host: *const clap_host) {
    (*((*host).host_data as *const HostBox)).wants_callback.store(true, Relaxed);
}

/// The channels of every port on one side, with the pointer tables CLAP wants.
struct Ports {
    counts: Vec<u32>,
    data: Vec<Vec<f32>>,
    _ptrs: Vec<*mut f32>,
    bufs: Vec<clap_audio_buffer>,
}

impl Ports {
    fn new(counts: Vec<u32>) -> Self {
        let total: u32 = counts.iter().sum();
        let mut data: Vec<Vec<f32>> = (0..total).map(|_| vec![0.0; MAX_BLOCK]).collect();
        let mut ptrs: Vec<*mut f32> = data.iter_mut().map(|c| c.as_mut_ptr()).collect();
        let mut first = 0;
        let bufs = counts
            .iter()
            .map(|&n| {
                let buf = clap_audio_buffer {
                    data32: unsafe { ptrs.as_mut_ptr().add(first) },
                    data64: std::ptr::null_mut(),
                    channel_count: n,
                    latency: 0,
                    constant_mask: 0,
                };
                first += n as usize;
                buf
            })
            .collect();
        Self { counts, data, _ptrs: ptrs, bufs }
    }
}

struct EventList(Vec<clap_event_param_value>);

unsafe extern "C" fn events_size(list: *const clap_input_events) -> u32 {
    let list = &*((*list).ctx as *const EventList);
    list.0.len() as u32
}
unsafe extern "C" fn events_get(list: *const clap_input_events, index: u32) -> *const clap_event_header {
    let list = &*((*list).ctx as *const EventList);
    match list.0.get(index as usize) {
        Some(e) => &e.header,
        None => std::ptr::null(),
    }
}
unsafe extern "C" fn events_discard(_: *const clap_output_events, _: *const clap_event_header) -> bool {
    true
}

pub struct Plugin {
    pub name: String,
    pub id: String,
    pub params: Vec<Param>,
    /// Reported by the plugin once activated, in frames.
    pub latency: u32,
    plugin: *const clap_plugin,
    entry: *const clap_plugin_entry,
    host: *mut HostBox,
    ins: Ports,
    outs: Ports,
    events: Box<EventList>,
    in_events: clap_input_events,
    out_events: clap_output_events,
    active: bool,
    processing: bool,
    steady: i64,
    // Dropped last: the code everything above points into.
    _lib: libloading::Library,
}

// The plugin is driven from one thread at a time: main while the engine is stopped, the
// audio thread while it runs.
unsafe impl Send for Plugin {}

fn binary_path(path: &Path) -> PathBuf {
    if path.is_dir() {
        // A macOS bundle: Foo.clap/Contents/MacOS/Foo
        path.join("Contents/MacOS").join(path.file_stem().unwrap_or_default())
    } else {
        path.to_path_buf()
    }
}

unsafe fn string(p: *const c_char) -> String {
    if p.is_null() {
        String::new()
    } else {
        CStr::from_ptr(p).to_string_lossy().into_owned()
    }
}

impl Plugin {
    /// Loads the first plugin in a `.clap` bundle or library and queries its ports and
    /// parameters. Main thread.
    pub fn load(path: &Path) -> Result<Self, String> {
        unsafe {
            let lib = libloading::Library::new(binary_path(path)).map_err(|e| format!("{}: {e}", path.display()))?;
            let entry: *const clap_plugin_entry = *lib.get::<*const clap_plugin_entry>(b"clap_entry\0").map_err(|e| e.to_string())?;
            let c_path = CString::new(path.to_string_lossy().as_bytes()).map_err(|e| e.to_string())?;
            if !((*entry).init.ok_or("no init")?)(c_path.as_ptr()) {
                return Err("clap_entry.init failed".into());
            }
            let factory = ((*entry).get_factory.ok_or("no get_factory")?)(CLAP_PLUGIN_FACTORY_ID.as_ptr()) as *const clap_plugin_factory;
            if factory.is_null() || ((*factory).get_plugin_count.ok_or("no count")?)(factory) == 0 {
                return Err("no plugins in this file".into());
            }
            let desc = ((*factory).get_plugin_descriptor.ok_or("no descriptor")?)(factory, 0);
            let host = Box::into_raw(Box::new(HostBox {
                host: clap_host {
                    clap_version: CLAP_VERSION,
                    host_data: std::ptr::null_mut(),
                    name: c"Moody sound spike".as_ptr(),
                    vendor: c"Moody".as_ptr(),
                    url: c"".as_ptr(),
                    version: c"0.0.0".as_ptr(),
                    get_extension: Some(host_get_extension),
                    request_restart: Some(host_noop),
                    request_process: Some(host_noop),
                    request_callback: Some(host_request_callback),
                },
                wants_callback: AtomicBool::new(false),
            }));
            (*host).host.host_data = host as *mut c_void;
            let plugin = ((*factory).create_plugin.ok_or("no create_plugin")?)(factory, &(*host).host, (*desc).id);
            if plugin.is_null() || !((*plugin).init.ok_or("no plugin init")?)(plugin) {
                return Err("plugin failed to initialise".into());
            }

            let ext = |id: &CStr| ((*plugin).get_extension.unwrap())(plugin, id.as_ptr());
            let mut counts = [Vec::new(), Vec::new()];
            let ports = ext(CLAP_EXT_AUDIO_PORTS) as *const clap_plugin_audio_ports;
            if !ports.is_null() {
                for (side, is_input) in [(0, true), (1, false)] {
                    for index in 0..((*ports).count.unwrap())(plugin, is_input) {
                        let mut info: clap_audio_port_info = std::mem::zeroed();
                        if ((*ports).get.unwrap())(plugin, index, is_input, &mut info) {
                            counts[side].push(info.channel_count);
                        }
                    }
                }
            }
            let mut params = Vec::new();
            let pext = ext(CLAP_EXT_PARAMS) as *const clap_plugin_params;
            if !pext.is_null() {
                for index in 0..((*pext).count.unwrap())(plugin) {
                    let mut info: clap_param_info = std::mem::zeroed();
                    if ((*pext).get_info.unwrap())(plugin, index, &mut info) {
                        params.push(Param { id: info.id, name: string(info.name.as_ptr()), min: info.min_value, max: info.max_value, default: info.default_value });
                    }
                }
            }

            let [in_counts, out_counts] = counts;
            let mut events = Box::new(EventList(Vec::with_capacity(64)));
            let ctx = &mut *events as *mut EventList as *mut c_void;
            Ok(Self {
                name: string((*desc).name),
                id: string((*desc).id),
                params,
                latency: 0,
                plugin,
                entry,
                host,
                ins: Ports::new(in_counts),
                outs: Ports::new(out_counts),
                events,
                in_events: clap_input_events { ctx, size: Some(events_size), get: Some(events_get) },
                out_events: clap_output_events { ctx: std::ptr::null_mut(), try_push: Some(events_discard) },
                active: false,
                processing: false,
                steady: 0,
                _lib: lib,
            })
        }
    }

    pub fn describe(&self) -> String {
        format!("{} ({}), in {:?} out {:?}, {} params, latency {} frames", self.name, self.id, self.ins.counts, self.outs.counts, self.params.len(), self.latency)
    }

    /// (Re)prepares the plugin for a sample rate. Main thread, engine stopped.
    pub fn activate(&mut self, rate: f64) -> Result<(), String> {
        self.deactivate();
        unsafe {
            if !((*self.plugin).activate.ok_or("no activate")?)(self.plugin, rate, 1, MAX_BLOCK as u32) {
                return Err(format!("{} refused to activate at {rate} Hz", self.name));
            }
            self.active = true;
            let lat = ((*self.plugin).get_extension.unwrap())(self.plugin, CLAP_EXT_LATENCY.as_ptr()) as *const clap_plugin_latency;
            self.latency = if lat.is_null() { 0 } else { ((*lat).get.unwrap())(self.plugin) };
        }
        Ok(())
    }

    pub fn deactivate(&mut self) {
        unsafe {
            if self.processing {
                ((*self.plugin).stop_processing.unwrap())(self.plugin);
                self.processing = false;
            }
            if self.active {
                ((*self.plugin).deactivate.unwrap())(self.plugin);
                self.active = false;
            }
        }
    }

    /// Runs the plugin's main-thread callback if it asked for one.
    pub fn idle(&self) {
        unsafe {
            if (*self.host).wants_callback.swap(false, Relaxed) {
                ((*self.plugin).on_main_thread.unwrap())(self.plugin);
            }
        }
    }

    /// Queues a parameter value for the next block. Real-time safe.
    pub fn queue_param(&mut self, id: u32, value: f64) {
        if self.events.0.len() < self.events.0.capacity() {
            self.events.0.push(clap_event_param_value {
                header: clap_event_header {
                    size: std::mem::size_of::<clap_event_param_value>() as u32,
                    time: 0,
                    space_id: CLAP_CORE_EVENT_SPACE_ID,
                    type_: CLAP_EVENT_PARAM_VALUE,
                    flags: 0,
                },
                param_id: id,
                cookie: std::ptr::null_mut(),
                note_id: -1,
                port_index: -1,
                channel: -1,
                key: -1,
                value,
            });
        }
    }

    /// Processes one block in place (at most MAX_BLOCK frames). Audio thread.
    pub fn process(&mut self, l: &mut [f32], r: &mut [f32]) {
        let n = l.len();
        if !self.active || n > MAX_BLOCK || self.outs.counts.is_empty() {
            return;
        }
        unsafe {
            if !self.processing {
                self.processing = ((*self.plugin).start_processing.unwrap())(self.plugin);
                if !self.processing {
                    return;
                }
            }
            if let Some(&main) = self.ins.counts.first() {
                if main == 1 {
                    for i in 0..n {
                        self.ins.data[0][i] = 0.5 * (l[i] + r[i]);
                    }
                } else if main >= 2 {
                    self.ins.data[0][..n].copy_from_slice(l);
                    self.ins.data[1][..n].copy_from_slice(r);
                }
            }
            let process = clap_process {
                steady_time: self.steady,
                frames_count: n as u32,
                transport: std::ptr::null(),
                audio_inputs: self.ins.bufs.as_ptr(),
                audio_outputs: self.outs.bufs.as_mut_ptr(),
                audio_inputs_count: self.ins.bufs.len() as u32,
                audio_outputs_count: self.outs.bufs.len() as u32,
                in_events: &self.in_events,
                out_events: &self.out_events,
            };
            let status = ((*self.plugin).process.unwrap())(self.plugin, &process);
            self.events.0.clear();
            self.steady += n as i64;
            if status == CLAP_PROCESS_ERROR {
                return;
            }
            match self.outs.counts[0] {
                0 => {}
                1 => {
                    l.copy_from_slice(&self.outs.data[0][..n]);
                    r.copy_from_slice(&self.outs.data[0][..n]);
                }
                _ => {
                    l.copy_from_slice(&self.outs.data[0][..n]);
                    r.copy_from_slice(&self.outs.data[1][..n]);
                }
            }
        }
    }
}

impl Drop for Plugin {
    fn drop(&mut self) {
        self.deactivate();
        unsafe {
            ((*self.plugin).destroy.unwrap())(self.plugin);
            if let Some(deinit) = (*self.entry).deinit {
                deinit();
            }
            drop(Box::from_raw(self.host));
        }
    }
}

/// The test plugin that is built with this crate, next to the running executable.
pub fn builtin_path() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let name = libloading::library_filename("moody_sound_spike");
    exe.ancestors().skip(1).take(2).map(|dir| dir.join(&name)).find(|p| p.exists())
}
