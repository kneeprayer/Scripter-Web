//! Self-contained macOS CoreAudio Process Tap & cpal loopback capture for `scripter-web`.

use std::ffi::c_void;
use std::ptr;
use std::sync::mpsc::SyncSender;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, Stream};
use objc2::msg_send;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Bool};
use objc2_foundation::{NSArray, NSDictionary, NSNumber, NSString, NSUUID};
use serde::Serialize;

pub const TARGET_SAMPLE_RATE: u32 = 16_000;
const CHUNK_SAMPLES: usize = 1_600; // 100ms at 16kHz

type AudioObjectID = u32;
type AudioDeviceIOProcID = *mut c_void;
type OSStatus = i32;

const K_AUDIO_OBJECT_SYSTEM_OBJECT: AudioObjectID = 1;
const K_AUDIO_OBJECT_PROPERTY_SCOPE_GLOBAL: u32 = u32::from_be_bytes(*b"glob");
const K_AUDIO_OBJECT_PROPERTY_SCOPE_INPUT: u32 = u32::from_be_bytes(*b"inpt");
const K_AUDIO_OBJECT_PROPERTY_SCOPE_OUTPUT: u32 = u32::from_be_bytes(*b"outp");
const K_AUDIO_OBJECT_PROPERTY_ELEMENT_MAIN: u32 = 0;

const K_AUDIO_HARDWARE_PROPERTY_DEVICES: u32 = u32::from_be_bytes(*b"dev#");
const K_AUDIO_OBJECT_PROPERTY_NAME: u32 = u32::from_be_bytes(*b"lnam");
const K_AUDIO_DEVICE_PROPERTY_DEVICE_UID: u32 = u32::from_be_bytes(*b"uid ");
const K_AUDIO_DEVICE_PROPERTY_STREAMS: u32 = u32::from_be_bytes(*b"stm#");
const K_AUDIO_DEVICE_PROPERTY_STREAM_FORMAT: u32 = u32::from_be_bytes(*b"sfmt");
const K_AUDIO_TAP_PROPERTY_FORMAT: u32 = u32::from_be_bytes(*b"tfmt");

#[repr(C)]
#[derive(Clone, Copy)]
struct AudioObjectPropertyAddress {
    m_selector: u32,
    m_scope: u32,
    m_element: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct AudioStreamBasicDescription {
    m_sample_rate: f64,
    m_format_id: u32,
    m_format_flags: u32,
    m_bytes_per_packet: u32,
    m_frames_per_packet: u32,
    m_bytes_per_frame: u32,
    m_channels_per_frame: u32,
    m_bits_per_channel: u32,
    m_reserved: u32,
}

#[repr(C)]
struct AudioBuffer {
    m_number_channels: u32,
    m_data_byte_size: u32,
    m_data: *mut c_void,
}

#[repr(C)]
struct AudioBufferList {
    m_number_buffers: u32,
    m_buffers: [AudioBuffer; 1],
}

type AudioDeviceIOProc = unsafe extern "C" fn(
    in_device: AudioObjectID,
    in_now: *const c_void,
    in_input_data: *const AudioBufferList,
    in_input_time: *const c_void,
    out_output_data: *mut AudioBufferList,
    in_output_time: *const c_void,
    in_client_data: *mut c_void,
) -> OSStatus;

#[link(name = "CoreAudio", kind = "framework")]
unsafe extern "C" {
    fn AudioObjectGetPropertyDataSize(
        in_object_id: AudioObjectID,
        in_address: *const AudioObjectPropertyAddress,
        in_qualifier_data_size: u32,
        in_qualifier_data: *const c_void,
        out_data_size: *mut u32,
    ) -> OSStatus;

    fn AudioObjectGetPropertyData(
        in_object_id: AudioObjectID,
        in_address: *const AudioObjectPropertyAddress,
        in_qualifier_data_size: u32,
        in_qualifier_data: *const c_void,
        io_data_size: *mut u32,
        out_data: *mut c_void,
    ) -> OSStatus;

    fn AudioHardwareCreateProcessTap(
        in_description: *mut AnyObject,
        out_tap_id: *mut AudioObjectID,
    ) -> OSStatus;

    fn AudioHardwareDestroyProcessTap(in_tap_id: AudioObjectID) -> OSStatus;

    fn AudioHardwareCreateAggregateDevice(
        in_description: *const c_void,
        out_device_id: *mut AudioObjectID,
    ) -> OSStatus;

    fn AudioHardwareDestroyAggregateDevice(in_device_id: AudioObjectID) -> OSStatus;

    fn AudioDeviceCreateIOProcID(
        in_device: AudioObjectID,
        in_proc: AudioDeviceIOProc,
        in_client_data: *mut c_void,
        out_io_proc_id: *mut AudioDeviceIOProcID,
    ) -> OSStatus;

    fn AudioDeviceDestroyIOProcID(
        in_device: AudioObjectID,
        in_io_proc_id: AudioDeviceIOProcID,
    ) -> OSStatus;

    fn AudioDeviceStart(
        in_device: AudioObjectID,
        in_proc_id: AudioDeviceIOProcID,
    ) -> OSStatus;

    fn AudioDeviceStop(
        in_device: AudioObjectID,
        in_proc_id: AudioDeviceIOProcID,
    ) -> OSStatus;
}

#[derive(Debug, Clone, Serialize)]
pub struct LoopbackDeviceOption {
    pub id: String,
    pub label: String,
}

pub fn list_loopback_devices() -> Vec<LoopbackDeviceOption> {
    let mut out = vec![LoopbackDeviceOption {
        id: "system".to_owned(),
        label: "전체 시스템 오디오 (macOS 내장 루프백)".to_owned(),
    }];

    for (uid, name) in list_coreaudio_output_devices() {
        if name.contains("Scripter Loopback") {
            continue;
        }
        out.push(LoopbackDeviceOption {
            id: format!("output:{uid}"),
            label: format!("출력 루프백 · {name}"),
        });
    }

    if let Ok(devs) = cpal::default_host().input_devices() {
        for dev in devs {
            if let Ok(name) = dev.name() {
                let lower = name.to_ascii_lowercase();
                let is_virtual_or_iface = lower.contains("blackhole")
                    || lower.contains("loopback")
                    || lower.contains("soundflower")
                    || lower.contains("vb-cable")
                    || lower.contains("virtual")
                    || lower.contains("aggregate")
                    || lower.contains("e4x4")
                    || lower.contains("scarlett")
                    || lower.contains("audient")
                    || lower.contains("motu")
                    || lower.contains("rme");
                if is_virtual_or_iface && !name.contains("Scripter Loopback") {
                    out.push(LoopbackDeviceOption {
                        id: format!("input:{name}"),
                        label: format!("입력 루프백 장치 · {name}"),
                    });
                }
            }
        }
    }

    out
}

pub enum LoopbackCapture {
    ProcessTap { _tap: ProcessTapCapture },
    InputDevice { _stream: Stream },
}

// SAFETY: LoopbackCapture owns CoreAudio/cpal handles dropped on stop.
unsafe impl Send for LoopbackCapture {}

impl LoopbackCapture {
    pub fn start(loopback_device: &str, tx: SyncSender<Vec<u8>>) -> Result<Self, String> {
        if let Some(uid) = loopback_device.strip_prefix("output:") {
            Ok(Self::ProcessTap {
                _tap: ProcessTapCapture::start(Some(uid), tx)?,
            })
        } else if let Some(input_name) = loopback_device.strip_prefix("input:") {
            Ok(Self::InputDevice {
                _stream: start_cpal_input(input_name, tx)?,
            })
        } else {
            Ok(Self::ProcessTap {
                _tap: ProcessTapCapture::start(None, tx)?,
            })
        }
    }
}

pub fn mix_pcm_chunks(a: &[u8], b: &[u8]) -> Vec<u8> {
    let n = a.len().max(b.len());
    let mut out = Vec::with_capacity(n);
    for i in (0..n).step_by(2) {
        let sa = if i + 1 < a.len() {
            i16::from_le_bytes([a[i], a[i + 1]]) as i32
        } else {
            0
        };
        let sb = if i + 1 < b.len() {
            i16::from_le_bytes([b[i], b[i + 1]]) as i32
        } else {
            0
        };
        let sum = (sa + sb).clamp(i16::MIN as i32, i16::MAX as i32) as i16;
        out.extend_from_slice(&sum.to_le_bytes());
    }
    out
}

fn start_cpal_input(device_name: &str, chunk_tx: SyncSender<Vec<u8>>) -> Result<Stream, String> {
    let host = cpal::default_host();
    let device = host
        .input_devices()
        .ok()
        .and_then(|mut devs| devs.find(|d| d.name().ok().as_deref() == Some(device_name)))
        .ok_or_else(|| format!("루프백 입력 장치를 찾을 수 없습니다 ({device_name})"))?;

    let supported = device
        .default_input_config()
        .map_err(|e| format!("오디오 설정 조회 실패: {e}"))?;
    let sample_format = supported.sample_format();
    let config: cpal::StreamConfig = supported.into();
    let channels = (config.channels as usize).max(1);
    let in_rate = config.sample_rate.0.max(1);

    let mut resampler = LinearResampler::new(in_rate, TARGET_SAMPLE_RATE);
    let mut pending: Vec<i16> = Vec::with_capacity(CHUNK_SAMPLES * 2);
    let err_fn = |e| eprintln!("scripter-web loopback cpal error: {e}");

    let stream = match sample_format {
        SampleFormat::F32 => device
            .build_input_stream(
                &config,
                move |data: &[f32], _| {
                    push_mono_samples(
                        data.chunks(channels)
                            .map(|f| f.iter().copied().sum::<f32>() / channels.max(1) as f32),
                        &mut resampler,
                        &mut pending,
                        &chunk_tx,
                    );
                },
                err_fn,
                None,
            )
            .map_err(|e| format!("루프백 스트림 생성 실패: {e}"))?,
        SampleFormat::I16 => device
            .build_input_stream(
                &config,
                move |data: &[i16], _| {
                    push_mono_samples(
                        data.chunks(channels).map(|f| {
                            f.iter().map(|&s| s as f32 / 32768.0).sum::<f32>()
                                / channels.max(1) as f32
                        }),
                        &mut resampler,
                        &mut pending,
                        &chunk_tx,
                    );
                },
                err_fn,
                None,
            )
            .map_err(|e| format!("루프백 스트림 생성 실패: {e}"))?,
        SampleFormat::U16 => device
            .build_input_stream(
                &config,
                move |data: &[u16], _| {
                    push_mono_samples(
                        data.chunks(channels).map(|f| {
                            f.iter()
                                .map(|&s| (s as f32 - 32768.0) / 32768.0)
                                .sum::<f32>()
                                / channels.max(1) as f32
                        }),
                        &mut resampler,
                        &mut pending,
                        &chunk_tx,
                    );
                },
                err_fn,
                None,
            )
            .map_err(|e| format!("루프백 스트림 생성 실패: {e}"))?,
        other => return Err(format!("지원하지 않는 오디오 포맷: {other:?}")),
    };
    stream
        .play()
        .map_err(|e| format!("루프백 스트림 시작 실패: {e}"))?;
    Ok(stream)
}

fn list_coreaudio_output_devices() -> Vec<(String, String)> {
    let mut result = Vec::new();
    let addr = AudioObjectPropertyAddress {
        m_selector: K_AUDIO_HARDWARE_PROPERTY_DEVICES,
        m_scope: K_AUDIO_OBJECT_PROPERTY_SCOPE_GLOBAL,
        m_element: K_AUDIO_OBJECT_PROPERTY_ELEMENT_MAIN,
    };

    let mut data_size: u32 = 0;
    if unsafe {
        AudioObjectGetPropertyDataSize(
            K_AUDIO_OBJECT_SYSTEM_OBJECT,
            &addr,
            0,
            ptr::null(),
            &mut data_size,
        )
    } != 0
        || data_size == 0
    {
        return result;
    }

    let count = data_size as usize / std::mem::size_of::<AudioObjectID>();
    let mut ids = vec![0u32; count];
    if unsafe {
        AudioObjectGetPropertyData(
            K_AUDIO_OBJECT_SYSTEM_OBJECT,
            &addr,
            0,
            ptr::null(),
            &mut data_size,
            ids.as_mut_ptr().cast(),
        )
    } != 0
    {
        return result;
    }

    for dev_id in ids {
        if !device_has_output_streams(dev_id) {
            continue;
        }
        let Some(uid) = get_device_string_prop(dev_id, K_AUDIO_DEVICE_PROPERTY_DEVICE_UID) else {
            continue;
        };
        let name = get_device_string_prop(dev_id, K_AUDIO_OBJECT_PROPERTY_NAME)
            .unwrap_or_else(|| uid.clone());
        result.push((uid, name));
    }
    result
}

fn device_has_output_streams(dev_id: AudioObjectID) -> bool {
    let addr = AudioObjectPropertyAddress {
        m_selector: K_AUDIO_DEVICE_PROPERTY_STREAMS,
        m_scope: K_AUDIO_OBJECT_PROPERTY_SCOPE_OUTPUT,
        m_element: K_AUDIO_OBJECT_PROPERTY_ELEMENT_MAIN,
    };
    let mut size: u32 = 0;
    unsafe { AudioObjectGetPropertyDataSize(dev_id, &addr, 0, ptr::null(), &mut size) == 0 && size > 0 }
}

fn get_device_string_prop(dev_id: AudioObjectID, selector: u32) -> Option<String> {
    let addr = AudioObjectPropertyAddress {
        m_selector: selector,
        m_scope: K_AUDIO_OBJECT_PROPERTY_SCOPE_GLOBAL,
        m_element: K_AUDIO_OBJECT_PROPERTY_ELEMENT_MAIN,
    };
    let mut raw: *mut NSString = ptr::null_mut();
    let mut size = std::mem::size_of::<*mut NSString>() as u32;
    let status = unsafe {
        AudioObjectGetPropertyData(
            dev_id,
            &addr,
            0,
            ptr::null(),
            &mut size,
            (&mut raw as *mut *mut NSString).cast(),
        )
    };
    if status != 0 || raw.is_null() {
        return None;
    }
    let ns = unsafe { Retained::from_raw(raw)? };
    Some(ns.to_string())
}

struct TapCallbackCtx {
    resampler: LinearResampler,
    pending: Vec<i16>,
    tx: SyncSender<Vec<u8>>,
}

unsafe extern "C" fn tap_io_proc(
    _in_device: AudioObjectID,
    _in_now: *const c_void,
    in_input_data: *const AudioBufferList,
    _in_input_time: *const c_void,
    _out_output_data: *mut AudioBufferList,
    _in_output_time: *const c_void,
    in_client_data: *mut c_void,
) -> OSStatus {
    if in_input_data.is_null() || in_client_data.is_null() {
        return 0;
    }
    let ctx = unsafe { &mut *(in_client_data as *mut TapCallbackCtx) };
    // Read m_number_buffers and m_buffers directly from the raw pointer to preserve
    // multi-element provenance across flexible-array AudioBufferList without creating `&AudioBufferList`.
    let num_bufs = unsafe { ptr::addr_of!((*in_input_data).m_number_buffers).read() } as usize;
    if num_bufs == 0 {
        return 0;
    }
    let bufs_ptr = unsafe { ptr::addr_of!((*in_input_data).m_buffers).cast::<AudioBuffer>() };
    let bufs = unsafe { std::slice::from_raw_parts(bufs_ptr, num_bufs) };

    if num_bufs == 1 {
        let buf = &bufs[0];
        if buf.m_data.is_null() || buf.m_data_byte_size == 0 {
            return 0;
        }
        let channels = (buf.m_number_channels as usize).max(1);
        let sample_count = buf.m_data_byte_size as usize / std::mem::size_of::<f32>();
        let samples = unsafe { std::slice::from_raw_parts(buf.m_data as *const f32, sample_count) };
        let mono = samples
            .chunks(channels)
            .map(|frame| frame.iter().copied().sum::<f32>() / channels as f32);
        push_mono_samples(mono, &mut ctx.resampler, &mut ctx.pending, &ctx.tx);
    } else {
        let first = &bufs[0];
        if first.m_data.is_null() || first.m_data_byte_size == 0 {
            return 0;
        }
        let frames = first.m_data_byte_size as usize / std::mem::size_of::<f32>();
        let mut chan_slices: [&[f32]; 16] = [&[]; 16];
        let mut ch_len = 0usize;
        for b in bufs {
            if ch_len >= chan_slices.len() {
                break;
            }
            if !b.m_data.is_null() && b.m_data_byte_size >= first.m_data_byte_size {
                chan_slices[ch_len] =
                    unsafe { std::slice::from_raw_parts(b.m_data as *const f32, frames) };
                ch_len += 1;
            }
        }
        if ch_len == 0 {
            return 0;
        }
        let active = &chan_slices[..ch_len];
        let ch_count = ch_len as f32;
        let mono = (0..frames).map(|i| {
            let mut sum = 0.0f32;
            for s in active {
                sum += s[i];
            }
            sum / ch_count
        });
        push_mono_samples(mono, &mut ctx.resampler, &mut ctx.pending, &ctx.tx);
    }
    0
}

pub struct ProcessTapCapture {
    tap_id: AudioObjectID,
    agg_device_id: AudioObjectID,
    io_proc_id: AudioDeviceIOProcID,
    ctx_ptr: *mut TapCallbackCtx,
}

unsafe impl Send for ProcessTapCapture {}

impl ProcessTapCapture {
    pub fn start(output_device_uid: Option<&str>, chunk_tx: SyncSender<Vec<u8>>) -> Result<Self, String> {
        let tap_cls = AnyClass::get(c"CATapDescription").ok_or_else(|| {
            "이 macOS 버전에서는 CoreAudio Process Tap(macOS 14.2+)을 사용할 수 없습니다".to_owned()
        })?;

        let desc: Retained<AnyObject> = unsafe {
            let alloc: *mut AnyObject = msg_send![tap_cls, alloc];
            let empty_procs: Retained<NSArray<NSNumber>> = NSArray::new();
            let obj: *mut AnyObject = if let Some(uid) = output_device_uid {
                let uid_ns = NSString::from_str(uid);
                msg_send![
                    alloc,
                    initExcludingProcesses: &*empty_procs,
                    andDeviceUID: &*uid_ns,
                    withStream: 0_isize
                ]
            } else {
                msg_send![alloc, initMonoGlobalTapButExcludeProcesses: &*empty_procs]
            };
            Retained::from_raw(obj)
                .ok_or_else(|| "CATapDescription 생성에 실패했습니다".to_owned())?
        };

        unsafe {
            let name_ns = NSString::from_str("Scripter Loopback");
            let _: () = msg_send![&*desc, setName: &*name_ns];
            let _: () = msg_send![&*desc, setMuteBehavior: 0_isize];
            let _: () = msg_send![&*desc, setPrivate: Bool::YES];
        }

        let mut tap_id: AudioObjectID = 0;
        let status = unsafe {
            AudioHardwareCreateProcessTap(Retained::as_ptr(&desc) as *mut AnyObject, &mut tap_id)
        };
        if status != 0 || tap_id == 0 {
            return Err(format!(
                "시스템 오디오 루프백 생성 실패 (OSStatus={status}). macOS 시스템 오디오 녹음 권한을 확인해 주세요."
            ));
        }

        let tap_uuid_str: Retained<NSString> = unsafe {
            let uuid: Retained<AnyObject> = msg_send![&*desc, UUID];
            msg_send![&*uuid, UUIDString]
        };

        let mut asbd = AudioStreamBasicDescription::default();
        let mut fmt_size = std::mem::size_of::<AudioStreamBasicDescription>() as u32;
        let fmt_addr = AudioObjectPropertyAddress {
            m_selector: K_AUDIO_TAP_PROPERTY_FORMAT,
            m_scope: K_AUDIO_OBJECT_PROPERTY_SCOPE_GLOBAL,
            m_element: K_AUDIO_OBJECT_PROPERTY_ELEMENT_MAIN,
        };
        let fmt_status = unsafe {
            AudioObjectGetPropertyData(
                tap_id,
                &fmt_addr,
                0,
                ptr::null(),
                &mut fmt_size,
                (&mut asbd as *mut AudioStreamBasicDescription).cast(),
            )
        };
        let mut sample_rate = if fmt_status == 0 && asbd.m_sample_rate > 1000.0 {
            asbd.m_sample_rate.round() as u32
        } else {
            48_000
        };

        let agg_uid = NSUUID::new().UUIDString();
        let agg_name = NSString::from_str("Scripter Loopback");
        let num_true = NSNumber::new_bool(true);
        let k_uid = NSString::from_str("uid");
        let k_name = NSString::from_str("name");
        let k_private = NSString::from_str("private");
        let k_taps = NSString::from_str("taps");
        let k_tap_autostart = NSString::from_str("tapautostart");
        let k_drift = NSString::from_str("drift");

        let sub_tap_dict: Retained<NSDictionary<NSString, AnyObject>> = unsafe {
            let keys: [&NSString; 2] = [&k_uid, &k_drift];
            let vals: [&AnyObject; 2] = [
                &*(&*tap_uuid_str as *const NSString as *const AnyObject),
                &*(&*num_true as *const NSNumber as *const AnyObject),
            ];
            NSDictionary::from_slices(&keys, &vals)
        };
        let tap_list: Retained<NSArray<AnyObject>> = unsafe {
            let items: [&AnyObject; 1] = [
                &*(&*sub_tap_dict as *const NSDictionary<NSString, AnyObject> as *const AnyObject),
            ];
            NSArray::from_slice(&items)
        };
        let agg_dict: Retained<NSDictionary<NSString, AnyObject>> = unsafe {
            let keys: [&NSString; 5] = [&k_name, &k_uid, &k_private, &k_tap_autostart, &k_taps];
            let vals: [&AnyObject; 5] = [
                &*(&*agg_name as *const NSString as *const AnyObject),
                &*(&*agg_uid as *const NSString as *const AnyObject),
                &*(&*num_true as *const NSNumber as *const AnyObject),
                &*(&*num_true as *const NSNumber as *const AnyObject),
                &*(&*tap_list as *const NSArray<AnyObject> as *const AnyObject),
            ];
            NSDictionary::from_slices(&keys, &vals)
        };

        let mut agg_device_id: AudioObjectID = 0;
        let status = unsafe {
            AudioHardwareCreateAggregateDevice(
                Retained::as_ptr(&agg_dict).cast(),
                &mut agg_device_id,
            )
        };
        if status != 0 || agg_device_id == 0 {
            unsafe {
                let _ = AudioHardwareDestroyProcessTap(tap_id);
            }
            return Err(format!("루프백 통합 오디오 장치 생성 실패 (OSStatus={status})"));
        }

        let mut dev_asbd = AudioStreamBasicDescription::default();
        let mut dev_fmt_size = std::mem::size_of::<AudioStreamBasicDescription>() as u32;
        let dev_fmt_addr = AudioObjectPropertyAddress {
            m_selector: K_AUDIO_DEVICE_PROPERTY_STREAM_FORMAT,
            m_scope: K_AUDIO_OBJECT_PROPERTY_SCOPE_INPUT,
            m_element: K_AUDIO_OBJECT_PROPERTY_ELEMENT_MAIN,
        };
        if unsafe {
            AudioObjectGetPropertyData(
                agg_device_id,
                &dev_fmt_addr,
                0,
                ptr::null(),
                &mut dev_fmt_size,
                (&mut dev_asbd as *mut AudioStreamBasicDescription).cast(),
            )
        } == 0
            && dev_asbd.m_sample_rate > 1000.0
        {
            sample_rate = dev_asbd.m_sample_rate.round() as u32;
        }

        let ctx = Box::new(TapCallbackCtx {
            resampler: LinearResampler::new(sample_rate, TARGET_SAMPLE_RATE),
            pending: Vec::with_capacity(CHUNK_SAMPLES * 2),
            tx: chunk_tx,
        });
        let ctx_ptr = Box::into_raw(ctx);

        let mut io_proc_id: AudioDeviceIOProcID = ptr::null_mut();
        let status = unsafe {
            AudioDeviceCreateIOProcID(agg_device_id, tap_io_proc, ctx_ptr.cast(), &mut io_proc_id)
        };
        if status != 0 || io_proc_id.is_null() {
            unsafe {
                let _ = Box::from_raw(ctx_ptr);
                let _ = AudioHardwareDestroyAggregateDevice(agg_device_id);
                let _ = AudioHardwareDestroyProcessTap(tap_id);
            }
            return Err(format!("루프백 IOProc 등록 실패 (OSStatus={status})"));
        }

        let status = unsafe { AudioDeviceStart(agg_device_id, io_proc_id) };
        if status != 0 {
            unsafe {
                let _ = AudioDeviceDestroyIOProcID(agg_device_id, io_proc_id);
                let _ = Box::from_raw(ctx_ptr);
                let _ = AudioHardwareDestroyAggregateDevice(agg_device_id);
                let _ = AudioHardwareDestroyProcessTap(tap_id);
            }
            return Err(format!("루프백 오디오 캡처 시작 실패 (OSStatus={status})"));
        }

        Ok(Self {
            tap_id,
            agg_device_id,
            io_proc_id,
            ctx_ptr,
        })
    }
}

impl Drop for ProcessTapCapture {
    fn drop(&mut self) {
        unsafe {
            let _ = AudioDeviceStop(self.agg_device_id, self.io_proc_id);
            let _ = AudioDeviceDestroyIOProcID(self.agg_device_id, self.io_proc_id);
            let _ = AudioHardwareDestroyAggregateDevice(self.agg_device_id);
            let _ = AudioHardwareDestroyProcessTap(self.tap_id);
            let _ = Box::from_raw(self.ctx_ptr);
        }
    }
}

fn push_mono_samples(
    mono: impl Iterator<Item = f32>,
    resampler: &mut LinearResampler,
    pending: &mut Vec<i16>,
    tx: &SyncSender<Vec<u8>>,
) {
    resampler.process(mono, |s| {
        let i = (s.clamp(-1.0, 1.0) * 32767.0) as i16;
        pending.push(i);
    });
    while pending.len() >= CHUNK_SAMPLES {
        let mut bytes = Vec::with_capacity(CHUNK_SAMPLES * 2);
        for s in pending.drain(..CHUNK_SAMPLES) {
            bytes.extend_from_slice(&s.to_le_bytes());
        }
        // Non-blocking send: drop chunk on backpressure rather than stalling CoreAudio RT thread
        let _ = tx.try_send(bytes);
    }
}

struct LinearResampler {
    ratio: f64,
    phase: f64,
    prev: f32,
    has_prev: bool,
}

impl LinearResampler {
    fn new(in_rate: u32, out_rate: u32) -> Self {
        Self {
            ratio: f64::from(in_rate.max(1)) / f64::from(out_rate.max(1)),
            phase: 0.0,
            prev: 0.0,
            has_prev: false,
        }
    }

    fn process(&mut self, samples: impl Iterator<Item = f32>, mut emit: impl FnMut(f32)) {
        for cur in samples {
            if !self.has_prev {
                self.prev = cur;
                self.has_prev = true;
                emit(cur);
                self.phase += self.ratio;
                continue;
            }
            while self.phase < 1.0 {
                let t = self.phase as f32;
                emit(self.prev + (cur - self.prev) * t);
                self.phase += self.ratio;
            }
            self.phase -= 1.0;
            self.prev = cur;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resampler_downsamples_48k_to_16k_and_guards_zero_rate() {
        let mut rs = LinearResampler::new(48_000, 16_000);
        let input: Vec<f32> = (0..480).map(|i| (i as f32 / 480.0).sin()).collect();
        let mut out = Vec::new();
        rs.process(input.into_iter(), |s| out.push(s));
        assert!((158..=162).contains(&out.len()), "got {} samples", out.len());

        // Zero sample rate must not infinite-loop
        let mut zero_rs = LinearResampler::new(0, 16_000);
        let mut out2 = Vec::new();
        zero_rs.process([0.1, 0.2, 0.3].into_iter(), |s| out2.push(s));
        assert!(!out2.is_empty());
    }

    #[test]
    fn mixes_pcm_chunks_with_saturation() {
        let a: Vec<u8> = [20_000i16, -20_000i16]
            .into_iter()
            .flat_map(i16::to_le_bytes)
            .collect();
        let b: Vec<u8> = [20_000i16, -20_000i16]
            .into_iter()
            .flat_map(i16::to_le_bytes)
            .collect();
        let mixed = mix_pcm_chunks(&a, &b);
        let s0 = i16::from_le_bytes([mixed[0], mixed[1]]);
        let s1 = i16::from_le_bytes([mixed[2], mixed[3]]);
        assert_eq!(s0, i16::MAX);
        assert_eq!(s1, i16::MIN);
    }
}
