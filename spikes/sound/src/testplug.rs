//! "Moody Test Gain": the smallest useful CLAP plugin, exported from this crate's cdylib so
//! the host can be tested without anything installed. Stereo in, stereo out, one parameter.

use clap_sys::entry::clap_plugin_entry;
use clap_sys::events::*;
use clap_sys::ext::audio_ports::*;
use clap_sys::ext::params::*;
use clap_sys::factory::plugin_factory::{clap_plugin_factory, CLAP_PLUGIN_FACTORY_ID};
use clap_sys::host::clap_host;
use clap_sys::id::CLAP_INVALID_ID;
use clap_sys::plugin::{clap_plugin, clap_plugin_descriptor};
use clap_sys::process::{clap_process, clap_process_status, CLAP_PROCESS_CONTINUE};
use clap_sys::version::CLAP_VERSION;
use std::ffi::{c_char, c_void, CStr};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

pub const GAIN_PARAM: u32 = 0;

struct Features([*const c_char; 3]);
unsafe impl Sync for Features {}
static FEATURES: Features = Features([c"audio-effect".as_ptr(), c"utility".as_ptr(), std::ptr::null()]);

static DESCRIPTOR: clap_plugin_descriptor = clap_plugin_descriptor {
    clap_version: CLAP_VERSION,
    id: c"audio.moody.test-gain".as_ptr(),
    name: c"Moody Test Gain".as_ptr(),
    vendor: c"Moody".as_ptr(),
    url: c"".as_ptr(),
    manual_url: c"".as_ptr(),
    support_url: c"".as_ptr(),
    version: c"0.0.0".as_ptr(),
    description: c"Gain, for testing the host".as_ptr(),
    features: FEATURES.0.as_ptr(),
};

#[repr(C)]
struct Gain {
    plugin: clap_plugin,
    gain: AtomicU64,
}

unsafe fn this<'a>(plugin: *const clap_plugin) -> &'a Gain {
    &*((*plugin).plugin_data as *const Gain)
}

unsafe extern "C" fn init(_: *const clap_plugin) -> bool {
    true
}
unsafe extern "C" fn destroy(plugin: *const clap_plugin) {
    drop(Box::from_raw((*plugin).plugin_data as *mut Gain));
}
unsafe extern "C" fn activate(_: *const clap_plugin, _: f64, _: u32, _: u32) -> bool {
    true
}
unsafe extern "C" fn nothing(_: *const clap_plugin) {}
unsafe extern "C" fn start_processing(_: *const clap_plugin) -> bool {
    true
}

unsafe fn read_events(gain: &Gain, events: *const clap_input_events) {
    if events.is_null() {
        return;
    }
    for i in 0..((*events).size.unwrap())(events) {
        let header = ((*events).get.unwrap())(events, i);
        if (*header).space_id == CLAP_CORE_EVENT_SPACE_ID && (*header).type_ == CLAP_EVENT_PARAM_VALUE {
            let e = &*(header as *const clap_event_param_value);
            if e.param_id == GAIN_PARAM {
                gain.gain.store(e.value.to_bits(), Relaxed);
            }
        }
    }
}

unsafe extern "C" fn process(plugin: *const clap_plugin, p: *const clap_process) -> clap_process_status {
    let gain = this(plugin);
    let p = &*p;
    read_events(gain, p.in_events);
    let g = f64::from_bits(gain.gain.load(Relaxed)) as f32;
    if p.audio_inputs_count > 0 && p.audio_outputs_count > 0 {
        let (input, output) = (&*p.audio_inputs, &*p.audio_outputs);
        for c in 0..input.channel_count.min(output.channel_count) as usize {
            let src = std::slice::from_raw_parts(*input.data32.add(c), p.frames_count as usize);
            let dst = std::slice::from_raw_parts_mut(*output.data32.add(c), p.frames_count as usize);
            for (d, s) in dst.iter_mut().zip(src) {
                *d = s * g;
            }
        }
    }
    CLAP_PROCESS_CONTINUE
}

unsafe extern "C" fn get_extension(_: *const clap_plugin, id: *const c_char) -> *const c_void {
    let id = CStr::from_ptr(id);
    if id == CLAP_EXT_PARAMS {
        &PARAMS as *const _ as *const c_void
    } else if id == CLAP_EXT_AUDIO_PORTS {
        &PORTS as *const _ as *const c_void
    } else {
        std::ptr::null()
    }
}

fn copy_name(dst: &mut [c_char], name: &CStr) {
    for (d, s) in dst.iter_mut().zip(name.to_bytes_with_nul()) {
        *d = *s as c_char;
    }
}

unsafe extern "C" fn ports_count(_: *const clap_plugin, _: bool) -> u32 {
    1
}
unsafe extern "C" fn ports_get(_: *const clap_plugin, index: u32, _: bool, info: *mut clap_audio_port_info) -> bool {
    if index != 0 {
        return false;
    }
    let info = &mut *info;
    info.id = 0;
    copy_name(&mut info.name, c"main");
    info.flags = CLAP_AUDIO_PORT_IS_MAIN;
    info.channel_count = 2;
    info.port_type = CLAP_PORT_STEREO.as_ptr();
    info.in_place_pair = CLAP_INVALID_ID;
    true
}
static PORTS: clap_plugin_audio_ports = clap_plugin_audio_ports { count: Some(ports_count), get: Some(ports_get) };

unsafe extern "C" fn params_count(_: *const clap_plugin) -> u32 {
    1
}
unsafe extern "C" fn params_info(_: *const clap_plugin, index: u32, info: *mut clap_param_info) -> bool {
    if index != 0 {
        return false;
    }
    let info = &mut *info;
    info.id = GAIN_PARAM;
    info.flags = CLAP_PARAM_IS_AUTOMATABLE;
    info.cookie = std::ptr::null_mut();
    copy_name(&mut info.name, c"Gain");
    info.module[0] = 0;
    info.min_value = 0.0;
    info.max_value = 2.0;
    info.default_value = 1.0;
    true
}
unsafe extern "C" fn params_value(plugin: *const clap_plugin, id: u32, out: *mut f64) -> bool {
    if id != GAIN_PARAM {
        return false;
    }
    *out = f64::from_bits(this(plugin).gain.load(Relaxed));
    true
}
unsafe extern "C" fn params_to_text(_: *const clap_plugin, _: u32, value: f64, out: *mut c_char, capacity: u32) -> bool {
    let text = format!("{value:.2}\0");
    if text.len() > capacity as usize {
        return false;
    }
    std::ptr::copy_nonoverlapping(text.as_ptr() as *const c_char, out, text.len());
    true
}
unsafe extern "C" fn params_from_text(_: *const clap_plugin, _: u32, text: *const c_char, out: *mut f64) -> bool {
    match CStr::from_ptr(text).to_str().ok().and_then(|s| s.trim().parse().ok()) {
        Some(v) => {
            *out = v;
            true
        }
        None => false,
    }
}
unsafe extern "C" fn params_flush(plugin: *const clap_plugin, input: *const clap_input_events, _: *const clap_output_events) {
    read_events(this(plugin), input);
}
static PARAMS: clap_plugin_params = clap_plugin_params {
    count: Some(params_count),
    get_info: Some(params_info),
    get_value: Some(params_value),
    value_to_text: Some(params_to_text),
    text_to_value: Some(params_from_text),
    flush: Some(params_flush),
};

unsafe extern "C" fn factory_count(_: *const clap_plugin_factory) -> u32 {
    1
}
unsafe extern "C" fn factory_descriptor(_: *const clap_plugin_factory, index: u32) -> *const clap_plugin_descriptor {
    if index == 0 {
        &DESCRIPTOR
    } else {
        std::ptr::null()
    }
}
unsafe extern "C" fn factory_create(_: *const clap_plugin_factory, _: *const clap_host, id: *const c_char) -> *const clap_plugin {
    if CStr::from_ptr(id) != CStr::from_ptr(DESCRIPTOR.id) {
        return std::ptr::null();
    }
    let gain = Box::into_raw(Box::new(Gain {
        plugin: clap_plugin {
            desc: &DESCRIPTOR,
            plugin_data: std::ptr::null_mut(),
            init: Some(init),
            destroy: Some(destroy),
            activate: Some(activate),
            deactivate: Some(nothing),
            start_processing: Some(start_processing),
            stop_processing: Some(nothing),
            reset: Some(nothing),
            process: Some(process),
            get_extension: Some(get_extension),
            on_main_thread: Some(nothing),
        },
        gain: AtomicU64::new(1.0f64.to_bits()),
    }));
    (*gain).plugin.plugin_data = gain as *mut c_void;
    &(*gain).plugin
}
static FACTORY: clap_plugin_factory = clap_plugin_factory {
    get_plugin_count: Some(factory_count),
    get_plugin_descriptor: Some(factory_descriptor),
    create_plugin: Some(factory_create),
};

unsafe extern "C" fn entry_init(_: *const c_char) -> bool {
    true
}
unsafe extern "C" fn entry_deinit() {}
unsafe extern "C" fn entry_factory(id: *const c_char) -> *const c_void {
    if CStr::from_ptr(id) == CLAP_PLUGIN_FACTORY_ID {
        &FACTORY as *const _ as *const c_void
    } else {
        std::ptr::null()
    }
}

#[no_mangle]
#[used]
#[allow(non_upper_case_globals)]
pub static clap_entry: clap_plugin_entry = clap_plugin_entry {
    clap_version: CLAP_VERSION,
    init: Some(entry_init),
    deinit: Some(entry_deinit),
    get_factory: Some(entry_factory),
};
