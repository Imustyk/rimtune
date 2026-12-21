//! Force tests through DirectInput.
//!
//! On Windows the Thrustmaster driver (tmhidusb.sys) only enables the wheel's
//! force-feedback motors for a program that uses FFB through DirectInput, the
//! way games and the official control panel do. Effects written straight to
//! the HID device are ignored unless such a program is running, so RimTune
//! plays its force tests through DirectInput and releases the wheel as soon
//! as each test ends, so games can take it again.

use crate::hardware::TestKind;

/// DirectInput's full-scale value for magnitudes, gains and coefficients.
pub const DI_MAX: i32 = 10_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wave {
    Sine,
    Square,
    Triangle,
    SawUp,
    SawDown,
}

/// What a test asks DirectInput to play, in DirectInput units.
/// Negative forces push the rim to the left.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    Constant(i32),
    Ramp { start: i32, end: i32 },
    Periodic { wave: Wave, magnitude: u32, period_us: u32 },
    Spring(i32),
    Damper(i32),
}

pub fn effect_for(kind: TestKind, strength: u8) -> Effect {
    let level = DI_MAX * strength.min(100) as i32 / 100;
    let periodic = |wave, period_ms: u32| Effect::Periodic {
        wave,
        magnitude: level as u32,
        period_us: period_ms * 1000,
    };
    match kind {
        TestKind::PullLeft => Effect::Constant(-level),
        TestKind::PullRight => Effect::Constant(level),
        TestKind::RampLeft => Effect::Ramp { start: 0, end: -level },
        TestKind::RampRight => Effect::Ramp { start: 0, end: level },
        TestKind::Sine => periodic(Wave::Sine, 300),
        TestKind::Square => periodic(Wave::Square, 300),
        TestKind::Triangle => periodic(Wave::Triangle, 300),
        TestKind::SawUp => periodic(Wave::SawUp, 300),
        TestKind::SawDown => periodic(Wave::SawDown, 300),
        TestKind::Rumble => periodic(Wave::Sine, 50),
        TestKind::Spring => Effect::Spring(level),
        TestKind::Damper => Effect::Damper(level),
    }
}

#[cfg(windows)]
mod imp {
    use super::{Effect, Wave, DI_MAX};
    use std::cell::RefCell;
    use std::ffi::c_void;
    use windows::core::{Interface, BOOL, GUID};
    use windows::Win32::Devices::HumanInterfaceDevice::*;
    use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::System::Threading::GetCurrentProcessId;
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowTextW, GetWindowThreadProcessId,
    };

    /// Offset of the steering axis in our one-axis data format. Effects
    /// name their axis by this offset (DIEFF_OBJECTOFFSETS).
    const DIJOFS_X: u32 = 0;

    /// Set a minimal data format: just the steering axis. RimTune reads
    /// input over HID, so DirectInput only needs an axis to put forces on.
    unsafe fn set_axis_format(device: &IDirectInputDevice8W) -> windows::core::Result<()> {
        let mut objects = [DIOBJECTDATAFORMAT {
            pguid: &GUID_XAxis,
            dwOfs: DIJOFS_X,
            dwType: DIDFT_AXIS | DIDFT_ANYINSTANCE,
            dwFlags: 0,
        }];
        let mut format = DIDATAFORMAT {
            dwSize: size_of::<DIDATAFORMAT>() as u32,
            dwObjSize: size_of::<DIOBJECTDATAFORMAT>() as u32,
            dwFlags: DIDF_ABSAXIS,
            dwDataSize: 4,
            dwNumObjs: 1,
            rgodf: objects.as_mut_ptr(),
        };
        // DirectInput copies the format, so the locals may go out of scope.
        unsafe { device.SetDataFormat(&mut format) }
    }

    struct Session {
        pid: u16,
        _di: IDirectInput8W,
        device: IDirectInputDevice8W,
        effect: Option<IDirectInputEffect>,
        acquired: bool,
    }

    thread_local! {
        static SESSION: RefCell<Option<Session>> = const { RefCell::new(None) };
    }

    struct Search {
        pid: u16,
        found: Option<GUID>,
    }

    unsafe extern "system" fn on_device(inst: *mut DIDEVICEINSTANCEW, ctx: *mut c_void) -> BOOL {
        let search = unsafe { &mut *(ctx as *mut Search) };
        let inst = unsafe { &*inst };
        // guidProduct.data1 is MAKELONG(vendor id, product id).
        let vid = (inst.guidProduct.data1 & 0xffff) as u16;
        let pid = (inst.guidProduct.data1 >> 16) as u16;
        if vid == 0x044f && (pid == search.pid || search.found.is_none()) {
            search.found = Some(inst.guidInstance);
            if pid == search.pid {
                return BOOL(DIENUM_STOP as i32);
            }
        }
        BOOL(DIENUM_CONTINUE as i32)
    }

    unsafe extern "system" fn on_window(hwnd: HWND, out: LPARAM) -> BOOL {
        let mut pid = 0u32;
        unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
        if pid == unsafe { GetCurrentProcessId() } {
            let mut buf = [0u16; 64];
            let n = unsafe { GetWindowTextW(hwnd, &mut buf) } as usize;
            if String::from_utf16_lossy(&buf[..n]) == "RimTune" {
                unsafe { *(out.0 as *mut HWND) = hwnd };
                return BOOL(0);
            }
        }
        BOOL(1)
    }

    fn main_window() -> Option<HWND> {
        let mut hwnd = HWND::default();
        let _ = unsafe { EnumWindows(Some(on_window), LPARAM(&mut hwnd as *mut HWND as isize)) };
        (!hwnd.is_invalid()).then_some(hwnd)
    }

    fn open(pid: u16, cooperate: bool) -> Result<Session, String> {
        unsafe {
            let module = GetModuleHandleW(None).map_err(|e| format!("GetModuleHandle: {e}"))?;
            let mut raw: *mut c_void = std::ptr::null_mut();
            DirectInput8Create(
                HINSTANCE(module.0),
                DIRECTINPUT_VERSION,
                &IDirectInput8W::IID,
                &mut raw,
                None,
            )
            .map_err(|e| format!("DirectInput8Create failed: {e}"))?;
            let di = IDirectInput8W::from_raw(raw);

            let mut search = Search { pid, found: None };
            di.EnumDevices(
                DI8DEVCLASS_GAMECTRL,
                Some(on_device),
                &mut search as *mut Search as *mut c_void,
                DIEDFL_ATTACHEDONLY | DIEDFL_FORCEFEEDBACK,
            )
            .map_err(|e| format!("DirectInput device list failed: {e}"))?;
            let guid = search.found.ok_or_else(|| {
                "DirectInput sees no Thrustmaster force-feedback wheel (is the Thrustmaster driver installed?)"
                    .to_string()
            })?;

            let mut device: Option<IDirectInputDevice8W> = None;
            di.CreateDevice(&guid, &mut device, None)
                .map_err(|e| format!("DirectInput CreateDevice failed: {e}"))?;
            let device = device.ok_or("DirectInput returned no device")?;
            set_axis_format(&device).map_err(|e| format!("SetDataFormat failed: {e}"))?;
            if cooperate {
                let hwnd = main_window().ok_or("RimTune window not found for DirectInput")?;
                device
                    .SetCooperativeLevel(hwnd, DISCL_EXCLUSIVE | DISCL_BACKGROUND)
                    .map_err(|e| format!("SetCooperativeLevel failed: {e}"))?;
            }
            Ok(Session {
                pid,
                _di: di,
                device,
                effect: None,
                acquired: false,
            })
        }
    }

    fn set_dword(device: &IDirectInputDevice8W, prop: &GUID, value: u32) {
        let mut p = DIPROPDWORD {
            diph: DIPROPHEADER {
                dwSize: std::mem::size_of::<DIPROPDWORD>() as u32,
                dwHeaderSize: std::mem::size_of::<DIPROPHEADER>() as u32,
                dwObj: 0,
                dwHow: DIPH_DEVICE,
            },
            dwData: value,
        };
        // Property GUIDs are small integers passed as pointers (MAKEDIPROP).
        let key = prop.data1 as usize as *const GUID;
        let _ = unsafe { device.SetProperty(key, &mut p.diph) };
    }

    fn play(session: &mut Session, effect: Effect, duration_ms: u32) -> Result<(), String> {
        stop_effect(session);
        unsafe {
            if !session.acquired {
                session
                    .device
                    .Acquire()
                    .map_err(|e| format!("Could not take the wheel through DirectInput (is a game using it?): {e}"))?;
                session.acquired = true;
                // Our own effect should be the only force while it plays.
                set_dword(&session.device, &DIPROP_AUTOCENTER, 0);
                set_dword(&session.device, &DIPROP_FFGAIN, DI_MAX as u32);
            }

            let mut axes = [DIJOFS_X];
            let mut direction = [0i32];
            let mut constant = DICONSTANTFORCE { lMagnitude: 0 };
            let mut ramp = DIRAMPFORCE { lStart: 0, lEnd: 0 };
            let mut periodic = DIPERIODIC {
                dwMagnitude: 0,
                lOffset: 0,
                dwPhase: 0,
                dwPeriod: 0,
            };
            let mut condition = DICONDITION {
                lOffset: 0,
                lPositiveCoefficient: 0,
                lNegativeCoefficient: 0,
                dwPositiveSaturation: DI_MAX as u32,
                dwNegativeSaturation: DI_MAX as u32,
                lDeadBand: 0,
            };
            let (guid, params, size): (GUID, *mut c_void, usize) = match effect {
                Effect::Constant(level) => {
                    constant.lMagnitude = level;
                    (GUID_ConstantForce, &mut constant as *mut _ as _, size_of::<DICONSTANTFORCE>())
                }
                Effect::Ramp { start, end } => {
                    ramp.lStart = start;
                    ramp.lEnd = end;
                    (GUID_RampForce, &mut ramp as *mut _ as _, size_of::<DIRAMPFORCE>())
                }
                Effect::Periodic { wave, magnitude, period_us } => {
                    periodic.dwMagnitude = magnitude;
                    periodic.dwPeriod = period_us;
                    let guid = match wave {
                        Wave::Sine => GUID_Sine,
                        Wave::Square => GUID_Square,
                        Wave::Triangle => GUID_Triangle,
                        Wave::SawUp => GUID_SawtoothUp,
                        Wave::SawDown => GUID_SawtoothDown,
                    };
                    (guid, &mut periodic as *mut _ as _, size_of::<DIPERIODIC>())
                }
                Effect::Spring(c) | Effect::Damper(c) => {
                    condition.lPositiveCoefficient = c;
                    condition.lNegativeCoefficient = c;
                    let guid = if matches!(effect, Effect::Spring(_)) { GUID_Spring } else { GUID_Damper };
                    (guid, &mut condition as *mut _ as _, size_of::<DICONDITION>())
                }
            };

            let mut desc = DIEFFECT {
                dwSize: size_of::<DIEFFECT>() as u32,
                dwFlags: DIEFF_CARTESIAN | DIEFF_OBJECTOFFSETS,
                dwDuration: duration_ms.saturating_mul(1000),
                dwSamplePeriod: 0,
                dwGain: DI_MAX as u32,
                dwTriggerButton: DIEB_NOTRIGGER,
                dwTriggerRepeatInterval: 0,
                cAxes: 1,
                rgdwAxes: axes.as_mut_ptr(),
                rglDirection: direction.as_mut_ptr(),
                lpEnvelope: std::ptr::null_mut(),
                cbTypeSpecificParams: size as u32,
                lpvTypeSpecificParams: params,
                dwStartDelay: 0,
            };
            let mut created: Option<IDirectInputEffect> = None;
            session
                .device
                .CreateEffect(&guid, &mut desc, &mut created, None)
                .map_err(|e| format!("DirectInput CreateEffect failed: {e}"))?;
            let created = created.ok_or("DirectInput returned no effect")?;
            created
                .Start(1, 0)
                .map_err(|e| format!("DirectInput could not start the effect: {e}"))?;
            session.effect = Some(created);
        }
        Ok(())
    }

    fn stop_effect(session: &mut Session) {
        if let Some(effect) = session.effect.take() {
            unsafe {
                let _ = effect.Stop();
                let _ = effect.Unload();
            }
        }
    }

    pub fn play_test(pid: u16, effect: Effect, duration_ms: u32) -> Result<(), String> {
        SESSION.with(|cell| {
            let mut slot = cell.borrow_mut();
            if slot.as_ref().map(|s| s.pid != pid).unwrap_or(false) {
                release_session(slot.take());
            }
            if slot.is_none() {
                *slot = Some(open(pid, true)?);
            }
            let session = slot.as_mut().expect("session just opened");
            let result = play(session, effect, duration_ms);
            if result.is_err() {
                // Start fresh next time; the device may have been unplugged.
                release_session(slot.take());
            }
            result
        })
    }

    fn release_session(session: Option<Session>) {
        if let Some(mut session) = session {
            stop_effect(&mut session);
            if session.acquired {
                let _ = unsafe { session.device.Unacquire() };
            }
        }
    }

    /// Stop any test and hand the wheel back to the driver and games.
    pub fn release() {
        SESSION.with(|cell| {
            if let Some(session) = cell.borrow_mut().as_mut() {
                stop_effect(session);
                if session.acquired {
                    let _ = unsafe { session.device.Unacquire() };
                    session.acquired = false;
                }
            }
        });
    }

    /// Drop everything, for disconnect and shutdown.
    pub fn close() {
        SESSION.with(|cell| release_session(cell.borrow_mut().take()));
    }

    /// Used by `--probe`: can DirectInput open the wheel for force feedback?
    pub fn check(pid: u16) -> Result<(), String> {
        let session = open(pid, false)?;
        release_session(Some(session));
        Ok(())
    }
}

#[cfg(not(windows))]
mod imp {
    use super::Effect;

    pub fn play_test(_pid: u16, _effect: Effect, _duration_ms: u32) -> Result<(), String> {
        Err("DirectInput is only available on Windows".into())
    }
    pub fn release() {}
    pub fn close() {}
    pub fn check(_pid: u16) -> Result<(), String> {
        Err("DirectInput is only available on Windows".into())
    }
}

pub use imp::{check, close, play_test, release};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn directions_and_scale() {
        assert_eq!(effect_for(TestKind::PullLeft, 50), Effect::Constant(-5000));
        assert_eq!(effect_for(TestKind::PullRight, 50), Effect::Constant(5000));
        assert_eq!(
            effect_for(TestKind::RampLeft, 20),
            Effect::Ramp { start: 0, end: -2000 }
        );
        assert_eq!(
            effect_for(TestKind::Rumble, 10),
            Effect::Periodic { wave: Wave::Sine, magnitude: 1000, period_us: 50_000 }
        );
        assert_eq!(effect_for(TestKind::Damper, 100), Effect::Damper(DI_MAX));
    }
}
