//! The only writer of the Windows tray image. Coalesce headset and theme
//! changes, and keep the COM meter on its own thread.
use super::{data_dir, paired_name, tray_icon, AppState, TRAY};
use crate::wave_pixels::{pixels, Bars};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{sync_channel, SyncSender};
use std::time::{Duration, Instant};
use tauri::{image::Image, AppHandle, Manager};
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Media::Audio::{
    eRender, Endpoints::IAudioMeterInformation, IMMDeviceEnumerator, MMDeviceEnumerator,
    DEVICE_STATE_ACTIVE,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_MULTITHREADED, STGM_READ,
};
use windows::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPI_GETCLIENTAREAANIMATION};

struct Monitor {
    enabled: AtomicBool,
    wake: SyncSender<()>,
}

pub fn enabled() -> bool {
    !data_dir().join("classic-tray").exists()
}

pub fn set_enabled(app: &AppHandle, enabled: bool) {
    let dir = data_dir();
    let path = dir.join("classic-tray");
    let result = if enabled {
        std::fs::remove_file(path)
    } else {
        std::fs::create_dir_all(dir).and_then(|_| std::fs::write(path, []))
    };
    if let Err(err) = result {
        eprintln!("Could not save tray preference: {err}");
    }
    app.state::<Monitor>()
        .enabled
        .store(enabled, Ordering::Relaxed);
    refresh(app);
}

pub fn refresh(app: &AppHandle) {
    if let Some(monitor) = app.try_state::<Monitor>() {
        let _ = monitor.wake.try_send(());
    }
}

pub fn start(app: &AppHandle) -> std::io::Result<()> {
    let (wake, changes) = sync_channel(1);
    app.manage(Monitor {
        enabled: AtomicBool::new(enabled()),
        wake,
    });
    let app = app.clone();
    std::thread::Builder::new()
        .name("qcbuddy-meter".into())
        .spawn(move || {
            let com = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).is_ok() };
            let mut meters = Vec::new();
            let mut name = String::new();
            let mut bars = Bars::default();
            let mut shown = None;
            let mut retry = Instant::now();
            let mut battery = None;
            let mut changed = true;
            loop {
                if changed {
                    let state = app.state::<AppState>().latest.get().map(|s| s.state);
                    let connected = state.as_ref().filter(|s| s.link.is_connected());
                    battery = connected.and_then(|s| s.battery);
                    let enabled = app.state::<Monitor>().enabled.load(Ordering::Relaxed);
                    let next = connected
                        .filter(|_| enabled && battery.is_some())
                        .map(paired_name)
                        .unwrap_or("")
                        .trim_start_matches("LE-");
                    if next != name {
                        name = next.to_owned();
                        meters.clear();
                        bars = Bars::default();
                        retry = Instant::now();
                    }
                }
                if com && !name.is_empty() && Instant::now() >= retry {
                    if !animations_enabled() {
                        meters.clear();
                    } else if meters.is_empty() {
                        meters = open_meters(&name).unwrap_or_default();
                    }
                    retry = Instant::now() + Duration::from_secs(3);
                }
                // A headset can expose separate stereo and hands-free outputs.
                let peak = meters
                    .iter()
                    .filter_map(|m| unsafe { m.GetPeakValue().ok() })
                    .reduce(f32::max);
                if peak.is_none() {
                    meters.clear();
                    bars = Bars::default();
                }
                let light = app.state::<AppState>().light_taskbar.load(Ordering::SeqCst);
                let wave = (!name.is_empty()).then(|| bars.sample(peak.unwrap_or_default()));
                let look = (battery, light, wave);
                if shown != Some(look) {
                    let Some(tray) = app.tray_by_id(TRAY) else {
                        break;
                    };
                    let image = match (battery, wave) {
                        (Some(level), Some(heights)) => {
                            Image::new_owned(pixels(level, light, heights), 32, 32)
                        }
                        _ => tray_icon(battery, light),
                    };
                    if tray.set_icon(Some(image)).is_ok() {
                        shown = Some(look);
                    }
                }
                changed = if name.is_empty() {
                    if changes.recv().is_err() {
                        break;
                    }
                    true
                } else {
                    let delay = if meters.is_empty() {
                        3000
                    } else if bars.active() {
                        100
                    } else {
                        250
                    };
                    changes.recv_timeout(Duration::from_millis(delay)).is_ok()
                };
            }
            drop(meters);
            if com {
                unsafe { CoUninitialize() };
            }
        })?;
    Ok(())
}

fn animations_enabled() -> bool {
    let mut enabled = 0i32;
    unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some(std::ptr::addr_of_mut!(enabled).cast()),
            Default::default(),
        )
        .is_ok()
            && enabled != 0
    }
}

// Read only the peak level for the paired headset. Never open a capture stream.
fn open_meters(name: &str) -> Option<Vec<IAudioMeterInformation>> {
    let mut meters = Vec::new();
    let hint = name.to_lowercase();
    unsafe {
        let devices: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
        let outputs = devices
            .EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)
            .ok()?;
        for i in 0..outputs.GetCount().ok()? {
            let Ok(device) = outputs.Item(i) else {
                continue;
            };
            let Ok(store) = device.OpenPropertyStore(STGM_READ) else {
                continue;
            };
            let Ok(label) = store.GetValue(&PKEY_Device_FriendlyName) else {
                continue;
            };
            if label.to_string().to_lowercase().contains(&hint) {
                if let Ok(meter) = device.Activate(CLSCTX_ALL, None) {
                    meters.push(meter);
                }
            }
        }
    }
    Some(meters)
}
