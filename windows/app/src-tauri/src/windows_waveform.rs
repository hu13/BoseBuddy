//! The only writer of the Windows tray image. Coalesce headset and theme
//! changes, and keep the COM meter on its own thread.
use super::{data_dir, tray_icon, AppState, TRAY};
use crate::wave_pixels::{pixels, Bars};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{sync_channel, SyncSender};
use std::time::{Duration, Instant};
use tauri::{image::Image, AppHandle, Manager};
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_ContainerId;
use windows::Win32::Media::Audio::{
    eRender, Endpoints::IAudioMeterInformation, IMMDeviceEnumerator, MMDeviceEnumerator,
    DEVICE_STATE_ACTIVE,
};
use windows::Win32::System::Com::StructuredStorage::PropVariantToGUID;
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
    let Some(monitor) = app.try_state::<Monitor>() else {
        return;
    };
    let dir = data_dir();
    let path = dir.join("classic-tray");
    let result = if enabled {
        std::fs::remove_file(path).or_else(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                Ok(())
            } else {
                Err(e)
            }
        })
    } else {
        std::fs::create_dir_all(dir).and_then(|_| std::fs::write(path, []))
    };
    if let Err(err) = result {
        eprintln!("Could not save tray preference: {err}");
    }
    monitor.enabled.store(enabled, Ordering::Relaxed);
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
            let mut address = String::new();
            let mut idle_since = Instant::now();
            let mut rescan = Instant::now();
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
                        .and_then(|s| s.connected_address.as_deref())
                        .unwrap_or("");
                    if next != address {
                        address = next.to_owned();
                        idle_since = Instant::now();
                        meters.clear();
                        bars = Bars::default();
                        retry = Instant::now();
                    }
                }
                if com && !address.is_empty() && Instant::now() >= retry {
                    if !animations_enabled() {
                        meters.clear();
                    } else if meters.is_empty() || Instant::now() >= rescan {
                        meters = open_meters(&address).unwrap_or_default();
                        rescan = Instant::now() + Duration::from_secs(30);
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
                }
                let light = app.state::<AppState>().light_taskbar.load(Ordering::SeqCst);
                let wave = bars.frame(peak);
                if bars.active() {
                    idle_since = Instant::now();
                }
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
                changed = if address.is_empty() || !com {
                    if changes.recv().is_err() {
                        break;
                    }
                    true
                } else {
                    let delay = if meters.is_empty() {
                        3000
                    } else {
                        bars.delay_ms(idle_since.elapsed().as_secs())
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
fn open_meters(address: &str) -> Option<Vec<IAudioMeterInformation>> {
    let mut meters = Vec::new();
    let ids = qcbuddy_core::platform::headset_containers(address);
    if ids.is_empty() {
        return None;
    }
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
            let Ok(value) = store.GetValue(&PKEY_Device_ContainerId) else {
                continue;
            };
            if PropVariantToGUID(&value).is_ok_and(|id| ids.contains(&id)) {
                if let Ok(meter) = device.Activate(CLSCTX_ALL, None) {
                    meters.push(meter);
                }
            }
        }
    }
    Some(meters)
}
