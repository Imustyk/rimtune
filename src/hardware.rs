//! Thrustmaster wheel HID transport and force-feedback protocol.
//!
//! The byte layout implemented here follows the Thrustmaster T300RS protocol
//! documented by the GPL-licensed `hid-tmff2` Linux driver by Kim Kuparinen and
//! contributors. On Windows the wheel exposes a 64-byte HID interface
//! (VID 044f, PID b66e in PS3 mode). Output reports use report ID 0x60 and
//! carry 63 bytes of protocol data. Input reports use report ID 0x07.
//!
//! This file is part of RimTune, licensed under GPL-3.0-or-later.

use hidapi::{DeviceInfo, HidApi, HidDevice};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

pub const TM_VID: u16 = 0x044f;
pub const PID_TM_GENERIC: u16 = 0xb65d;

/// Byte layout of the input report. All layouts start with a 16-bit steering
/// axis; they differ in where buttons, D-pad and pedals sit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputLayout {
    Standard,
    Advanced,
    T248,
    Ps4,
}

/// A wheel this app can configure. Every entry speaks the T300 protocol
/// according to hid-tmff2, which is also the source of the range limits.
#[derive(Debug, PartialEq, Eq)]
pub struct WheelModel {
    pub pid: u16,
    pub name: &'static str,
    pub mode: &'static str,
    pub min_range: u16,
    pub max_range: u16,
    pub payload_len: usize,
    pub buttons: u32,
    pub layout: InputLayout,
}

const fn wheel(
    pid: u16,
    name: &'static str,
    mode: &'static str,
    min_range: u16,
    max_range: u16,
    buttons: u32,
    layout: InputLayout,
) -> WheelModel {
    WheelModel {
        pid,
        name,
        mode,
        min_range,
        max_range,
        payload_len: if matches!(layout, InputLayout::Ps4) { 31 } else { 63 },
        buttons,
        layout,
    }
}

pub const WHEELS: [WheelModel; 7] = [
    wheel(0xb66e, "Thrustmaster T300 RS", "PC / PS3 mode", 40, 1080, 13, InputLayout::Standard),
    wheel(0xb66f, "Thrustmaster T300 RS", "PS3 advanced (F1) mode", 40, 1080, 25, InputLayout::Advanced),
    wheel(0xb66d, "Thrustmaster T300 RS", "PS4 mode", 40, 1080, 14, InputLayout::Ps4),
    wheel(0xb696, "Thrustmaster T248 / T128", "PC mode", 140, 900, 26, InputLayout::T248),
    wheel(0xb669, "Thrustmaster TX", "PC mode", 140, 900, 13, InputLayout::Standard),
    wheel(0xb692, "Thrustmaster TS-XW", "PC mode", 140, 1080, 13, InputLayout::Standard),
    wheel(0xb689, "Thrustmaster TS-PC Racer", "PC mode", 140, 1080, 13, InputLayout::Standard),
];

/// Wheels that are named when plugged in but never written to, because their
/// protocol differs from the T300 family or is not documented.
const RECOGNISED: [(u16, &str); 7] = [
    (0xb677, "T150"),
    (0xb67f, "TMX"),
    (0xb67e, "TMX (Xbox mode)"),
    (0xb65e, "T500 RS"),
    (0xb668, "T80"),
    (0xb66a, "T80 Ferrari 488 GTB"),
    (0xb664, "TX (Xbox mode)"),
];

pub fn model_for_pid(pid: u16) -> Option<&'static WheelModel> {
    WHEELS.iter().find(|w| w.pid == pid)
}

pub const REPORT_ID_OUTPUT: u8 = 0x60;
pub const REPORT_ID_INPUT: u8 = 0x07;
pub const INPUT_REPORT_LEN: usize = 64;
const ID_SPRING: u8 = 14;
const ID_DAMPER: u8 = 15;
const TEST_IDS: [u8; 3] = [0, 1, 2];

// ---------------------------------------------------------------------------
// Public data types
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct DeviceDetails {
    pub name: String,
    pub mode: String,
    pub vendor_id: u16,
    pub product_id: u16,
    pub release_number: u16,
    pub manufacturer: Option<String>,
    pub product: Option<String>,
    pub serial: Option<String>,
    pub path: String,
    pub payload_len: usize,
    pub model: &'static WheelModel,
}

impl DeviceDetails {
    pub fn usb_id(&self) -> String {
        format!("{:04x}:{:04x}", self.vendor_id, self.product_id)
    }

    /// Firmware version, where the USB release number is known to carry it.
    /// Confirmed on a T300 RS: Thrustmaster's own panel shows the same value.
    pub fn firmware(&self) -> String {
        if self.model.name == "Thrustmaster T300 RS" {
            self.revision()
        } else {
            format!("Unconfirmed (USB release {})", self.revision())
        }
    }

    pub fn revision(&self) -> String {
        format!(
            "{}.{:02}",
            (self.release_number >> 8) & 0xff,
            self.release_number & 0xff
        )
    }
}

#[derive(Clone, Debug)]
pub enum Connection {
    Idle,
    Searching { detail: String },
    Connected { info: DeviceDetails, epoch: u64 },
    Error { message: String },
}

impl Connection {
    pub fn is_connected(&self) -> bool {
        matches!(self, Connection::Connected { .. })
    }

    pub fn epoch(&self) -> Option<u64> {
        match self {
            Connection::Connected { epoch, .. } => Some(*epoch),
            _ => None,
        }
    }

    pub fn details(&self) -> Option<&DeviceDetails> {
        match self {
            Connection::Connected { info, .. } => Some(info),
            _ => None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct InputState {
    pub wheel_raw: u16,
    /// -1.0 (full left) ..= 1.0 (full right)
    pub wheel: f32,
    pub brake_raw: u16,
    pub gas_raw: u16,
    pub clutch_raw: u16,
    pub brake: f32,
    pub gas: f32,
    pub clutch: f32,
    pub buttons: u32,
    /// -1 means centered (null state), otherwise 0..=7.
    pub hat: i8,
    pub pedals_present: bool,
    pub report_count: u64,
    pub last_report: [u8; INPUT_REPORT_LEN],
}

impl Default for InputState {
    fn default() -> Self {
        Self {
            wheel_raw: 32768,
            wheel: 0.0,
            brake_raw: 0,
            gas_raw: 0,
            clutch_raw: 0,
            brake: 0.0,
            gas: 0.0,
            clutch: 0.0,
            buttons: 0,
            hat: -1,
            pedals_present: false,
            report_count: 0,
            last_report: [0; INPUT_REPORT_LEN],
        }
    }
}

#[derive(Clone, Debug)]
pub struct HardwareSnapshot {
    pub connection: Connection,
    pub input: InputState,
    pub event_seq: u64,
    pub last_event: String,
    pub last_event_error: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TestKind {
    PullLeft,
    PullRight,
    RampLeft,
    RampRight,
    Sine,
    Square,
    Triangle,
    SawUp,
    SawDown,
    Rumble,
    Spring,
    Damper,
}

impl TestKind {
    pub const ALL: [TestKind; 12] = [
        TestKind::PullLeft,
        TestKind::PullRight,
        TestKind::RampLeft,
        TestKind::RampRight,
        TestKind::Sine,
        TestKind::Square,
        TestKind::Triangle,
        TestKind::SawUp,
        TestKind::SawDown,
        TestKind::Rumble,
        TestKind::Spring,
        TestKind::Damper,
    ];

    pub fn label(self) -> &'static str {
        match self {
            TestKind::PullLeft => "Pull left",
            TestKind::PullRight => "Pull right",
            TestKind::RampLeft => "Ramp left",
            TestKind::RampRight => "Ramp right",
            TestKind::Sine => "Sine",
            TestKind::Square => "Square",
            TestKind::Triangle => "Triangle",
            TestKind::SawUp => "Sawtooth up",
            TestKind::SawDown => "Sawtooth down",
            TestKind::Rumble => "Rumble",
            TestKind::Spring => "Spring",
            TestKind::Damper => "Damper",
        }
    }

    /// What a working wheel should feel like.
    pub fn expect(self) -> &'static str {
        match self {
            TestKind::PullLeft => "Steady pull to the left",
            TestKind::PullRight => "Steady pull to the right",
            TestKind::RampLeft => "Pull left that grows",
            TestKind::RampRight => "Pull right that grows",
            TestKind::Sine => "Smooth side to side",
            TestKind::Square => "Sharp side to side",
            TestKind::Triangle => "Even side to side",
            TestKind::SawUp => "Builds, then drops",
            TestKind::SawDown => "Hits, then fades",
            TestKind::Rumble => "Fast vibration",
            TestKind::Spring => "Turn it: pulls to center",
            TestKind::Damper => "Turn it: feels heavier",
        }
    }

    /// Spring and damper only act while the rim is turned, so they run long
    /// enough to try it.
    pub fn duration_ms(self, chosen: u16) -> u16 {
        match self {
            TestKind::Spring | TestKind::Damper => chosen.max(4000),
            _ => chosen,
        }
    }
}

#[derive(Clone, Debug)]
enum HwCommand {
    Connect,
    Disconnect,
    Shutdown,
    SetRange(u16),
    SetGain(u8),
    SetAutoCenter { enabled: bool, strength: u8 },
    ApplyFeel { enabled: bool, spring: u8, damper: u8 },
    Test { kind: TestKind, strength: u8, duration_ms: u16 },
    StopTest,
}

struct SharedInner {
    connection: Connection,
    input: InputState,
    event_seq: u64,
    last_event: String,
    last_event_error: bool,
}

/// Handle owned by the UI thread. Commands are executed by a dedicated HID
/// worker thread so the interface never blocks while talking to the wheel.
pub struct HardwareHandle {
    tx: Sender<HwCommand>,
    shared: Arc<Mutex<SharedInner>>,
    join: Option<JoinHandle<()>>,
}

impl HardwareHandle {
    pub fn start(auto_connect: bool) -> Self {
        let (tx, rx) = mpsc::channel();
        let shared = Arc::new(Mutex::new(SharedInner {
            connection: if auto_connect {
                Connection::Searching {
                    detail: "Scanning USB for a Thrustmaster wheel...".into(),
                }
            } else {
                Connection::Idle
            },
            input: InputState::default(),
            event_seq: 0,
            last_event: String::new(),
            last_event_error: false,
        }));
        let thread_shared = Arc::clone(&shared);
        let join = thread::Builder::new()
            .name("t300-hid".into())
            .spawn(move || worker_loop(rx, thread_shared, auto_connect))
            .ok();
        Self { tx, shared, join }
    }

    pub fn snapshot(&self) -> HardwareSnapshot {
        let guard = self.shared.lock().unwrap_or_else(|e| e.into_inner());
        HardwareSnapshot {
            connection: guard.connection.clone(),
            input: guard.input.clone(),
            event_seq: guard.event_seq,
            last_event: guard.last_event.clone(),
            last_event_error: guard.last_event_error,
        }
    }

    fn send(&self, cmd: HwCommand) {
        let _ = self.tx.send(cmd);
    }

    pub fn connect(&self) {
        self.send(HwCommand::Connect);
    }

    pub fn disconnect(&self) {
        self.send(HwCommand::Disconnect);
    }

    pub fn set_range(&self, angle: u16) {
        self.send(HwCommand::SetRange(angle));
    }

    pub fn set_gain(&self, percent: u8) {
        self.send(HwCommand::SetGain(percent));
    }

    pub fn set_autocenter(&self, enabled: bool, strength: u8) {
        self.send(HwCommand::SetAutoCenter { enabled, strength });
    }

    pub fn apply_feel(&self, enabled: bool, spring: u8, damper: u8) {
        self.send(HwCommand::ApplyFeel {
            enabled,
            spring,
            damper,
        });
    }

    pub fn test(&self, kind: TestKind, strength: u8, duration_ms: u16) {
        self.send(HwCommand::Test {
            kind,
            strength: strength.min(60),
            duration_ms: duration_ms.clamp(150, 5000),
        });
    }

    pub fn stop_test(&self) {
        self.send(HwCommand::StopTest);
    }
}

impl Drop for HardwareHandle {
    fn drop(&mut self) {
        let _ = self.tx.send(HwCommand::Shutdown);
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

// ---------------------------------------------------------------------------
// Protocol packets
// ---------------------------------------------------------------------------

fn leaf_u16(packet: &mut [u8], offset: usize, value: u16) {
    if offset + 1 < packet.len() {
        packet[offset] = (value & 0xff) as u8;
        packet[offset + 1] = (value >> 8) as u8;
    }
}

fn with_report_id(mut payload: Vec<u8>, payload_len: usize) -> Vec<u8> {
    payload.resize(payload_len, 0);
    let mut report = Vec::with_capacity(payload_len + 1);
    report.push(REPORT_ID_OUTPUT);
    report.extend_from_slice(&payload[..payload_len]);
    report
}

fn zero_payload(len: usize) -> Vec<u8> {
    vec![0u8; len]
}

/// "Open" FFB channel: `01 05`.
pub fn open_packet(payload_len: usize) -> Vec<u8> {
    let mut p = zero_payload(payload_len);
    p[0] = 0x01;
    p[1] = 0x05;
    with_report_id(p, payload_len)
}

/// "Close" FFB channel: `01 00`.
pub fn close_packet(payload_len: usize) -> Vec<u8> {
    let mut p = zero_payload(payload_len);
    p[0] = 0x01;
    p[1] = 0x00;
    with_report_id(p, payload_len)
}

/// Steering range: `08 11 <value * 0x3c as u16 LE>`.
pub fn range_packet(angle: u16, payload_len: usize) -> Vec<u8> {
    let angle = angle.clamp(40, 1080);
    let mut p = zero_payload(payload_len);
    p[0] = 0x08;
    p[1] = 0x11;
    leaf_u16(&mut p, 2, angle * 0x3c);
    with_report_id(p, payload_len)
}

/// Overall FFB gain: `02 <high byte of 16-bit gain>`.
pub fn gain_packet(percent: u8, payload_len: usize) -> Vec<u8> {
    let gain = (percent.min(100) as u32 * 0xffff / 100) as u16;
    let mut p = zero_payload(payload_len);
    p[0] = 0x02;
    p[1] = (gain >> 8) as u8;
    with_report_id(p, payload_len)
}

/// Auto-center needs two writes: first arm, then set strength (or zero).
pub fn autocenter_packets(enabled: bool, strength: u8, payload_len: usize) -> [Vec<u8>; 2] {
    let mut arm = zero_payload(payload_len);
    arm[0] = 0x08;
    arm[1] = 0x04;
    leaf_u16(&mut arm, 2, 0x0001);

    let value = if enabled {
        (strength.min(100) as u32 * 0xffff / 100) as u16
    } else {
        0
    };
    let mut set = zero_payload(payload_len);
    set[0] = 0x08;
    set[1] = 0x03;
    leaf_u16(&mut set, 2, value);

    [
        with_report_id(arm, payload_len),
        with_report_id(set, payload_len),
    ]
}

// Effect packets start with a three-byte header: `00, effect id + 1, code`.
// The leading zero matters: without it the wheel reads the effect id as a
// setup command (01 = open/close, 02 = gain).

pub fn play_packet(effect_id: u8, count: u16, payload_len: usize) -> Vec<u8> {
    let mut p = zero_payload(payload_len);
    p[1] = effect_id.wrapping_add(1);
    p[2] = 0x89;
    p[3] = 0x41;
    leaf_u16(&mut p, 4, count);
    with_report_id(p, payload_len)
}

pub fn stop_effect_packet(effect_id: u8, payload_len: usize) -> Vec<u8> {
    let mut p = zero_payload(payload_len);
    p[1] = effect_id.wrapping_add(1);
    p[2] = 0x89;
    with_report_id(p, payload_len)
}

/// Upload a constant force effect. `level` is a signed magnitude in the
/// range accepted by the wheel (nominally -16383..=16383).
pub fn upload_constant_packet(
    effect_id: u8,
    level: i16,
    duration_ms: u16,
    payload_len: usize,
) -> Vec<u8> {
    let mut p = zero_payload(payload_len);
    p[1] = effect_id.wrapping_add(1);
    p[2] = 0x6a;
    leaf_u16(&mut p, 3, level as u16); // signed magnitude
    // envelope: 4 x u16 = zero (offsets 5..13)
    p[13] = 0x00;
    p[14] = 0x4f; // timing start marker
    leaf_u16(&mut p, 15, duration_ms);
    leaf_u16(&mut p, 19, 0); // play offset / delay
    leaf_u16(&mut p, 22, 0xffff); // timing end marker
    with_report_id(p, payload_len)
}

/// Waveform codes: the Linux effect number minus 0x57, as in hid-tmff2.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Waveform {
    Square = 1,
    Triangle = 2,
    Sine = 3,
    SawUp = 4,
    SawDown = 5,
}

/// Upload a force that grows from zero to `level` (positive pushes left).
pub fn upload_ramp_packet(
    effect_id: u8,
    level: i16,
    duration_ms: u16,
    payload_len: usize,
) -> Vec<u8> {
    let mut p = zero_payload(payload_len);
    p[1] = effect_id.wrapping_add(1);
    p[2] = 0x6b;
    leaf_u16(&mut p, 3, level.unsigned_abs() / 2); // half of the total change
    leaf_u16(&mut p, 5, (level / 2) as u16); // midpoint
    leaf_u16(&mut p, 9, duration_ms);
    leaf_u16(&mut p, 11, 0x8000);
    p[21] = if level > 0 { 0x04 } else { 0x05 }; // rising or falling
    p[22] = 0x4f;
    leaf_u16(&mut p, 23, duration_ms);
    leaf_u16(&mut p, 30, 0xffff);
    with_report_id(p, payload_len)
}

/// Upload a periodic effect. `magnitude` is 0..=32767, `period_ms` is
/// the duration of one cycle, and `duration_ms` is the replay length.
pub fn upload_periodic_packet(
    effect_id: u8,
    waveform: Waveform,
    magnitude: u16,
    period_ms: u16,
    duration_ms: u16,
    payload_len: usize,
) -> Vec<u8> {
    let mut p = zero_payload(payload_len);
    p[1] = effect_id.wrapping_add(1);
    p[2] = 0x6b;
    leaf_u16(&mut p, 3, magnitude.min(0x7fff));
    leaf_u16(&mut p, 5, 0); // periodic offset
    leaf_u16(&mut p, 7, 0); // phase
    leaf_u16(&mut p, 9, period_ms.max(1));
    leaf_u16(&mut p, 11, 0x8000);
    // envelope: 8 bytes zero (offsets 13..21)
    p[21] = waveform as u8;
    p[22] = 0x4f; // timing start marker
    leaf_u16(&mut p, 23, duration_ms);
    leaf_u16(&mut p, 27, 0);
    leaf_u16(&mut p, 30, 0xffff);
    with_report_id(p, payload_len)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConditionKind {
    Spring,
    Damper,
}

impl ConditionKind {
    pub fn label(self) -> &'static str {
        match self {
            ConditionKind::Spring => "spring",
            ConditionKind::Damper => "damper",
        }
    }
}

/// Upload a spring or damper condition effect. `strength` is 0..=100 % of the
/// driver's nominal coefficient. Use duration 0xffff for an indefinite effect.
pub fn upload_condition_packet(
    effect_id: u8,
    kind: ConditionKind,
    strength: u8,
    duration_ms: u16,
    payload_len: usize,
) -> Vec<u8> {
    let max_sat: u16 = match kind {
        ConditionKind::Spring => 0x6aa6,
        ConditionKind::Damper => 0x7ffc,
    };
    let nominal: i32 = match kind {
        ConditionKind::Spring => 0x7ffc,
        ConditionKind::Damper => 0x7ffc,
    };
    let coeff = ((strength.min(100) as i32 * nominal + 50) / 100).clamp(0, 0x7fff) as u16;

    let mut p = zero_payload(payload_len);
    p[1] = effect_id.wrapping_add(1);
    p[2] = 0x64;
    leaf_u16(&mut p, 3, coeff); // right coefficient
    leaf_u16(&mut p, 5, coeff); // left coefficient
    leaf_u16(&mut p, 7, 0); // right deadband
    leaf_u16(&mut p, 9, 0); // left deadband
    leaf_u16(&mut p, 11, max_sat); // right saturation
    leaf_u16(&mut p, 13, max_sat); // left saturation
    p[15..23].copy_from_slice(&[0xfe, 0xff, 0xfe, 0xff, 0xfe, 0xff, 0xfe, 0xff]);
    leaf_u16(&mut p, 23, max_sat);
    leaf_u16(&mut p, 25, max_sat);
    p[27] = match kind {
        ConditionKind::Spring => 0x06,
        ConditionKind::Damper => 0x07,
    };
    p[28] = 0x4f;
    leaf_u16(&mut p, 29, duration_ms);
    leaf_u16(&mut p, 33, 0);
    leaf_u16(&mut p, 36, 0xffff);
    with_report_id(p, payload_len)
}

// ---------------------------------------------------------------------------
// Input report parsing
// ---------------------------------------------------------------------------

/// Pedal axes are inverted: 1023 is released and 0 is fully pressed.
fn pedal_travel(raw: u16) -> f32 {
    1.0 - raw.min(1023) as f32 / 1023.0
}

/// Parse one input report into `state`. Returns false for anything that is
/// not a wheel report in the given layout.
pub fn apply_input_report(state: &mut InputState, report: &[u8], layout: InputLayout) -> bool {
    let (id, min_len) = match layout {
        InputLayout::Standard | InputLayout::Advanced => (REPORT_ID_INPUT, 15),
        InputLayout::T248 => (REPORT_ID_INPUT, 20),
        InputLayout::Ps4 => (0x01, 51),
    };
    if report.len() < min_len || report[0] != id {
        return false;
    }
    let u16_at = |i: usize| u16::from_le_bytes([report[i], report[i + 1]]);
    let u32_at =
        |i: usize| u32::from_le_bytes([report[i], report[i + 1], report[i + 2], report[i + 3]]);
    let (wheel_raw, brake_raw, gas_raw, clutch_raw) = match layout {
        // The PS4 report carries 16-bit pedals; scale them to the 10-bit range.
        InputLayout::Ps4 => (u16_at(43), u16_at(47) >> 6, u16_at(45) >> 6, u16_at(49) >> 6),
        _ => (u16_at(1), u16_at(3) & 0x3ff, u16_at(5) & 0x3ff, u16_at(7) & 0x3ff),
    };
    let (buttons, hat_nibble) = match layout {
        InputLayout::Standard => (u16_at(11) as u32 & 0x1fff, report[14] & 0x0f),
        InputLayout::Advanced => (u32_at(11) & 0x01ff_ffff, report[14] >> 4),
        InputLayout::T248 => (u32_at(15) & 0x03ff_ffff, report[19] & 0x0f),
        InputLayout::Ps4 => ((u32_at(5) >> 4) & 0x3fff, report[5] & 0x0f),
    };

    state.wheel_raw = wheel_raw;
    state.wheel = ((wheel_raw as f32 - 32767.5) / 32767.5).clamp(-1.0, 1.0);
    state.brake_raw = brake_raw;
    state.gas_raw = gas_raw;
    state.clutch_raw = clutch_raw;
    state.brake = pedal_travel(brake_raw);
    state.gas = pedal_travel(gas_raw);
    state.clutch = pedal_travel(clutch_raw);
    // A released pedal and an unplugged pedal set both read 0x3ff, so a press
    // is the only proof that pedals are attached. Latch it per connection.
    if !(brake_raw >= 1020 && gas_raw >= 1020 && clutch_raw >= 1020) {
        state.pedals_present = true;
    }
    state.buttons = buttons;
    state.hat = if hat_nibble > 7 {
        -1
    } else {
        hat_nibble as i8
    };
    let copy_len = report.len().min(INPUT_REPORT_LEN);
    state.last_report[..copy_len].copy_from_slice(&report[..copy_len]);
    state.report_count = state.report_count.saturating_add(1);
    true
}

// ---------------------------------------------------------------------------
// HID worker
// ---------------------------------------------------------------------------

struct OpenedDevice {
    dev: HidDevice,
    info: DeviceDetails,
}

enum OpenError {
    NotFound(String),
    Api(String),
}

fn details_from_info(info: &DeviceInfo, model: &'static WheelModel) -> DeviceDetails {
    let manufacturer = info.manufacturer_string().map(|s| s.to_string());
    let product = info.product_string().map(|s| s.to_string());
    let serial = info.serial_number().map(|s| s.to_string());
    DeviceDetails {
        name: model.name.to_string(),
        mode: model.mode.to_string(),
        vendor_id: info.vendor_id(),
        product_id: info.product_id(),
        release_number: info.release_number(),
        manufacturer,
        product,
        serial,
        path: info.path().to_string_lossy().into_owned(),
        payload_len: model.payload_len,
        model,
    }
}

/// Explain why a plugged-in Thrustmaster device cannot be used.
fn unsupported_detail(pid: u16, product: Option<&str>) -> String {
    if pid == PID_TM_GENERIC {
        return "The wheel is in its start-up mode. Install the official Thrustmaster driver, then reconnect the USB cable.".into();
    }
    let known = RECOGNISED.iter().find(|(p, _)| *p == pid).map(|(_, n)| *n);
    let name = known.or(product).unwrap_or("Thrustmaster device");
    format!("{name} (044f:{pid:04x}) is connected, but this app cannot control it yet.")
}

fn try_open_wheel() -> Result<OpenedDevice, OpenError> {
    let api = HidApi::new().map_err(|e| OpenError::Api(format!("HID subsystem error: {e}")))?;

    let mut candidates: Vec<(&DeviceInfo, &'static WheelModel)> = api
        .device_list()
        .filter(|d| d.vendor_id() == TM_VID)
        .filter_map(|d| model_for_pid(d.product_id()).map(|m| (d, m)))
        .collect();

    if candidates.is_empty() {
        // Prefer naming a known wheel over pedals, shifters or joysticks.
        let other = api
            .device_list()
            .filter(|d| d.vendor_id() == TM_VID)
            .min_by_key(|d| {
                let pid = d.product_id();
                !(pid == PID_TM_GENERIC || RECOGNISED.iter().any(|(p, _)| *p == pid))
            });
        return Err(OpenError::NotFound(match other {
            Some(d) => unsupported_detail(d.product_id(), d.product_string()),
            None => "No wheel found. Check the USB cable and that the wheel is powered on.".into(),
        }));
    }

    // Prefer the joystick (4) or gamepad (5) collection over vendor ones.
    candidates.sort_by_key(|(d, _)| !(d.usage_page() == 1 && matches!(d.usage(), 4 | 5)));

    let mut last_error = String::new();
    for (info, model) in candidates {
        match info.open_device(&api) {
            Ok(dev) => {
                return Ok(OpenedDevice {
                    dev,
                    info: details_from_info(info, model),
                });
            }
            Err(e) => last_error = format!("Could not open the {}: {e}", model.name),
        }
    }
    Err(OpenError::Api(last_error))
}

fn set_connection(shared: &Arc<Mutex<SharedInner>>, connection: Connection) {
    let mut guard = shared.lock().unwrap_or_else(|e| e.into_inner());
    guard.connection = connection;
}

fn push_event(shared: &Arc<Mutex<SharedInner>>, message: impl Into<String>, error: bool) {
    let mut guard = shared.lock().unwrap_or_else(|e| e.into_inner());
    guard.event_seq = guard.event_seq.saturating_add(1);
    guard.last_event = message.into();
    guard.last_event_error = error;
}

fn publish_input(shared: &Arc<Mutex<SharedInner>>, input: &InputState) {
    let mut guard = shared.lock().unwrap_or_else(|e| e.into_inner());
    guard.input = input.clone();
}

fn send_packet(dev: &HidDevice, packet: &[u8]) -> Result<(), String> {
    match dev.write(packet) {
        Ok(written) if written == packet.len() => Ok(()),
        Ok(written) => Err(format!(
            "Short HID write ({written} of {} bytes)",
            packet.len()
        )),
        Err(e) => Err(format!("HID write failed: {e}")),
    }
}

fn stop_ids(dev: &HidDevice, payload_len: usize, ids: &[u8]) {
    for id in ids {
        let _ = send_packet(dev, &stop_effect_packet(*id, payload_len));
    }
}

struct ActiveTest {
    stop_at: Instant,
    via_dinput: bool,
}

fn stop_active_tests(dev: &HidDevice, payload_len: usize, tests: &mut Vec<ActiveTest>) {
    if tests.is_empty() {
        return;
    }
    if tests.iter().any(|t| t.via_dinput) {
        // Stop the effect and hand the wheel back to the driver and games.
        crate::dinput::release();
    }
    if tests.iter().any(|t| !t.via_dinput) {
        stop_ids(dev, payload_len, &TEST_IDS);
    }
    tests.clear();
}

fn handle_connected_command(
    dev: &HidDevice,
    pid: u16,
    payload_len: usize,
    tests: &mut Vec<ActiveTest>,
    cmd: HwCommand,
    shared: &Arc<Mutex<SharedInner>>,
) -> Result<(), String> {
    let result: Result<(), String> = match cmd {
        HwCommand::SetRange(angle) => send_packet(dev, &range_packet(angle, payload_len)),
        HwCommand::SetGain(percent) => send_packet(dev, &gain_packet(percent, payload_len)),
        HwCommand::SetAutoCenter { enabled, strength } => {
            let packets = autocenter_packets(enabled, strength, payload_len);
            send_packet(dev, &packets[0]).and_then(|_| send_packet(dev, &packets[1]))
        }
        HwCommand::ApplyFeel {
            enabled,
            spring,
            damper,
        } => {
            let mut r = send_packet(dev, &stop_effect_packet(ID_SPRING, payload_len));
            if r.is_ok() {
                r = send_packet(dev, &stop_effect_packet(ID_DAMPER, payload_len));
            }
            if enabled {
                if r.is_ok() && spring > 0 {
                    let upload = upload_condition_packet(
                        ID_SPRING,
                        ConditionKind::Spring,
                        spring,
                        0xffff,
                        payload_len,
                    );
                    r = send_packet(dev, &upload)
                        .and_then(|_| send_packet(dev, &play_packet(ID_SPRING, 0, payload_len)));
                }
                if r.is_ok() && damper > 0 {
                    let upload = upload_condition_packet(
                        ID_DAMPER,
                        ConditionKind::Damper,
                        damper,
                        0xffff,
                        payload_len,
                    );
                    r = send_packet(dev, &upload)
                        .and_then(|_| send_packet(dev, &play_packet(ID_DAMPER, 0, payload_len)));
                }
            }
            r
        }
        HwCommand::Test {
            kind,
            strength,
            duration_ms,
        } => {
            stop_active_tests(dev, payload_len, tests);
            let strength = strength.min(60);
            let duration_ms = kind.duration_ms(duration_ms);
            // Windows: the Thrustmaster driver only drives the motors for a
            // DirectInput FFB user, so try that first.
            let di_effect = crate::dinput::effect_for(kind, strength);
            let di_error = match crate::dinput::play_test(pid, di_effect, duration_ms as u32) {
                Ok(()) => {
                    tests.push(ActiveTest {
                        stop_at: Instant::now() + Duration::from_millis(duration_ms as u64 + 60),
                        via_dinput: true,
                    });
                    push_event(
                        shared,
                        format!(
                            "Played {} at {}% for {:.1} s (DirectInput)",
                            kind.label(),
                            strength,
                            duration_ms as f32 / 1000.0
                        ),
                        false,
                    );
                    return Ok(());
                }
                Err(e) => e,
            };
            if cfg!(windows) {
                push_event(shared, format!("{di_error}. Trying raw HID instead."), true);
            }
            let _ = send_packet(dev, &open_packet(payload_len));
            let fraction = strength as f32 / 100.0;
            let (effect_id, upload) = match kind {
                // Positive levels push left, as in hid-tmff2 (direction 0x4000).
                TestKind::PullLeft | TestKind::PullRight => {
                    let level = (16383.0 * fraction).round() as i16;
                    let level = if kind == TestKind::PullLeft { level } else { -level };
                    (0, upload_constant_packet(0, level, duration_ms, payload_len))
                }
                TestKind::RampLeft | TestKind::RampRight => {
                    let level = (32767.0 * fraction).round() as i16;
                    let level = if kind == TestKind::RampLeft { level } else { -level };
                    (1, upload_ramp_packet(1, level, duration_ms, payload_len))
                }
                TestKind::Spring | TestKind::Damper => {
                    let condition = if kind == TestKind::Spring {
                        ConditionKind::Spring
                    } else {
                        ConditionKind::Damper
                    };
                    (2, upload_condition_packet(2, condition, strength, duration_ms, payload_len))
                }
                _ => {
                    let (waveform, period) = match kind {
                        TestKind::Square => (Waveform::Square, 300),
                        TestKind::Triangle => (Waveform::Triangle, 300),
                        TestKind::SawUp => (Waveform::SawUp, 300),
                        TestKind::SawDown => (Waveform::SawDown, 300),
                        TestKind::Rumble => (Waveform::Sine, 50),
                        _ => (Waveform::Sine, 300),
                    };
                    let magnitude = (32767.0 * fraction).round() as u16;
                    (
                        1,
                        upload_periodic_packet(
                            1, waveform, magnitude, period, duration_ms, payload_len,
                        ),
                    )
                }
            };
            let result = send_packet(dev, &upload)
                .and_then(|_| send_packet(dev, &play_packet(effect_id, 1, payload_len)));
            if result.is_ok() {
                tests.push(ActiveTest {
                    stop_at: Instant::now() + Duration::from_millis(duration_ms as u64 + 60),
                    via_dinput: false,
                });
                push_event(
                    shared,
                    format!(
                        "Sent {} at {}% for {:.1} s",
                        kind.label(),
                        strength,
                        duration_ms as f32 / 1000.0
                    ),
                    false,
                );
            }
            result
        }
        HwCommand::StopTest => {
            stop_active_tests(dev, payload_len, tests);
            push_event(shared, "Force test stopped", false);
            Ok(())
        }
        HwCommand::Connect | HwCommand::Disconnect | HwCommand::Shutdown => Ok(()),
    };

    if let Err(error) = result {
        push_event(shared, error.clone(), true);
        Err(error)
    } else {
        Ok(())
    }
}

fn cleanup_device(dev: &HidDevice, payload_len: usize, tests: &mut Vec<ActiveTest>) {
    stop_active_tests(dev, payload_len, tests);
    stop_ids(dev, payload_len, &[ID_SPRING, ID_DAMPER]);
    crate::dinput::close();
    // On Windows the driver owns the FFB session; a raw close would desync it.
    if !cfg!(windows) {
        let _ = send_packet(dev, &close_packet(payload_len));
    }
}

fn worker_loop(rx: Receiver<HwCommand>, shared: Arc<Mutex<SharedInner>>, auto_connect: bool) {
    let mut wanted = auto_connect;
    let mut device: Option<OpenedDevice> = None;
    let mut payload_len = 63usize;
    let mut model = &WHEELS[0];
    // Latest settings, replayed on reconnect so the wheel keeps its profile
    // even while the window is hidden in the tray and the UI is not running.
    let mut settings: [Option<HwCommand>; 4] = Default::default();
    let mut tests: Vec<ActiveTest> = Vec::new();
    let mut input = InputState::default();
    let mut last_attempt: Option<Instant> = None;
    let mut last_reason = String::new();
    let mut last_input_publish = Instant::now();
    let mut epoch: u64 = 0;
    let mut buf = [0u8; INPUT_REPORT_LEN];

    loop {
        // 1. Process every queued command without blocking.
        let mut shutdown = false;
        loop {
            match rx.try_recv() {
                Ok(HwCommand::Shutdown) => {
                    shutdown = true;
                    break;
                }
                Ok(HwCommand::Connect) => {
                    wanted = true;
                    last_attempt = None;
                    if device.is_none() {
                        let detail = "Scanning USB for a Thrustmaster wheel...".to_string();
                        last_reason = detail.clone();
                        set_connection(
                            &shared,
                            Connection::Searching { detail },
                        );
                        push_event(&shared, "Looking for a wheel...", false);
                    }
                }
                Ok(HwCommand::Disconnect) => {
                    wanted = false;
                    if let Some(active) = device.take() {
                        cleanup_device(&active.dev, payload_len, &mut tests);
                        push_event(&shared, "Wheel disconnected", false);
                    }
                    input = InputState::default();
                    publish_input(&shared, &input);
                    set_connection(&shared, Connection::Idle);
                }
                Ok(cmd) => {
                    let slot = match &cmd {
                        HwCommand::SetRange(_) => Some(0),
                        HwCommand::SetGain(_) => Some(1),
                        HwCommand::SetAutoCenter { .. } => Some(2),
                        HwCommand::ApplyFeel { .. } => Some(3),
                        _ => None,
                    };
                    if let Some(slot) = slot {
                        settings[slot] = Some(cmd.clone());
                    }
                    // Profiles can hold a wider range than this wheel allows.
                    let cmd = match cmd {
                        HwCommand::SetRange(angle) => {
                            HwCommand::SetRange(angle.clamp(model.min_range, model.max_range))
                        }
                        other => other,
                    };
                    if let Some(active) = &device {
                        if let Err(message) = handle_connected_command(
                            &active.dev,
                            active.info.product_id,
                            payload_len,
                            &mut tests,
                            cmd,
                            &shared,
                        ) {
                            // A failed write usually means the wheel was unplugged.
                            if let Some(active) = device.take() {
                                cleanup_device(&active.dev, payload_len, &mut tests);
                            }
                            input = InputState::default();
                            publish_input(&shared, &input);
                            push_event(
                                &shared,
                                "Wheel connection lost after a failed command — searching again",
                                true,
                            );
                            set_connection(
                                &shared,
                                Connection::Searching {
                                    detail: format!("{message}. Retrying..."),
                                },
                            );
                            last_attempt = Some(Instant::now() + Duration::from_millis(900));
                        }
                    }
                    // Commands received while disconnected are intentionally
                    // ignored; the UI re-sends the active profile on connect.
                }
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => {
                    shutdown = true;
                    break;
                }
            }
        }

        if shutdown {
            if let Some(active) = device.take() {
                cleanup_device(&active.dev, payload_len, &mut tests);
            }
            return;
        }

        // 2. Try to open the wheel when wanted and not already connected.
        if wanted && device.is_none() {
            let due = last_attempt.map(|t| Instant::now() >= t).unwrap_or(true);
            if due {
                match try_open_wheel() {
                    Ok(opened) => {
                        payload_len = opened.info.payload_len;
                        // Tell the wheel an application is taking control of FFB.
                        // On Windows the driver does this itself for DirectInput users.
                        if !cfg!(windows) {
                            let _ = send_packet(&opened.dev, &open_packet(payload_len));
                        }
                        model = opened.info.model;
                        epoch = epoch.wrapping_add(1);
                        input = InputState::default();
                        publish_input(&shared, &input);
                        let message = format!(
                            "Connected to {} ({}) — {}",
                            opened.info.name,
                            opened.info.usb_id(),
                            opened.info.mode
                        );
                        push_event(&shared, message, false);
                        set_connection(
                            &shared,
                            Connection::Connected {
                                info: opened.info.clone(),
                                epoch,
                            },
                        );
                        last_reason.clear();
                        for cmd in settings.iter().flatten() {
                            let cmd = match cmd {
                                HwCommand::SetRange(angle) => HwCommand::SetRange(
                                    (*angle).clamp(model.min_range, model.max_range),
                                ),
                                other => other.clone(),
                            };
                            if handle_connected_command(
                                &opened.dev,
                                opened.info.product_id,
                                payload_len,
                                &mut tests,
                                cmd,
                                &shared,
                            )
                            .is_err()
                            {
                                break;
                            }
                        }
                        device = Some(opened);
                    }
                    Err(OpenError::NotFound(detail)) => {
                        if detail != last_reason {
                            last_reason = detail.clone();
                            push_event(&shared, detail.clone(), false);
                        }
                        set_connection(&shared, Connection::Searching { detail });
                        last_attempt = Some(Instant::now() + Duration::from_millis(1000));
                    }
                    Err(OpenError::Api(message)) => {
                        if message != last_reason {
                            last_reason = message.clone();
                            push_event(&shared, message.clone(), true);
                        }
                        set_connection(&shared, Connection::Error { message });
                        last_attempt = Some(Instant::now() + Duration::from_millis(1500));
                    }
                }
            }
        }

        // 3. Poll input from the connected device.
        if let Some(active) = &device {
            let mut lost_error: Option<String> = None;
            match active.dev.read_timeout(&mut buf, 3) {
                Ok(n) if n > 0 => {
                    apply_input_report(&mut input, &buf[..n], model.layout);
                }
                Ok(_) => {}
                Err(e) => {
                    lost_error = Some(format!("Input read failed: {e}"));
                }
            }

            if let Some(error) = lost_error {
                if let Some(active) = device.take() {
                    cleanup_device(&active.dev, payload_len, &mut tests);
                }
                input = InputState::default();
                publish_input(&shared, &input);
                push_event(&shared, error, true);
                set_connection(
                    &shared,
                    Connection::Searching {
                        detail: "Wheel disconnected. Searching for it again...".into(),
                    },
                );
                last_attempt = Some(Instant::now() + Duration::from_millis(700));
                continue;
            }

            // Expire one-shot test effects.
            let now = Instant::now();
            if tests.iter().any(|t| now >= t.stop_at) {
                tests.clear();
                stop_ids(&active.dev, payload_len, &TEST_IDS);
            }

            if last_input_publish.elapsed() >= Duration::from_millis(16) {
                publish_input(&shared, &input);
                last_input_publish = Instant::now();
            }
        } else {
            // Idle or waiting for the next scan; avoid a busy loop.
            thread::sleep(Duration::from_millis(8));
        }
    }
}

// ---------------------------------------------------------------------------
// Hardware diagnostic (--probe)
// ---------------------------------------------------------------------------

fn hex_dump(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|b| format!("{b:02X}"))
        .collect::<Vec<_>>()
        .join(" ")
}

fn probe_send(dev: &HidDevice, label: &str, packet: &[u8], failures: &mut u32) -> bool {
    match send_packet(dev, packet) {
        Ok(()) => {
            println!("  [ok]   {label} ({} bytes)", packet.len());
            true
        }
        Err(e) => {
            println!("  [FAIL] {label}: {e}");
            *failures += 1;
            false
        }
    }
}

/// Safe self-test used by `rimtune --probe`.
///
/// It briefly applies low-strength test effects (12–18 %) and restores a
/// neutral 900° / 100 % gain / 100 % auto-center configuration afterwards.
pub fn run_probe() -> i32 {
    println!("RimTune hardware diagnostic");
    println!("Protocol: T300 family, HID output report 0x60, input report 0x07\n");

    let api = match HidApi::new() {
        Ok(api) => api,
        Err(e) => {
            println!("HID init failed: {e}");
            return 1;
        }
    };

    println!("Thrustmaster HID interfaces:");
    let mut found_any = false;
    for info in api.device_list().filter(|d| d.vendor_id() == TM_VID) {
        found_any = true;
        println!(
            "  {:04x}:{:04x} usage_page=0x{:04x} usage=0x{:04x} interface={} product={:?} path={}",
            info.vendor_id(),
            info.product_id(),
            info.usage_page(),
            info.usage(),
            info.interface_number(),
            info.product_string(),
            info.path().to_string_lossy()
        );
    }
    if !found_any {
        println!("  (none)");
    }
    println!();

    let opened = match try_open_wheel() {
        Ok(o) => o,
        Err(OpenError::NotFound(detail)) => {
            println!("No usable wheel found: {detail}");
            return 2;
        }
        Err(OpenError::Api(message)) => {
            println!("Could not open the wheel: {message}");
            return 1;
        }
    };

    let dev = &opened.dev;
    let len = opened.info.payload_len;
    println!(
        "Opened: {} ({})",
        opened.info.name,
        opened.info.usb_id()
    );
    println!(
        "  mode={} revision={} product={:?} manufacturer={:?}",
        opened.info.mode,
        opened.info.revision(),
        opened.info.product,
        opened.info.manufacturer
    );
    println!("  output report length = 1 + {len} bytes\n");

    // Read a few input reports first.
    let mut input = InputState::default();
    let mut buf = [0u8; INPUT_REPORT_LEN];
    let mut got = 0;
    let wait_start = Instant::now();
    while got < 3 && wait_start.elapsed() < Duration::from_millis(1500) {
        match dev.read_timeout(&mut buf, 100) {
            Ok(n) if n > 0 => {
                if apply_input_report(&mut input, &buf[..n], opened.info.model.layout) {
                    got += 1;
                }
            }
            Ok(_) => {}
            Err(e) => {
                println!("Input read failed: {e}");
                return 1;
            }
        }
    }
    if got == 0 {
        println!("[warn] No 0x07 input report received within 1.5 s");
    } else {
        println!("Input reports received: {got}");
        println!("  raw report : {}", hex_dump(&input.last_report));
        println!(
            "  wheel      : raw={} normalized={:+.4}",
            input.wheel_raw, input.wheel
        );
        println!(
            "  pedals     : brake={} gas={} clutch={} (present={})",
            input.brake_raw, input.gas_raw, input.clutch_raw, input.pedals_present
        );
        println!(
            "  buttons    : mask=0x{:04x} hat={}",
            input.buttons, input.hat
        );
    }
    println!();

    let mut failures = 0u32;
    println!("Control channel:");
    probe_send(dev, "open FFB channel (01 05)", &open_packet(len), &mut failures);
    thread::sleep(Duration::from_millis(40));
    probe_send(dev, "set range 900 deg (08 11)", &range_packet(900, len), &mut failures);
    thread::sleep(Duration::from_millis(30));
    probe_send(dev, "set gain 100 % (02 FF)", &gain_packet(100, len), &mut failures);
    thread::sleep(Duration::from_millis(30));
    let ac = autocenter_packets(true, 100, len);
    probe_send(dev, "arm auto-center (08 04)", &ac[0], &mut failures);
    probe_send(dev, "set auto-center 100 % (08 03)", &ac[1], &mut failures);
    thread::sleep(Duration::from_millis(60));

    println!("\nDirectInput (how games and RimTune's tests reach the motors):");
    match crate::dinput::check(opened.info.product_id) {
        Ok(()) => println!("  [ok]   wheel found and opened for force feedback"),
        Err(e) => println!("  [fail] {e}"),
    }

    println!("\nForce-effect channel (low strength, short duration):");
    // Constant force, left, 12 %, 600 ms.
    let constant = upload_constant_packet(0, 1966, 600, len);
    if probe_send(dev, "upload constant effect 0 (6a)", &constant, &mut failures) {
        probe_send(dev, "play constant (89 41)", &play_packet(0, 1, len), &mut failures);
    }
    thread::sleep(Duration::from_millis(700));
    probe_send(dev, "stop constant", &stop_effect_packet(0, len), &mut failures);
    thread::sleep(Duration::from_millis(80));

    // Sine, 15 %, 140 ms period, 600 ms.
    let sine = upload_periodic_packet(1, Waveform::Sine, 4915, 140, 600, len);
    if probe_send(dev, "upload sine effect 1 (6b)", &sine, &mut failures) {
        probe_send(dev, "play sine (89 41)", &play_packet(1, 1, len), &mut failures);
    }
    thread::sleep(Duration::from_millis(700));
    probe_send(dev, "stop sine", &stop_effect_packet(1, len), &mut failures);
    thread::sleep(Duration::from_millis(80));

    // Spring pulse, 20 %, 500 ms.
    let spring =
        upload_condition_packet(2, ConditionKind::Spring, 20, 500, len);
    if probe_send(dev, "upload spring effect 2 (64)", &spring, &mut failures) {
        probe_send(dev, "play spring (89 41)", &play_packet(2, 1, len), &mut failures);
    }
    thread::sleep(Duration::from_millis(600));
    probe_send(dev, "stop spring", &stop_effect_packet(2, len), &mut failures);
    let _ = send_packet(dev, &stop_effect_packet(2, len));

    // Leave the wheel in a neutral, usable configuration.
    thread::sleep(Duration::from_millis(80));
    println!("\nRestoring neutral live settings (900 deg, gain 100 %, auto-center on):");
    probe_send(dev, "range 900", &range_packet(900, len), &mut failures);
    probe_send(dev, "gain 100", &gain_packet(100, len), &mut failures);
    let ac_on = autocenter_packets(true, 100, len);
    probe_send(dev, "auto-center on", &ac_on[0], &mut failures);
    probe_send(dev, "auto-center 100", &ac_on[1], &mut failures);

    if failures == 0 {
        println!("\nProbe complete: Windows accepted every HID write. This does not prove the wheel\nacted on them: you should have felt a pull, a vibration and a spring.");
        0
    } else {
        println!("\nProbe finished with {failures} failed write(s).");
        1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn range_packet_matches_protocol() {
        let p = range_packet(900, 63);
        assert_eq!(p.len(), 64);
        assert_eq!(&p[..5], &[0x60, 0x08, 0x11, 0xf0, 0xd2]);
        assert!(p[5..].iter().all(|b| *b == 0));
        let p1080 = range_packet(1080, 63);
        // 1080 * 60 = 64800 = 0xFD20
        assert_eq!(&p1080[..5], &[0x60, 0x08, 0x11, 0x20, 0xfd]);
        // Clamps below 40 and above 1080.
        assert_eq!(&range_packet(10, 63)[..5], &[0x60, 0x08, 0x11, 0x60, 0x09]);
    }

    #[test]
    fn gain_packet_uses_high_byte() {
        assert_eq!(gain_packet(100, 63)[..3], [0x60, 0x02, 0xff]);
        assert_eq!(gain_packet(0, 63)[..3], [0x60, 0x02, 0x00]);
        let g50 = (0xffffu32 * 50 / 100) as u16;
        assert_eq!(gain_packet(50, 63)[2], (g50 >> 8) as u8);
        assert_eq!(gain_packet(250, 63)[2], 0xff);
    }

    #[test]
    fn autocenter_packets_arm_then_set() {
        let [arm, set] = autocenter_packets(true, 100, 63);
        assert_eq!(&arm[..4], &[0x60, 0x08, 0x04, 0x01]);
        assert_eq!(&set[..4], &[0x60, 0x08, 0x03, 0xff]);
        assert_eq!(set[4], 0xff);
        let [_, off] = autocenter_packets(false, 100, 63);
        assert_eq!(&off[..4], &[0x60, 0x08, 0x03, 0x00]);
        assert_eq!(off[4], 0x00);
    }

    #[test]
    fn open_close_and_play_packets() {
        assert_eq!(&open_packet(63)[..3], &[0x60, 0x01, 0x05]);
        assert_eq!(&close_packet(63)[..3], &[0x60, 0x01, 0x00]);
        let play = play_packet(0, 1, 63);
        assert_eq!(&play[..7], &[0x60, 0x00, 0x01, 0x89, 0x41, 0x01, 0x00]);
        let stop = stop_effect_packet(2, 63);
        assert_eq!(&stop[..5], &[0x60, 0x00, 0x03, 0x89, 0x00]);
    }

    #[test]
    fn constant_packet_layout() {
        let p = upload_constant_packet(0, -1966, 600, 63);
        assert_eq!(p.len(), 64);
        assert_eq!(&p[..4], &[0x60, 0x00, 0x01, 0x6a]);
        // -1966 = 0xF852
        assert_eq!(&p[4..6], &[0x52, 0xf8]);
        // envelope 6..14 is zero
        assert!(p[6..14].iter().all(|b| *b == 0));
        assert_eq!(p[14], 0x00);
        assert_eq!(p[15], 0x4f);
        // 600 = 0x0258
        assert_eq!(&p[16..18], &[0x58, 0x02]);
        assert_eq!(&p[20..22], &[0x00, 0x00]);
        assert_eq!(p[22], 0x00);
        assert_eq!(&p[23..25], &[0xff, 0xff]);
        assert!(p[25..].iter().all(|b| *b == 0));
    }

    #[test]
    fn sine_packet_layout() {
        let p = upload_periodic_packet(1, Waveform::Sine, 4915, 140, 600, 63);
        assert_eq!(p.len(), 64);
        assert_eq!(&p[..4], &[0x60, 0x00, 0x02, 0x6b]);
        assert_eq!(&p[4..6], &[0x33, 0x13]);
        assert_eq!(&p[6..8], &[0x00, 0x00]);
        assert_eq!(&p[8..10], &[0x00, 0x00]);
        assert_eq!(&p[10..12], &[0x8c, 0x00]);
        assert_eq!(p[12..14], [0x00, 0x80]);
        assert!(p[14..22].iter().all(|b| *b == 0));
        assert_eq!(p[22], 3);
        assert_eq!(p[23], 0x4f);
        assert_eq!(&p[24..26], &[0x58, 0x02]);
        assert_eq!(&p[31..33], &[0xff, 0xff]);
    }

    #[test]
    fn condition_packet_layout() {
        let p = upload_condition_packet(14, ConditionKind::Spring, 50, 0xffff, 63);
        assert_eq!(&p[..4], &[0x60, 0x00, 0x0f, 0x64]);
        // coefficient ~0x7ffc * 50% = 0x3ffe
        assert_eq!(&p[4..8], &[0xfe, 0x3f, 0xfe, 0x3f]);
        assert!(p[8..12].iter().all(|b| *b == 0));
        // spring saturation 0x6aa6
        assert_eq!(&p[12..16], &[0xa6, 0x6a, 0xa6, 0x6a]);
        assert_eq!(
            &p[16..24],
            &[0xfe, 0xff, 0xfe, 0xff, 0xfe, 0xff, 0xfe, 0xff]
        );
        assert_eq!(&p[24..28], &[0xa6, 0x6a, 0xa6, 0x6a]);
        assert_eq!(p[28], 0x06);
        assert_eq!(p[29], 0x4f);
        assert_eq!(&p[30..32], &[0xff, 0xff]);
        assert_eq!(p[36], 0x00);
        assert_eq!(&p[37..39], &[0xff, 0xff]);

        let d = upload_condition_packet(15, ConditionKind::Damper, 100, 1000, 63);
        assert_eq!(&d[..4], &[0x60, 0x00, 0x10, 0x64]);
        assert_eq!(&d[4..6], &[0xfc, 0x7f]);
        assert_eq!(d[28], 0x07);
    }

    #[test]
    fn parse_real_report_shape() {
        let mut report = [0u8; 64];
        report[0] = 0x07;
        report[1] = 0x67;
        report[2] = 0x7f;
        report[3] = 0xff;
        report[4] = 0x03;
        report[5] = 0xff;
        report[6] = 0x03;
        report[7] = 0xff;
        report[8] = 0x03;
        report[14] = 0x0f;
        let mut state = InputState::default();
        assert!(apply_input_report(&mut state, &report, InputLayout::Standard));
        assert_eq!(state.wheel_raw, 0x7f67);
        assert!((state.wheel + 0.0046).abs() < 0.001);
        assert_eq!(state.brake_raw, 1023);
        assert_eq!(state.gas_raw, 1023);
        assert_eq!(state.clutch_raw, 1023);
        // Released pedals must read as 0 % travel.
        assert_eq!((state.brake, state.gas, state.clutch), (0.0, 0.0, 0.0));
        assert_eq!(state.hat, -1);
        assert_eq!(state.buttons, 0);
        assert!(!state.pedals_present);
        assert_eq!(state.report_count, 1);
    }

    #[test]
    fn parse_buttons_pedals_and_hat() {
        let mut report = [0u8; 64];
        report[0] = 0x07;
        report[1..3].copy_from_slice(&0x8000u16.to_le_bytes());
        report[3..5].copy_from_slice(&0u16.to_le_bytes()); // brake fully pressed
        report[5..7].copy_from_slice(&512u16.to_le_bytes()); // gas half
        report[7..9].copy_from_slice(&1023u16.to_le_bytes()); // clutch released
        report[11] = 0b0000_0101; // buttons 1 and 3
        report[12] = 0b0001_0010; // buttons 10 and 13 (+ constant bits ignored)
        report[14] = 0b0000_0010; // hat direction 2 (low nibble; 0x0f is centered)
        let mut state = InputState::default();
        assert!(apply_input_report(&mut state, &report, InputLayout::Standard));
        assert_eq!(state.wheel_raw, 0x8000);
        assert!(state.wheel.abs() < 0.0001);
        assert_eq!(state.brake_raw, 0);
        assert_eq!(state.gas_raw, 512);
        assert_eq!(state.clutch_raw, 1023);
        assert!((state.brake - 1.0).abs() < 1e-6);
        assert!((state.gas - 0.5).abs() < 0.001);
        assert!((state.clutch - 0.0).abs() < 1e-6);
        assert_eq!(state.buttons, 0x1205);
        assert_eq!(state.hat, 2);
        assert!(state.pedals_present);
        // A non-wheel report is ignored.
        let junk = [0x01u8; 64];
        assert!(!apply_input_report(&mut state, &junk, InputLayout::Standard));
        assert_eq!(state.report_count, 1);
    }

    #[test]
    fn wheel_table_is_consistent() {
        for (i, w) in WHEELS.iter().enumerate() {
            assert!(w.min_range < w.max_range && w.max_range <= 1080);
            assert!(WHEELS[i + 1..].iter().all(|o| o.pid != w.pid));
            assert!(RECOGNISED.iter().all(|(p, _)| *p != w.pid));
        }
        assert_eq!(model_for_pid(0xb696).unwrap().max_range, 900);
        assert!(model_for_pid(0xb677).is_none());
        assert!(unsupported_detail(0xb677, None).starts_with("T150"));
    }

    #[test]
    fn parse_other_layouts() {
        // T248: buttons start at byte 15, D-pad is the low nibble of byte 19.
        let mut r = [0u8; 64];
        r[0] = 0x07;
        r[3..9].copy_from_slice(&[0xff, 0x03, 0xff, 0x03, 0xff, 0x03]);
        r[15] = 0x01;
        r[18] = 0x02; // button 26
        r[19] = 0x04;
        let mut s = InputState::default();
        assert!(apply_input_report(&mut s, &r, InputLayout::T248));
        assert_eq!((s.buttons, s.hat), (0x0200_0001, 4));

        // T300 F1 mode: 25 buttons, D-pad in the high nibble of byte 14.
        let mut r = [0u8; 64];
        r[0] = 0x07;
        r[11] = 0x01;
        r[14] = 0xf1; // button 25, D-pad centred
        let mut s = InputState::default();
        assert!(apply_input_report(&mut s, &r, InputLayout::Advanced));
        assert_eq!((s.buttons, s.hat), (0x0100_0001, -1));

        // T300 PS4 mode: report 1 with 16-bit axes from byte 43.
        let mut r = [0u8; 64];
        r[0] = 0x01;
        r[5] = 0x18; // button 1, D-pad centred
        r[43..51].copy_from_slice(&[0x00, 0x80, 0x00, 0x00, 0xff, 0xff, 0xff, 0xff]);
        let mut s = InputState::default();
        assert!(apply_input_report(&mut s, &r, InputLayout::Ps4));
        assert_eq!((s.wheel_raw, s.buttons, s.hat), (0x8000, 1, -1));
        assert_eq!((s.gas, s.brake), (1.0, 0.0));
    }

    #[test]
    fn ramp_and_waveform_layout() {
        let left = upload_ramp_packet(1, 8000, 600, 63);
        assert_eq!(&left[..4], &[0x60, 0x00, 0x02, 0x6b]);
        assert_eq!(&left[4..8], &[0xa0, 0x0f, 0xa0, 0x0f]); // 4000, 4000
        assert_eq!(&left[10..14], &[0x58, 0x02, 0x00, 0x80]);
        assert_eq!(&left[22..26], &[0x04, 0x4f, 0x58, 0x02]);
        let right = upload_ramp_packet(1, -8000, 600, 63);
        assert_eq!(&right[4..8], &[0xa0, 0x0f, 0x60, 0xf0]); // 4000, -4000
        assert_eq!(right[22], 0x05);
        let square = upload_periodic_packet(1, Waveform::Square, 100, 300, 600, 63);
        assert_eq!(square[22], 1);
    }
}
