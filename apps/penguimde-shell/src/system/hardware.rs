use iced::Subscription;
use iced::futures::channel::mpsc as futures_mpsc;
use iced::futures::{SinkExt, StreamExt};
use libpulse_binding::callbacks::ListResult;
use libpulse_binding::context::subscribe::{Facility, InterestMaskSet, Operation};
use libpulse_binding::context::{Context, FlagSet as ContextFlagSet, State as ContextState};
use libpulse_binding::mainloop::standard::{IterateResult, Mainloop};
use libpulse_binding::volume::Volume;
use penguimde_core::spawn_detached;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;
use tokio::sync::watch;
use zbus::message::Type as MessageType;
use zbus::zvariant::{OwnedObjectPath, OwnedValue};
use zbus::{Connection, MatchRule, MessageStream};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WifiNetwork {
    pub ssid: String,
    pub signal: u8,
    pub security: String,
    pub active: bool,
    pub saved: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BluetoothDevice {
    pub mac: String,
    pub name: String,
    pub connected: bool,
    pub paired: bool,
}

#[derive(Debug, Clone)]
pub struct WifiActionResult {
    pub enabled: Option<bool>,
    pub networks: Vec<WifiNetwork>,
    pub active_ssid: Option<String>,
    pub status_msg: Option<String>,
}

#[derive(Debug, Clone)]
pub struct BluetoothActionResult {
    pub enabled: Option<bool>,
    pub devices: Vec<BluetoothDevice>,
    pub connected_name: Option<String>,
    pub status_msg: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BatteryInfo {
    pub pct: u32,
    pub charging: bool,
    pub status: String,
    pub health_pct: Option<f32>,
    pub power_w: Option<f32>,
    pub voltage_v: Option<f32>,
    pub time_remaining: Option<String>,
    pub cycles: Option<u32>,
    pub energy_now_wh: Option<f32>,
    pub energy_full_wh: Option<f32>,
    pub energy_design_wh: Option<f32>,
    pub model: Option<String>,
    pub manufacturer: Option<String>,
    pub technology: Option<String>,
    pub ac_online: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioDevice {
    pub id: String,
    pub name: String,
    pub description: String,
    pub is_default: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HardwareStatus {
    pub volume_pct: u32,
    pub muted: bool,
    pub mic_volume_pct: u32,
    pub mic_muted: bool,
    pub audio_outputs: Vec<AudioDevice>,
    pub audio_inputs: Vec<AudioDevice>,
    pub is_notebook: bool,
    pub has_backlight: bool,
    pub brightness_pct: u32,
    pub battery_pct: Option<u32>,
    pub battery_charging: bool,
    pub battery_info: Option<BatteryInfo>,
    pub wifi_enabled: bool,
    pub wifi_ssid: Option<String>,
    pub bt_enabled: bool,
    pub bt_connected_name: Option<String>,
    pub power_profile: String,
    pub cpu_pct: u32,
    pub ram_used_gb: f32,
    pub ram_total_gb: f32,
    pub media_available: bool,
    pub media_playing: bool,
    pub media_title: String,
    pub media_artist: String,
}

impl Default for HardwareStatus {
    fn default() -> Self {
        let is_notebook = detect_is_notebook();
        let has_backlight = is_notebook && backlight_device().is_some();
        Self {
            volume_pct: 50,
            muted: false,
            mic_volume_pct: 70,
            mic_muted: false,
            audio_outputs: Vec::new(),
            audio_inputs: Vec::new(),
            is_notebook,
            has_backlight,
            brightness_pct: 80,
            battery_pct: None,
            battery_charging: false,
            battery_info: None,
            wifi_enabled: false,
            wifi_ssid: None,
            bt_enabled: false,
            bt_connected_name: None,
            power_profile: "balanced".to_string(),
            cpu_pct: 0,
            ram_used_gb: 0.0,
            ram_total_gb: 0.0,
            media_available: false,
            media_playing: false,
            media_title: String::new(),
            media_artist: String::new(),
        }
    }
}

#[derive(Debug, Clone)]
struct BacklightDeviceInfo {
    dev_name: String,
    brightness_path: PathBuf,
    actual_brightness_path: PathBuf,
    max_brightness: f32,
}

const NO_PENDING_BRIGHTNESS: u32 = u32::MAX;

static PREV_CPU_SAMPLES: Mutex<(u64, u64)> = Mutex::new((0, 0));
static BACKLIGHT_INFO: OnceLock<Option<BacklightDeviceInfo>> = OnceLock::new();
static RFKILL_BT_PATHS: OnceLock<Vec<(PathBuf, PathBuf)>> = OnceLock::new();
static PENDING_BRIGHTNESS: AtomicU32 = AtomicU32::new(NO_PENDING_BRIGHTNESS);
static BRIGHTNESS_WORKER_RUNNING: AtomicBool = AtomicBool::new(false);

impl HardwareStatus {
    /// Zero-subprocess instant poll reading only `/proc` and `/sys` (ideal for shell boot).
    pub fn poll_in_process() -> Self {
        let brightness_pct = read_brightness();
        let (battery_pct, battery_charging, battery_info) = read_battery_detailed();
        let bt_enabled = read_bluetooth_rfkill();
        let power_profile = read_power_profile_sysfs().unwrap_or_else(|| "balanced".to_string());
        let cpu_pct = read_cpu_pct();
        let (ram_used_gb, ram_total_gb) = read_ram_gb();
        Self {
            brightness_pct,
            battery_pct,
            battery_charging,
            battery_info,
            bt_enabled,
            power_profile,
            cpu_pct,
            ram_used_gb,
            ram_total_gb,
            ..Self::default()
        }
    }

    fn refresh_in_process(&mut self) {
        if PENDING_BRIGHTNESS.load(Ordering::Relaxed) == NO_PENDING_BRIGHTNESS {
            self.brightness_pct = read_brightness();
        }
        let (bat, chg, info) = read_battery_detailed();
        self.battery_pct = bat;
        self.battery_charging = chg;
        self.battery_info = info;
        self.bt_enabled = read_bluetooth_rfkill();
        if let Some(p) = read_power_profile_sysfs() {
            self.power_profile = p;
        }
        self.cpu_pct = read_cpu_pct();
        let (used, total) = read_ram_gb();
        self.ram_used_gb = used;
        self.ram_total_gb = total;
    }

    /// Fast, lightweight poll that reads `/sys` and `/proc` directly in-process
    /// and queries audio/media concurrently with minimal subprocess overhead.
    pub fn poll_fast(prev: Option<&Self>) -> Self {
        let ((volume_pct, muted), (media_available, media_playing, media_title, media_artist)) =
            std::thread::scope(|s| {
                let h_media = s.spawn(read_media);
                let vol = read_volume();
                let media = h_media
                    .join()
                    .unwrap_or_else(|_| (false, false, String::new(), String::new()));
                (vol, media)
            });

        let brightness_pct = read_brightness();
        let (battery_pct, battery_charging, battery_info) = read_battery_detailed();
        let cpu_pct = read_cpu_pct();
        let (ram_used_gb, ram_total_gb) = read_ram_gb();
        let bt_enabled = read_bluetooth_rfkill();

        let (wifi_enabled, wifi_ssid, bt_connected_name, power_profile) = if let Some(p) = prev {
            (
                p.wifi_enabled,
                p.wifi_ssid.clone(),
                p.bt_connected_name.clone(),
                p.power_profile.clone(),
            )
        } else {
            std::thread::scope(|s| {
                let h_pp = s.spawn(read_power_profile);
                let h_bt = s.spawn(move || {
                    if bt_enabled {
                        query_bluetooth_connected_name()
                    } else {
                        None
                    }
                });
                let (we, ws) = read_wifi();
                (
                    we,
                    ws,
                    h_bt.join().unwrap_or(None),
                    h_pp.join().unwrap_or_else(|_| "balanced".to_string()),
                )
            })
        };

        Self {
            volume_pct,
            muted,
            brightness_pct,
            battery_pct,
            battery_charging,
            battery_info,
            wifi_enabled,
            wifi_ssid,
            bt_enabled,
            bt_connected_name,
            power_profile,
            cpu_pct,
            ram_used_gb,
            ram_total_gb,
            media_available,
            media_playing,
            media_title,
            media_artist,
            ..Self::default()
        }
    }

    /// Full poll including Wi-Fi SSID, Bluetooth, and Power Profile.
    pub fn poll() -> Self {
        Self::poll_fast(None)
    }
}

/// Event-driven subscription combining PulseAudio (`libpulse-binding`), D-Bus (`zbus`),
/// and zero-allocation `/proc` + `/sys` sampling (0 subprocesses in steady state).
pub fn subscribe_hardware() -> Subscription<HardwareStatus> {
    Subscription::run(|| {
        iced::stream::channel(
            16,
            |mut output: futures_mpsc::Sender<HardwareStatus>| async move {
                let mut status = HardwareStatus::poll_in_process();

                // 1. Spawn event-driven PulseAudio / PipeWire-Pulse volume listener
                let (vol_tx, mut vol_rx) = watch::channel((status.volume_pct, status.muted));
                spawn_pulse_listener(vol_tx);

                // 2. Connect to D-Bus session (MPRIS) and system (NetworkManager + PowerProfiles)
                let session_conn = Connection::session().await.ok();
                let system_conn = Connection::system().await.ok();

                // Initial async D-Bus queries
                if let Some(ref conn) = session_conn {
                    let (avail, playing, title, artist) = query_mpris_dbus(conn).await;
                    status.media_available = avail;
                    status.media_playing = playing;
                    status.media_title = title;
                    status.media_artist = artist;
                }
                if let Some(ref conn) = system_conn {
                    let (we, ws) = query_wifi_dbus(conn).await;
                    status.wifi_enabled = we;
                    status.wifi_ssid = ws;
                    if let Some(pp) = query_power_profile_dbus(conn).await {
                        status.power_profile = pp;
                    }
                }

                let _ = output.send(status.clone()).await;
                let mut last_sent = status.clone();

                // Subscribe to D-Bus signals (MPRIS PropertiesChanged + NameOwnerChanged, NM PropertiesChanged)
                let mut mpris_stream = match session_conn {
                    Some(ref conn) => {
                        let rule = MatchRule::builder()
                            .msg_type(MessageType::Signal)
                            .interface("org.freedesktop.DBus.Properties")
                            .ok()
                            .and_then(|b| b.member("PropertiesChanged").ok())
                            .map(|b| b.build());
                        if let Some(r) = rule {
                            let _ = conn
                                .call_method(
                                    Some("org.freedesktop.DBus"),
                                    "/org/freedesktop/DBus",
                                    Some("org.freedesktop.DBus"),
                                    "AddMatch",
                                    &(r.to_string(),),
                                )
                                .await;
                        }
                        Some(MessageStream::from(conn))
                    }
                    None => None,
                };

                let mut sys_stream = match system_conn {
                    Some(ref conn) => {
                        for sender in ["org.freedesktop.NetworkManager", "org.freedesktop.UPower"] {
                            let rule = MatchRule::builder()
                                .msg_type(MessageType::Signal)
                                .sender(sender)
                                .ok()
                                .and_then(|b| b.interface("org.freedesktop.DBus.Properties").ok())
                                .and_then(|b| b.member("PropertiesChanged").ok())
                                .map(|b| b.build());
                            if let Some(r) = rule {
                                let _ = conn
                                    .call_method(
                                        Some("org.freedesktop.DBus"),
                                        "/org/freedesktop/DBus",
                                        Some("org.freedesktop.DBus"),
                                        "AddMatch",
                                        &(r.to_string(),),
                                    )
                                    .await;
                            }
                        }
                        Some(MessageStream::from(conn))
                    }
                    None => None,
                };

                let mut sysfs_tick = tokio::time::interval(Duration::from_secs(2));
                sysfs_tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);

                loop {
                    tokio::select! {
                        _ = sysfs_tick.tick() => {
                            status.refresh_in_process();
                        }
                        res = vol_rx.changed() => {
                            if res.is_ok() {
                                let (v, m) = *vol_rx.borrow_and_update();
                                status.volume_pct = v;
                                status.muted = m;
                            }
                        }
                        Some(Ok(_msg)) = async {
                            match mpris_stream.as_mut() {
                                Some(s) => s.next().await,
                                None => std::future::pending().await,
                            }
                        } => {
                            if let Some(ref conn) = session_conn {
                                let (avail, playing, title, artist) = query_mpris_dbus(conn).await;
                                status.media_available = avail;
                                status.media_playing = playing;
                                status.media_title = title;
                                status.media_artist = artist;
                            }
                        }
                        Some(Ok(_msg)) = async {
                            match sys_stream.as_mut() {
                                Some(s) => s.next().await,
                                None => std::future::pending().await,
                            }
                        } => {
                            status.refresh_in_process();
                            if let Some(ref conn) = system_conn {
                                let (we, ws) = query_wifi_dbus(conn).await;
                                status.wifi_enabled = we;
                                status.wifi_ssid = ws;
                                if let Some(pp) = query_power_profile_dbus(conn).await {
                                    status.power_profile = pp;
                                }
                            }
                        }
                    }

                    if status != last_sent {
                        last_sent = status.clone();
                        if output.send(status.clone()).await.is_err() {
                            break;
                        }
                    }
                }
            },
        )
    })
}

fn spawn_pulse_listener(tx: watch::Sender<(u32, bool)>) {
    std::thread::Builder::new()
        .name("penguimde-pulse".into())
        .spawn(move || {
            let Some(mut mainloop) = Mainloop::new() else {
                return;
            };
            let Some(mut ctx) = Context::new(&mainloop, "penguimde-shell") else {
                return;
            };
            if ctx.connect(None, ContextFlagSet::NOFLAGS, None).is_err() {
                return;
            }
            loop {
                match mainloop.iterate(true) {
                    IterateResult::Success(_) => match ctx.get_state() {
                        ContextState::Ready => break,
                        ContextState::Failed | ContextState::Terminated => return,
                        _ => {}
                    },
                    _ => return,
                }
            }

            let ctx_rc = Rc::new(RefCell::new(ctx));
            let tx_rc = Rc::new(tx);

            let query_default_sink = {
                let ctx_rc = Rc::clone(&ctx_rc);
                let tx_rc = Rc::clone(&tx_rc);
                move || {
                    let introspect = ctx_rc.borrow().introspect();
                    let ctx_inner = Rc::clone(&ctx_rc);
                    let tx_inner = Rc::clone(&tx_rc);
                    introspect.get_server_info(move |info| {
                        if let Some(ref name) = info.default_sink_name {
                            let name = name.to_string();
                            let tx_sink = Rc::clone(&tx_inner);
                            ctx_inner.borrow().introspect().get_sink_info_by_name(
                                &name,
                                move |res| {
                                    if let ListResult::Item(sink) = res {
                                        let avg = sink.volume.avg().0 as f64;
                                        let pct = ((avg / Volume::NORMAL.0 as f64) * 100.0).round()
                                            as u32;
                                        let _ = tx_sink.send((pct, sink.mute));
                                    }
                                },
                            );
                        }
                    });
                }
            };

            query_default_sink();

            let q_cb = query_default_sink.clone();
            ctx_rc
                .borrow_mut()
                .set_subscribe_callback(Some(Box::new(move |facility, op, _| {
                    if matches!(
                        (facility, op),
                        (
                            Some(Facility::Sink | Facility::Server),
                            Some(Operation::Changed | Operation::New)
                        )
                    ) {
                        q_cb();
                    }
                })));
            ctx_rc
                .borrow_mut()
                .subscribe(InterestMaskSet::SINK | InterestMaskSet::SERVER, |_| {});

            loop {
                match mainloop.iterate(true) {
                    IterateResult::Success(_) => {
                        if tx_rc.is_closed() {
                            break;
                        }
                    }
                    _ => break,
                }
            }
        })
        .ok();
}

async fn query_mpris_dbus(conn: &Connection) -> (bool, bool, String, String) {
    let Ok(reply) = conn
        .call_method(
            Some("org.freedesktop.DBus"),
            "/org/freedesktop/DBus",
            Some("org.freedesktop.DBus"),
            "ListNames",
            &(),
        )
        .await
    else {
        return (false, false, String::new(), String::new());
    };
    let Ok(names) = reply.body().deserialize::<Vec<String>>() else {
        return (false, false, String::new(), String::new());
    };

    let mut fallback: Option<(bool, bool, String, String)> = None;
    for bus_name in names
        .into_iter()
        .filter(|n| n.starts_with("org.mpris.MediaPlayer2."))
    {
        let Ok(props_msg) = conn
            .call_method(
                Some(bus_name.as_str()),
                "/org/mpris/MediaPlayer2",
                Some("org.freedesktop.DBus.Properties"),
                "GetAll",
                &("org.mpris.MediaPlayer2.Player",),
            )
            .await
        else {
            continue;
        };
        let Ok(props) = props_msg
            .body()
            .deserialize::<HashMap<String, OwnedValue>>()
        else {
            continue;
        };

        let status = props
            .get("PlaybackStatus")
            .and_then(|v| <&str>::try_from(v).ok())
            .unwrap_or("");
        let playing = status.eq_ignore_ascii_case("Playing");
        let paused = status.eq_ignore_ascii_case("Paused");

        let mut title = String::new();
        let mut artist = String::new();
        if let Some(meta_val) = props.get("Metadata")
            && let Ok(meta) = HashMap::<String, OwnedValue>::try_from(meta_val.clone())
        {
            if let Some(t) = meta
                .get("xesam:title")
                .and_then(|v| <&str>::try_from(v).ok())
            {
                title = t.trim().to_string();
            }
            if let Some(a_val) = meta.get("xesam:artist")
                && let Ok(arr) = Vec::<String>::try_from(a_val.clone())
            {
                artist = arr.join(", ");
            }
        }
        let avail = !title.is_empty() || playing || paused;
        if playing {
            return (avail, true, title, artist);
        }
        if avail && fallback.is_none() {
            fallback = Some((true, false, title, artist));
        }
    }
    fallback.unwrap_or((false, false, String::new(), String::new()))
}

async fn query_wifi_dbus(conn: &Connection) -> (bool, Option<String>) {
    let Ok(enabled_msg) = conn
        .call_method(
            Some("org.freedesktop.NetworkManager"),
            "/org/freedesktop/NetworkManager",
            Some("org.freedesktop.DBus.Properties"),
            "Get",
            &("org.freedesktop.NetworkManager", "WirelessEnabled"),
        )
        .await
    else {
        return (false, None);
    };
    let enabled = enabled_msg
        .body()
        .deserialize::<OwnedValue>()
        .ok()
        .and_then(|v| bool::try_from(v).ok())
        .unwrap_or(false);
    if !enabled {
        return (false, None);
    }

    let Ok(primary_msg) = conn
        .call_method(
            Some("org.freedesktop.NetworkManager"),
            "/org/freedesktop/NetworkManager",
            Some("org.freedesktop.DBus.Properties"),
            "Get",
            &("org.freedesktop.NetworkManager", "PrimaryConnection"),
        )
        .await
    else {
        return (true, None);
    };
    let Ok(val) = primary_msg.body().deserialize::<OwnedValue>() else {
        return (true, None);
    };
    let Ok(conn_path) = OwnedObjectPath::try_from(val) else {
        return (true, None);
    };
    if conn_path.as_str() == "/" {
        return (true, None);
    }

    let Ok(ap_msg) = conn
        .call_method(
            Some("org.freedesktop.NetworkManager"),
            conn_path.as_str(),
            Some("org.freedesktop.DBus.Properties"),
            "Get",
            &(
                "org.freedesktop.NetworkManager.Connection.Active",
                "SpecificObject",
            ),
        )
        .await
    else {
        return (true, None);
    };
    let Ok(ap_val) = ap_msg.body().deserialize::<OwnedValue>() else {
        return (true, None);
    };
    let Ok(ap_path) = OwnedObjectPath::try_from(ap_val) else {
        return (true, None);
    };
    if ap_path.as_str() == "/" {
        return (true, None);
    }

    let Ok(ssid_msg) = conn
        .call_method(
            Some("org.freedesktop.NetworkManager"),
            ap_path.as_str(),
            Some("org.freedesktop.DBus.Properties"),
            "Get",
            &("org.freedesktop.NetworkManager.AccessPoint", "Ssid"),
        )
        .await
    else {
        return (true, None);
    };
    let ssid = ssid_msg
        .body()
        .deserialize::<OwnedValue>()
        .ok()
        .and_then(|v| {
            let bytes: Vec<u8> = v.try_into().ok()?;
            Some(String::from_utf8_lossy(&bytes).into_owned())
        })
        .filter(|s| !s.is_empty());

    (true, ssid)
}

async fn query_power_profile_dbus(conn: &Connection) -> Option<String> {
    for (dest, path, iface) in [
        (
            "org.freedesktop.UPower.PowerProfiles",
            "/org/freedesktop/UPower/PowerProfiles",
            "org.freedesktop.UPower.PowerProfiles",
        ),
        (
            "net.hadess.PowerProfiles",
            "/net/hadess/PowerProfiles",
            "net.hadess.PowerProfiles",
        ),
    ] {
        if let Ok(msg) = conn
            .call_method(
                Some(dest),
                path,
                Some("org.freedesktop.DBus.Properties"),
                "Get",
                &(iface, "ActiveProfile"),
            )
            .await
            && let Ok(val) = msg.body().deserialize::<OwnedValue>()
            && let Ok(s) = <&str>::try_from(&val)
            && !s.is_empty()
        {
            return Some(s.to_string());
        }
    }
    None
}

pub fn set_volume_pct(pct: u32) {
    let val = format!("{:.2}", (pct.min(150) as f32) / 100.0);
    spawn_detached("wpctl", &["set-volume", "@DEFAULT_AUDIO_SINK@", &val]);
}

pub fn set_volume_delta(delta: i32) {
    let arg = if delta >= 0 {
        format!("{delta}%+")
    } else {
        format!("{}%-", delta.abs())
    };
    spawn_detached(
        "wpctl",
        &["set-volume", "-l", "1.5", "@DEFAULT_AUDIO_SINK@", &arg],
    );
}

pub fn toggle_mute() {
    spawn_detached("wpctl", &["set-mute", "@DEFAULT_AUDIO_SINK@", "toggle"]);
}

pub fn set_brightness_pct(pct: u32) {
    let clamped = pct.clamp(5, 100);
    PENDING_BRIGHTNESS.store(clamped, Ordering::SeqCst);
    if BRIGHTNESS_WORKER_RUNNING
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::Relaxed)
        .is_err()
    {
        return;
    }

    if let Ok(handle) = tokio::runtime::Handle::try_current() {
        handle.spawn(async move {
            let mut logind_conn: Option<Connection> = None;
            loop {
                tokio::time::sleep(Duration::from_millis(35)).await;
                let next_pct = PENDING_BRIGHTNESS.swap(NO_PENDING_BRIGHTNESS, Ordering::SeqCst);
                if next_pct == NO_PENDING_BRIGHTNESS {
                    BRIGHTNESS_WORKER_RUNNING.store(false, Ordering::SeqCst);
                    if PENDING_BRIGHTNESS.load(Ordering::SeqCst) == NO_PENDING_BRIGHTNESS {
                        break;
                    }
                    if BRIGHTNESS_WORKER_RUNNING
                        .compare_exchange(false, true, Ordering::SeqCst, Ordering::Relaxed)
                        .is_err()
                    {
                        break;
                    }
                    continue;
                }
                apply_brightness_async(next_pct, &mut logind_conn).await;
            }
        });
    } else {
        std::thread::spawn(move || {
            loop {
                std::thread::sleep(Duration::from_millis(35));
                let next_pct = PENDING_BRIGHTNESS.swap(NO_PENDING_BRIGHTNESS, Ordering::SeqCst);
                if next_pct == NO_PENDING_BRIGHTNESS {
                    BRIGHTNESS_WORKER_RUNNING.store(false, Ordering::SeqCst);
                    if PENDING_BRIGHTNESS.load(Ordering::SeqCst) == NO_PENDING_BRIGHTNESS {
                        break;
                    }
                    if BRIGHTNESS_WORKER_RUNNING
                        .compare_exchange(false, true, Ordering::SeqCst, Ordering::Relaxed)
                        .is_err()
                    {
                        break;
                    }
                    continue;
                }
                apply_brightness_fallback_sync(next_pct);
            }
        });
    }
}

pub fn set_brightness_delta(delta: i32) {
    let current = read_brightness() as i32;
    let next = (current + delta).clamp(5, 100) as u32;
    set_brightness_pct(next);
}

/// Define o volume do microfone (0–100) via wpctl.
#[allow(dead_code)]
pub fn set_mic_volume_pct(pct: u32) {
    let pct = pct.min(100);
    let _ = Command::new("wpctl")
        .args(["set-volume", "@DEFAULT_SOURCE@", &format!("{}%", pct)])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

/// Silencia/dessilencia o microfone via wpctl.
#[allow(dead_code)]
pub fn toggle_mic_mute() {
    let _ = Command::new("wpctl")
        .args(["set-mute", "@DEFAULT_SOURCE@", "toggle"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

/// Ativa ou desativa o Night Light (tela laranja) via wlsunset.
/// intensity: 0–100 (100 = mais quente ~3000K, 0 = neutro ~6500K)
pub fn set_night_light(enabled: bool, intensity: u32) {
    if enabled {
        // Mapeia intensidade: 0 → 6500K (neutro), 100 → 3000K (máximo quente)
        let temp = 6500u32
            .saturating_sub((intensity.min(100) * 35) as u32)
            .max(3000);
        // Encerra instância anterior se houver
        let _ = Command::new("pkill")
            .args(["-x", "wlsunset"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        // Inicia wlsunset com temperatura fixa (latitude fictícia para modo manual)
        let _ = Command::new("wlsunset")
            .args(["-T", &temp.to_string(), "-t", &temp.to_string()])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
    } else {
        let _ = Command::new("pkill")
            .args(["-x", "wlsunset"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
}

#[inline]
fn raw_brightness_for_pct(pct: u32, max_brightness: f32) -> u32 {
    let clamped = pct.clamp(5, 100) as f32;
    let max = max_brightness.max(1.0);
    ((clamped / 100.0) * max).round().clamp(1.0, max) as u32
}

#[inline]
fn pct_from_raw_brightness(raw: f32, max_brightness: f32) -> u32 {
    if max_brightness <= 0.0 {
        return 80;
    }
    ((raw / max_brightness) * 100.0).round().clamp(0.0, 100.0) as u32
}

async fn apply_brightness_async(pct: u32, cached_conn: &mut Option<Connection>) {
    if let Some(dev) = backlight_device() {
        let raw_target = raw_brightness_for_pct(pct, dev.max_brightness);
        if fs::write(&dev.brightness_path, format!("{raw_target}\n")).is_ok() {
            return;
        }
        if cached_conn.is_none() {
            *cached_conn = Connection::system().await.ok();
        }
        if let Some(conn) = cached_conn.as_ref()
            && call_logind_set_brightness(conn, &dev.dev_name, raw_target)
                .await
                .is_ok()
        {
            return;
        }
    }
    tokio::task::spawn_blocking(move || apply_brightness_fallback_sync(pct))
        .await
        .ok();
}

async fn call_logind_set_brightness(
    conn: &Connection,
    dev_name: &str,
    raw_target: u32,
) -> zbus::Result<()> {
    if conn
        .call_method(
            Some("org.freedesktop.login1"),
            "/org/freedesktop/login1/session/auto",
            Some("org.freedesktop.login1.Session"),
            "SetBrightness",
            &("backlight", dev_name, raw_target),
        )
        .await
        .is_ok()
    {
        return Ok(());
    }

    for (obj_path, iface, prop) in [
        (
            "/org/freedesktop/login1/user/self",
            "org.freedesktop.login1.User",
            "Display",
        ),
        (
            "/org/freedesktop/login1/seat/seat0",
            "org.freedesktop.login1.Seat",
            "ActiveSession",
        ),
    ] {
        if let Ok(msg) = conn
            .call_method(
                Some("org.freedesktop.login1"),
                obj_path,
                Some("org.freedesktop.DBus.Properties"),
                "Get",
                &(iface, prop),
            )
            .await
            && let Ok(val) = msg.body().deserialize::<OwnedValue>()
            && let Ok((_id, session_path)) = <(String, OwnedObjectPath)>::try_from(val)
            && session_path.as_str() != "/"
            && conn
                .call_method(
                    Some("org.freedesktop.login1"),
                    session_path.as_str(),
                    Some("org.freedesktop.login1.Session"),
                    "SetBrightness",
                    &("backlight", dev_name, raw_target),
                )
                .await
                .is_ok()
        {
            return Ok(());
        }
    }

    Err(zbus::Error::Failure(
        "Não foi possível ajustar o brilho via systemd-logind.".into(),
    ))
}

fn apply_brightness_fallback_sync(pct: u32) {
    if let Some(dev) = backlight_device() {
        let raw_target = raw_brightness_for_pct(pct, dev.max_brightness);
        if fs::write(&dev.brightness_path, format!("{raw_target}\n")).is_ok() {
            return;
        }
        let raw_str = raw_target.to_string();
        if Command::new("busctl")
            .args([
                "call",
                "org.freedesktop.login1",
                "/org/freedesktop/login1/session/auto",
                "org.freedesktop.login1.Session",
                "SetBrightness",
                "ssu",
                "backlight",
                &dev.dev_name,
                &raw_str,
            ])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
        {
            return;
        }
        if Command::new("gdbus")
            .args([
                "call",
                "--system",
                "--dest",
                "org.freedesktop.login1",
                "--object-path",
                "/org/freedesktop/login1/session/auto",
                "--method",
                "org.freedesktop.login1.Session.SetBrightness",
                "backlight",
                &dev.dev_name,
                &raw_str,
            ])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
        {
            return;
        }
    }

    let arg = format!("{}%", pct.clamp(5, 100));
    let _ = Command::new("brightnessctl")
        .args(["set", &arg])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

pub async fn toggle_wifi_async(currently_enabled: bool) -> WifiActionResult {
    let target_enable = !currently_enabled;
    tokio::task::spawn_blocking(move || {
        let arg = if target_enable { "on" } else { "off" };
        let ok = Command::new("nmcli")
            .args(["radio", "wifi", arg])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success());
        if !ok {
            let rf_cmd = if target_enable { "unblock" } else { "block" };
            let _ = Command::new("rfkill")
                .args([rf_cmd, "wifi"])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
        if target_enable {
            std::thread::sleep(Duration::from_millis(600));
            let networks = query_wifi_networks(false);
            let active_ssid = query_wifi_ssid();
            WifiActionResult {
                enabled: Some(true),
                networks,
                active_ssid,
                status_msg: None,
            }
        } else {
            WifiActionResult {
                enabled: Some(false),
                networks: Vec::new(),
                active_ssid: None,
                status_msg: None,
            }
        }
    })
    .await
    .unwrap_or(WifiActionResult {
        enabled: Some(target_enable),
        networks: Vec::new(),
        active_ssid: None,
        status_msg: None,
    })
}

pub async fn scan_wifi_async(rescan: bool) -> WifiActionResult {
    tokio::task::spawn_blocking(move || {
        let networks = query_wifi_networks(rescan);
        let active_ssid = query_wifi_ssid();
        WifiActionResult {
            enabled: None,
            networks,
            active_ssid,
            status_msg: None,
        }
    })
    .await
    .unwrap_or(WifiActionResult {
        enabled: None,
        networks: Vec::new(),
        active_ssid: None,
        status_msg: Some("Falha ao buscar redes Wi-Fi.".to_string()),
    })
}

pub async fn connect_wifi_async(ssid: String, password: Option<String>) -> WifiActionResult {
    tokio::task::spawn_blocking(move || {
        let out = if let Some(ref pass) = password
            && !pass.is_empty()
        {
            Command::new("nmcli")
                .args(["dev", "wifi", "connect", &ssid, "password", pass])
                .output()
        } else if password.is_some() {
            Command::new("nmcli")
                .args(["dev", "wifi", "connect", &ssid])
                .output()
        } else {
            let up_out = Command::new("nmcli")
                .args(["connection", "up", &ssid])
                .output();
            if up_out.as_ref().is_ok_and(|o| o.status.success()) {
                up_out
            } else {
                Command::new("nmcli")
                    .args(["dev", "wifi", "connect", &ssid])
                    .output()
            }
        };

        let status_msg = match out {
            Ok(o) if o.status.success() => Some(format!("Conectado a {ssid}")),
            Ok(o) => {
                let err = String::from_utf8_lossy(&o.stderr).trim().to_string();
                if err.is_empty() {
                    Some("Falha ao conectar (verifique a senha).".to_string())
                } else {
                    Some(err)
                }
            }
            Err(e) => Some(format!("Erro ao executar nmcli: {e}")),
        };

        let networks = query_wifi_networks(false);
        let active_ssid = query_wifi_ssid();
        WifiActionResult {
            enabled: None,
            networks,
            active_ssid,
            status_msg,
        }
    })
    .await
    .unwrap_or(WifiActionResult {
        enabled: None,
        networks: Vec::new(),
        active_ssid: None,
        status_msg: Some("Erro ao conectar ao Wi-Fi.".to_string()),
    })
}

pub async fn disconnect_wifi_async(ssid: String) -> WifiActionResult {
    tokio::task::spawn_blocking(move || {
        let _ = Command::new("nmcli")
            .args(["connection", "down", &ssid])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        let networks = query_wifi_networks(false);
        let active_ssid = query_wifi_ssid();
        WifiActionResult {
            enabled: None,
            networks,
            active_ssid,
            status_msg: Some(format!("Desconectado de {ssid}")),
        }
    })
    .await
    .unwrap_or(WifiActionResult {
        enabled: None,
        networks: Vec::new(),
        active_ssid: None,
        status_msg: None,
    })
}

pub async fn forget_wifi_async(ssid: String) -> WifiActionResult {
    tokio::task::spawn_blocking(move || {
        let _ = Command::new("nmcli")
            .args(["connection", "delete", &ssid])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        let networks = query_wifi_networks(false);
        let active_ssid = query_wifi_ssid();
        WifiActionResult {
            enabled: None,
            networks,
            active_ssid,
            status_msg: Some(format!("Rede {ssid} esquecida")),
        }
    })
    .await
    .unwrap_or(WifiActionResult {
        enabled: None,
        networks: Vec::new(),
        active_ssid: None,
        status_msg: None,
    })
}

pub async fn toggle_bluetooth_async(currently_enabled: bool) -> BluetoothActionResult {
    let target_enable = !currently_enabled;
    tokio::task::spawn_blocking(move || {
        let rf_cmd = if target_enable { "unblock" } else { "block" };
        let _ = Command::new("rfkill")
            .args([rf_cmd, "bluetooth"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();

        let power_arg = if target_enable { "on" } else { "off" };
        let _ = Command::new("bluetoothctl")
            .args(["power", power_arg])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();

        let bool_str = if target_enable { "true" } else { "false" };
        let _ = Command::new("busctl")
            .args([
                "set-property",
                "org.bluez",
                "/org/bluez/hci0",
                "org.bluez.Adapter1",
                "Powered",
                "b",
                bool_str,
            ])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();

        if target_enable {
            std::thread::sleep(Duration::from_millis(300));
            let (devices, err_msg) = query_bluetooth_devices(false);
            let connected_name = devices.iter().find(|d| d.connected).map(|d| d.name.clone());
            BluetoothActionResult {
                enabled: Some(true),
                devices,
                connected_name,
                status_msg: err_msg,
            }
        } else {
            BluetoothActionResult {
                enabled: Some(false),
                devices: Vec::new(),
                connected_name: None,
                status_msg: None,
            }
        }
    })
    .await
    .unwrap_or(BluetoothActionResult {
        enabled: Some(target_enable),
        devices: Vec::new(),
        connected_name: None,
        status_msg: None,
    })
}

pub async fn scan_bluetooth_async(rescan: bool) -> BluetoothActionResult {
    tokio::task::spawn_blocking(move || {
        let (devices, err_msg) = query_bluetooth_devices(rescan);
        let connected_name = devices.iter().find(|d| d.connected).map(|d| d.name.clone());
        BluetoothActionResult {
            enabled: None,
            devices,
            connected_name,
            status_msg: err_msg,
        }
    })
    .await
    .unwrap_or(BluetoothActionResult {
        enabled: None,
        devices: Vec::new(),
        connected_name: None,
        status_msg: Some("Falha ao buscar dispositivos Bluetooth.".to_string()),
    })
}

pub async fn connect_bluetooth_async(mac: String) -> BluetoothActionResult {
    tokio::task::spawn_blocking(move || {
        let _ = Command::new("bluetoothctl")
            .args(["trust", &mac])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        let _ = Command::new("bluetoothctl")
            .args(["pair", &mac])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        let out = Command::new("bluetoothctl")
            .args(["connect", &mac])
            .output();

        let (ok, err_detail) = match out {
            Ok(o) => {
                let combined = format!(
                    "{}{}",
                    String::from_utf8_lossy(&o.stdout),
                    String::from_utf8_lossy(&o.stderr)
                );
                (o.status.success(), combined.trim().to_string())
            }
            Err(_) => (
                false,
                "bluetoothctl não encontrado (instale bluez-utils e ative bluetooth.service)."
                    .to_string(),
            ),
        };

        let (devices, _) = query_bluetooth_devices(false);
        let connected_name = devices.iter().find(|d| d.connected).map(|d| d.name.clone());
        let label = devices
            .iter()
            .find(|d| d.mac == mac)
            .map(|d| d.name.as_str())
            .unwrap_or(mac.as_str())
            .to_string();
        let status_msg = Some(if ok {
            format!("Conectado a {label}")
        } else if err_detail.is_empty() {
            format!("Falha ao conectar a {label}")
        } else {
            err_detail
        });

        BluetoothActionResult {
            enabled: None,
            devices,
            connected_name,
            status_msg,
        }
    })
    .await
    .unwrap_or(BluetoothActionResult {
        enabled: None,
        devices: Vec::new(),
        connected_name: None,
        status_msg: Some("Erro ao conectar ao dispositivo Bluetooth.".to_string()),
    })
}

pub async fn disconnect_bluetooth_async(mac: String) -> BluetoothActionResult {
    tokio::task::spawn_blocking(move || {
        let _ = Command::new("bluetoothctl")
            .args(["disconnect", &mac])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        let (devices, _) = query_bluetooth_devices(false);
        let connected_name = devices.iter().find(|d| d.connected).map(|d| d.name.clone());
        BluetoothActionResult {
            enabled: None,
            devices,
            connected_name,
            status_msg: Some(format!("Desconectado de {mac}")),
        }
    })
    .await
    .unwrap_or(BluetoothActionResult {
        enabled: None,
        devices: Vec::new(),
        connected_name: None,
        status_msg: None,
    })
}

pub async fn forget_bluetooth_async(mac: String) -> BluetoothActionResult {
    tokio::task::spawn_blocking(move || {
        let _ = Command::new("bluetoothctl")
            .args(["remove", &mac])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        let (devices, _) = query_bluetooth_devices(false);
        let connected_name = devices.iter().find(|d| d.connected).map(|d| d.name.clone());
        BluetoothActionResult {
            enabled: None,
            devices,
            connected_name,
            status_msg: Some(format!("Dispositivo {mac} removido")),
        }
    })
    .await
    .unwrap_or(BluetoothActionResult {
        enabled: None,
        devices: Vec::new(),
        connected_name: None,
        status_msg: None,
    })
}

pub fn cycle_power_profile(current: &str) {
    let next = match current {
        "power-saver" => "balanced",
        "balanced" => "performance",
        _ => "power-saver",
    };
    spawn_detached("powerprofilesctl", &["set", next]);
}

pub fn media_action(action: &'static str) {
    spawn_detached("playerctl", &[action]);
}

pub fn system_power(action: &'static str) {
    spawn_detached("systemctl", &[action]);
}

fn read_volume() -> (u32, bool) {
    let Ok(out) = Command::new("wpctl")
        .args(["get-volume", "@DEFAULT_AUDIO_SINK@"])
        .output()
    else {
        return (50, false);
    };
    let text = String::from_utf8_lossy(&out.stdout);
    let muted = text.contains("MUTED");
    let pct = text
        .split_whitespace()
        .nth(1)
        .and_then(|v| v.parse::<f32>().ok())
        .map(|v| (v * 100.0).round() as u32)
        .unwrap_or(50);
    (pct, muted)
}

fn read_stack_str<'a>(path: &Path, buf: &'a mut [u8]) -> Option<&'a str> {
    let mut file = File::open(path).ok()?;
    let n = file.read(buf).ok()?;
    std::str::from_utf8(&buf[..n]).ok()
}

#[inline]
fn backlight_type_priority(btype: &str) -> u8 {
    match btype.trim() {
        "raw" => 3,
        "platform" => 2,
        "firmware" => 1,
        _ => 0,
    }
}

/// Detecta se o hardware é um notebook lendo o chassis_type do DMI.
/// Chassis types notebook: 8=Portable, 9=Laptop, 10=Notebook, 11=SubNotebook,
/// 14=SubNotebook, 30=Tablet, 31=Convertible, 32=Detachable.
pub fn detect_is_notebook() -> bool {
    let mut buf = [0u8; 8];
    let chassis = read_stack_str(Path::new("/sys/class/dmi/id/chassis_type"), &mut buf)
        .and_then(|s| s.trim().parse::<u8>().ok())
        .unwrap_or(0);
    matches!(chassis, 8 | 9 | 10 | 11 | 14 | 30 | 31 | 32)
}

fn backlight_device() -> Option<&'static BacklightDeviceInfo> {
    BACKLIGHT_INFO
        .get_or_init(|| {
            let entries = fs::read_dir("/sys/class/backlight").ok()?;
            let mut buf = [0u8; 32];
            let mut best: Option<(u8, BacklightDeviceInfo)> = None;
            for entry in entries.flatten() {
                let path = entry.path();
                let max = read_stack_str(&path.join("max_brightness"), &mut buf)
                    .and_then(|s| s.trim().parse::<f32>().ok());
                let Some(max_brightness) = max.filter(|&m| m > 0.0) else {
                    continue;
                };
                let btype = read_stack_str(&path.join("type"), &mut buf).unwrap_or("");
                let prio = backlight_type_priority(btype);
                let info = BacklightDeviceInfo {
                    dev_name: entry.file_name().to_string_lossy().into_owned(),
                    brightness_path: path.join("brightness"),
                    actual_brightness_path: path.join("actual_brightness"),
                    max_brightness,
                };
                if best.as_ref().is_none_or(|(p, _)| prio > *p) {
                    best = Some((prio, info));
                }
            }
            best.map(|(_, info)| info)
        })
        .as_ref()
}

/// Zero-subprocess brightness reader directly from `/sys/class/backlight` with cached paths.
fn read_brightness() -> u32 {
    if let Some(dev) = backlight_device() {
        let mut buf = [0u8; 32];
        let raw = read_stack_str(&dev.actual_brightness_path, &mut buf)
            .and_then(|s| s.trim().parse::<f32>().ok())
            .or_else(|| {
                read_stack_str(&dev.brightness_path, &mut buf)
                    .and_then(|s| s.trim().parse::<f32>().ok())
            });
        if let Some(cur) = raw {
            return pct_from_raw_brightness(cur, dev.max_brightness);
        }
    }
    80
}

struct SysfsBattery {
    bat_dir: PathBuf,
    ac_online_path: Option<PathBuf>,
}
static SYSFS_BATTERY: OnceLock<Option<SysfsBattery>> = OnceLock::new();

fn get_sysfs_battery() -> Option<&'static SysfsBattery> {
    SYSFS_BATTERY
        .get_or_init(|| {
            let entries = fs::read_dir("/sys/class/power_supply").ok()?;
            let mut bat_dir = None;
            let mut ac_online_path = None;
            for entry in entries.flatten() {
                let name = entry.file_name();
                let name_bytes = name.as_encoded_bytes();
                let path = entry.path();
                let supply_type = read_sysfs_string(&path.join("type"));
                let is_battery = name_bytes.starts_with(b"BAT")
                    || supply_type
                        .as_deref()
                        .is_some_and(|t| t.eq_ignore_ascii_case("Battery"));
                let is_mains = name_bytes.starts_with(b"AC")
                    || name_bytes.starts_with(b"ADP")
                    || name_bytes.starts_with(b"mains")
                    || name_bytes.starts_with(b"MAINS")
                    || supply_type
                        .as_deref()
                        .is_some_and(|t| t.eq_ignore_ascii_case("Mains"));
                if bat_dir.is_none() && is_battery {
                    bat_dir = Some(path);
                } else if ac_online_path.is_none() && is_mains {
                    let online = path.join("online");
                    if online.exists() {
                        ac_online_path = Some(online);
                    }
                }
            }
            bat_dir.map(|b| SysfsBattery {
                bat_dir: b,
                ac_online_path,
            })
        })
        .as_ref()
}

fn read_sysfs_u64(path: &Path) -> Option<u64> {
    let mut buf = [0u8; 48];
    read_stack_str(path, &mut buf).and_then(|s| s.trim().parse::<u64>().ok())
}

fn read_sysfs_string(path: &Path) -> Option<String> {
    let mut buf = [0u8; 64];
    read_stack_str(path, &mut buf)
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

pub fn read_battery_detailed() -> (Option<u32>, bool, Option<BatteryInfo>) {
    let Some(sys) = get_sysfs_battery() else {
        return (None, false, None);
    };

    let dir = &sys.bat_dir;
    let cap = read_sysfs_u64(&dir.join("capacity")).map(|c| c.min(100) as u32);
    let raw_status =
        read_sysfs_string(&dir.join("status")).unwrap_or_else(|| "Unknown".to_string());
    let charging = raw_status.eq_ignore_ascii_case("Charging");

    let ac_online = sys
        .ac_online_path
        .as_ref()
        .and_then(|p| read_sysfs_u64(p))
        .map(|v| v == 1)
        .unwrap_or(charging);

    let status_str = match raw_status.to_ascii_lowercase().as_str() {
        "charging" => "Carregando".to_string(),
        "discharging" => "Descarregando".to_string(),
        "full" => "Carga completa (100%)".to_string(),
        "not charging" => "Conectada (Não carregando)".to_string(),
        _ => raw_status.clone(),
    };

    let voltage_u_v = read_sysfs_u64(&dir.join("voltage_now"));
    let voltage_v = voltage_u_v.map(|v| v as f32 / 1_000_000.0);

    let energy_now_u = read_sysfs_u64(&dir.join("energy_now")).or_else(|| {
        let charge = read_sysfs_u64(&dir.join("charge_now"))?;
        let volt = voltage_u_v?;
        Some((charge as u128 * volt as u128 / 1_000_000) as u64)
    });
    let energy_full_u = read_sysfs_u64(&dir.join("energy_full")).or_else(|| {
        let charge = read_sysfs_u64(&dir.join("charge_full"))?;
        let volt = voltage_u_v?;
        Some((charge as u128 * volt as u128 / 1_000_000) as u64)
    });
    let energy_design_u = read_sysfs_u64(&dir.join("energy_full_design")).or_else(|| {
        let charge = read_sysfs_u64(&dir.join("charge_full_design"))?;
        let volt = voltage_u_v?;
        Some((charge as u128 * volt as u128 / 1_000_000) as u64)
    });

    let energy_now_wh = energy_now_u.map(|e| e as f32 / 1_000_000.0);
    let energy_full_wh = energy_full_u.map(|e| e as f32 / 1_000_000.0);
    let energy_design_wh = energy_design_u.map(|e| e as f32 / 1_000_000.0);

    let health_pct = match (energy_full_u, energy_design_u) {
        (Some(f), Some(d)) if d > 0 => Some(((f as f32 / d as f32) * 100.0).clamp(0.0, 100.0)),
        _ => None,
    };

    let power_u = read_sysfs_u64(&dir.join("power_now")).or_else(|| {
        let cur = read_sysfs_u64(&dir.join("current_now"))?;
        let volt = voltage_u_v?;
        Some((cur as u128 * volt as u128 / 1_000_000) as u64)
    });
    let power_w = power_u.map(|p| p as f32 / 1_000_000.0);

    let cycles = read_sysfs_u64(&dir.join("cycle_count")).map(|c| c as u32);
    let model = read_sysfs_string(&dir.join("model_name"));
    let manufacturer = read_sysfs_string(&dir.join("manufacturer"));
    let technology = read_sysfs_string(&dir.join("technology"));

    let time_remaining = match (
        raw_status.to_ascii_lowercase().as_str(),
        energy_now_u,
        energy_full_u,
        power_u,
    ) {
        ("discharging", Some(now), _, Some(pwr)) if pwr > 100_000 => {
            let mins = ((now as f64 / pwr as f64) * 60.0).round() as u64;
            let h = mins / 60;
            let m = mins % 60;
            Some(if h > 0 {
                format!("{h}h {m}m restantes")
            } else {
                format!("{m}m restantes")
            })
        }
        ("charging", Some(now), Some(full), Some(pwr)) if pwr > 100_000 && full > now => {
            let mins = (((full - now) as f64 / pwr as f64) * 60.0).round() as u64;
            let h = mins / 60;
            let m = mins % 60;
            Some(if h > 0 {
                format!("{h}h {m}m até 100%")
            } else {
                format!("{m}m até 100%")
            })
        }
        ("full", _, _, _) => Some("Bateria 100% carregada".to_string()),
        _ => None,
    };

    let info = cap.map(|pct| BatteryInfo {
        pct,
        charging,
        status: status_str,
        health_pct,
        power_w,
        voltage_v,
        time_remaining,
        cycles,
        energy_now_wh,
        energy_full_wh,
        energy_design_wh,
        model,
        manufacturer,
        technology,
        ac_online,
    });

    (cap, charging, info)
}

fn query_wifi_ssid() -> Option<String> {
    let out = Command::new("nmcli")
        .env("LC_ALL", "C")
        .args(["-t", "-f", "ACTIVE,SSID", "dev", "wifi"])
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    for line in text.lines() {
        if let Some(ssid) = line
            .strip_prefix("yes:")
            .or_else(|| line.strip_prefix("sim:"))
        {
            let trimmed = ssid.replace("\\:", ":").trim().to_string();
            if !trimmed.is_empty() {
                return Some(trimmed);
            }
        }
    }
    None
}

fn split_nmcli_terse(line: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut cur = String::new();
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' {
            if let Some(&next) = chars.peek() {
                cur.push(next);
                chars.next();
            }
        } else if c == ':' {
            parts.push(std::mem::take(&mut cur));
        } else {
            cur.push(c);
        }
    }
    parts.push(cur);
    parts
}

fn query_saved_wifi_connections() -> HashSet<String> {
    let mut saved = HashSet::new();
    let Ok(out) = Command::new("nmcli")
        .args(["-t", "-f", "NAME,TYPE", "connection", "show"])
        .stderr(Stdio::null())
        .output()
    else {
        return saved;
    };
    if !out.status.success() {
        return saved;
    }
    for line in String::from_utf8_lossy(&out.stdout).lines() {
        let cols = split_nmcli_terse(line);
        if cols.len() >= 2 && cols[1].contains("wireless") {
            let name = cols[0].trim();
            if !name.is_empty() {
                saved.insert(name.to_string());
            }
        }
    }
    saved
}

fn parse_wifi_networks_output(raw: &str, saved_set: &HashSet<String>) -> Vec<WifiNetwork> {
    let mut by_ssid: HashMap<String, WifiNetwork> = HashMap::new();
    for line in raw.lines() {
        let cols = split_nmcli_terse(line);
        if cols.len() < 4 {
            continue;
        }
        let active = cols[0].eq_ignore_ascii_case("yes") || cols[0].eq_ignore_ascii_case("sim");
        let signal = cols[1].trim().parse::<u8>().unwrap_or(0);
        let security = cols[2].trim().to_string();
        let ssid = cols[3..].join(":").trim().to_string();
        if ssid.is_empty() {
            continue;
        }
        let saved = active || saved_set.contains(&ssid);
        let entry = WifiNetwork {
            ssid: ssid.clone(),
            signal,
            security,
            active,
            saved,
        };
        match by_ssid.get_mut(&ssid) {
            Some(existing) => {
                if (entry.active && !existing.active)
                    || (entry.active == existing.active && entry.signal > existing.signal)
                {
                    *existing = entry;
                }
            }
            None => {
                by_ssid.insert(ssid, entry);
            }
        }
    }

    let mut list: Vec<WifiNetwork> = by_ssid.into_values().collect();
    list.sort_by(|a, b| {
        b.active
            .cmp(&a.active)
            .then_with(|| b.saved.cmp(&a.saved))
            .then_with(|| b.signal.cmp(&a.signal))
            .then_with(|| a.ssid.to_lowercase().cmp(&b.ssid.to_lowercase()))
    });
    list
}

fn query_wifi_networks(rescan: bool) -> Vec<WifiNetwork> {
    let saved_set = query_saved_wifi_connections();
    let rescan_arg = if rescan { "yes" } else { "no" };
    let Ok(out) = Command::new("nmcli")
        .env("LC_ALL", "C")
        .args([
            "-t",
            "-f",
            "ACTIVE,SIGNAL,SECURITY,SSID",
            "dev",
            "wifi",
            "list",
            "--rescan",
            rescan_arg,
        ])
        .stderr(Stdio::null())
        .output()
    else {
        return Vec::new();
    };
    if !out.status.success() {
        return Vec::new();
    }

    parse_wifi_networks_output(&String::from_utf8_lossy(&out.stdout), &saved_set)
}

fn query_bluetooth_connected_name() -> Option<String> {
    let out = Command::new("bluetoothctl")
        .args(["devices", "Connected"])
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    for line in String::from_utf8_lossy(&out.stdout).lines() {
        if let Some(rest) = line.trim().strip_prefix("Device ") {
            let mut parts = rest.splitn(2, ' ');
            let _mac = parts.next();
            if let Some(name) = parts.next().map(str::trim).filter(|s| !s.is_empty()) {
                return Some(name.to_string());
            }
        }
    }
    None
}

fn query_bluetooth_devices(rescan: bool) -> (Vec<BluetoothDevice>, Option<String>) {
    if rescan {
        let _ = Command::new("bluetoothctl")
            .args(["--timeout", "3", "scan", "on"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }

    let out = match Command::new("bluetoothctl")
        .args(["devices"])
        .stderr(Stdio::null())
        .output()
    {
        Ok(o) => o,
        Err(_) => {
            return (
                Vec::new(),
                Some(
                    "bluetoothctl não instalado (instale bluez-utils e ative bluetooth.service)."
                        .to_string(),
                ),
            );
        }
    };

    if !out.status.success() {
        return (
            Vec::new(),
            Some("Serviço Bluetooth (bluetoothd) inativo.".to_string()),
        );
    }

    let paired_macs = query_bluetooth_mac_set("Paired");
    let connected_macs = query_bluetooth_mac_set("Connected");
    let batch_supported = !paired_macs.is_empty() || !connected_macs.is_empty();

    let mut list = Vec::new();
    for line in String::from_utf8_lossy(&out.stdout).lines() {
        let Some(rest) = line.trim().strip_prefix("Device ") else {
            continue;
        };
        let mut parts = rest.splitn(2, ' ');
        let mac = parts.next().unwrap_or("").trim().to_string();
        if mac.is_empty() {
            continue;
        }
        let fallback_name = parts.next().unwrap_or(&mac).trim().to_string();
        let (name, connected, paired) = if batch_supported {
            (
                fallback_name,
                connected_macs.contains(&mac),
                paired_macs.contains(&mac),
            )
        } else {
            query_bluetooth_device_info(&mac, fallback_name)
        };
        list.push(BluetoothDevice {
            mac,
            name,
            connected,
            paired,
        });
    }

    list.sort_by(|a, b| {
        b.connected
            .cmp(&a.connected)
            .then_with(|| b.paired.cmp(&a.paired))
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    (list, None)
}

fn query_bluetooth_mac_set(filter: &str) -> HashSet<String> {
    let mut set = HashSet::new();
    let Ok(out) = Command::new("bluetoothctl")
        .args(["devices", filter])
        .stderr(Stdio::null())
        .output()
    else {
        return set;
    };
    if !out.status.success() {
        return set;
    }
    for line in String::from_utf8_lossy(&out.stdout).lines() {
        if let Some(rest) = line.trim().strip_prefix("Device ")
            && let Some(mac) = rest.split_whitespace().next()
        {
            set.insert(mac.to_string());
        }
    }
    set
}

fn parse_bluetooth_device_info_output(raw: &str, fallback_name: String) -> (String, bool, bool) {
    let mut name = fallback_name;
    let mut connected = false;
    let mut paired = false;
    for line in raw.lines() {
        let t = line.trim();
        if let Some(v) = t.strip_prefix("Alias:") {
            let trimmed = v.trim();
            if !trimmed.is_empty() {
                name = trimmed.to_string();
            }
        } else if let Some(v) = t.strip_prefix("Connected:") {
            connected = v.trim().eq_ignore_ascii_case("yes");
        } else if let Some(v) = t.strip_prefix("Paired:") {
            paired = v.trim().eq_ignore_ascii_case("yes");
        }
    }
    (name, connected, paired)
}

fn query_bluetooth_device_info(mac: &str, fallback_name: String) -> (String, bool, bool) {
    let Ok(out) = Command::new("bluetoothctl")
        .args(["info", mac])
        .stderr(Stdio::null())
        .output()
    else {
        return (fallback_name, false, false);
    };
    if !out.status.success() {
        return (fallback_name, false, false);
    }

    parse_bluetooth_device_info_output(&String::from_utf8_lossy(&out.stdout), fallback_name)
}

fn read_wifi() -> (bool, Option<String>) {
    std::thread::scope(|s| {
        let h_ssid = s.spawn(|| {
            Command::new("nmcli")
                .args(["-t", "-f", "ACTIVE,SSID", "dev", "wifi"])
                .output()
                .ok()
                .and_then(|o| {
                    String::from_utf8_lossy(&o.stdout)
                        .lines()
                        .find_map(|l| l.strip_prefix("yes:").map(|s| s.trim().to_string()))
                })
                .filter(|s| !s.is_empty())
        });
        let enabled = Command::new("nmcli")
            .args(["radio", "wifi"])
            .output()
            .map(|out| String::from_utf8_lossy(&out.stdout).trim() == "enabled")
            .unwrap_or(false);
        if !enabled {
            let _ = h_ssid.join();
            return (false, None);
        }
        let ssid = h_ssid.join().unwrap_or(None);
        (true, ssid)
    })
}

fn read_bluetooth_rfkill() -> bool {
    let bt_paths = RFKILL_BT_PATHS.get_or_init(|| {
        let mut found = Vec::new();
        if let Ok(entries) = fs::read_dir("/sys/class/rfkill") {
            let mut buf = [0u8; 32];
            for entry in entries.flatten() {
                let path = entry.path();
                let is_bt = read_stack_str(&path.join("type"), &mut buf)
                    .map(|t| t.trim() == "bluetooth")
                    .unwrap_or(false);
                if is_bt {
                    found.push((path.join("soft"), path.join("hard")));
                }
            }
        }
        found
    });

    if !bt_paths.is_empty() {
        let mut buf = [0u8; 16];
        for (soft_path, hard_path) in bt_paths {
            let soft = read_stack_str(soft_path, &mut buf)
                .map(|s| s.trim() == "0")
                .unwrap_or(false);
            let hard = read_stack_str(hard_path, &mut buf)
                .map(|s| s.trim() == "0")
                .unwrap_or(false);
            if soft && hard {
                return true;
            }
        }
    }
    false
}

fn read_power_profile_sysfs() -> Option<String> {
    let mut buf = [0u8; 64];
    if let Some(profile) =
        read_stack_str(Path::new("/sys/firmware/acpi/platform_profile"), &mut buf)
    {
        let trimmed = profile.trim();
        if !trimmed.is_empty() {
            return Some(match trimmed {
                "low-power" | "quiet" => "power-saver".to_string(),
                "performance" => "performance".to_string(),
                _ => "balanced".to_string(),
            });
        }
    }
    None
}

fn read_power_profile() -> String {
    if let Some(p) = read_power_profile_sysfs() {
        return p;
    }
    Command::new("powerprofilesctl")
        .arg("get")
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "balanced".to_string())
}

/// Real differential CPU usage calculation across polls (0% subprocess, 0 heap allocations).
fn read_cpu_pct() -> u32 {
    let mut buf = [0u8; 256];
    let Some(text) = read_stack_str(Path::new("/proc/stat"), &mut buf) else {
        return 0;
    };
    let Some(line) = text.lines().next() else {
        return 0;
    };
    let mut idle = 0u64;
    let mut total = 0u64;
    let mut count = 0usize;
    for tok in line.split_whitespace().skip(1) {
        let Ok(val) = tok.parse::<u64>() else {
            continue;
        };
        total += val;
        if count == 3 || count == 4 {
            idle += val;
        }
        count += 1;
    }
    if count < 4 {
        return 0;
    }

    let Ok(mut prev) = PREV_CPU_SAMPLES.lock() else {
        return 0;
    };
    let (prev_idle, prev_total) = *prev;
    *prev = (idle, total);

    let delta_total = total.saturating_sub(prev_total);
    let delta_idle = idle.saturating_sub(prev_idle);
    if delta_total == 0 {
        return 0;
    }
    (((delta_total.saturating_sub(delta_idle)) as f64 / delta_total as f64) * 100.0).round() as u32
}

/// Zero-allocation `/proc/meminfo` reader (reads only the first 512 bytes and stops early).
fn read_ram_gb() -> (f32, f32) {
    let mut buf = [0u8; 512];
    let Some(meminfo) = read_stack_str(Path::new("/proc/meminfo"), &mut buf) else {
        return (0.0, 0.0);
    };
    let mut total_kb = 0u64;
    let mut avail_kb = 0u64;
    let mut found = 0u8;
    for line in meminfo.lines() {
        if let Some(rest) = line.strip_prefix("MemTotal:") {
            total_kb = rest
                .split_whitespace()
                .next()
                .and_then(|s| s.parse().ok())
                .unwrap_or(0);
            found |= 1;
        } else if let Some(rest) = line.strip_prefix("MemAvailable:") {
            avail_kb = rest
                .split_whitespace()
                .next()
                .and_then(|s| s.parse().ok())
                .unwrap_or(0);
            found |= 2;
        }
        if found == 3 {
            break;
        }
    }
    let total_gb = total_kb as f32 / (1024.0 * 1024.0);
    let used_gb = total_kb.saturating_sub(avail_kb) as f32 / (1024.0 * 1024.0);
    (used_gb, total_gb)
}

/// Single `playerctl` invocation fallback for synchronous `poll_fast`.
fn read_media() -> (bool, bool, String, String) {
    let Ok(out) = Command::new("playerctl")
        .args(["metadata", "--format", "{{status}}\t{{title}}\t{{artist}}"])
        .output()
    else {
        return (false, false, String::new(), String::new());
    };
    if !out.status.success() {
        return (false, false, String::new(), String::new());
    }
    let raw = String::from_utf8_lossy(&out.stdout);
    let line = raw.trim();
    if line.is_empty() {
        return (false, false, String::new(), String::new());
    }
    let mut parts = line.splitn(3, '\t');
    let status = parts.next().unwrap_or("").trim();
    let title = parts.next().unwrap_or("").trim().to_string();
    let artist = parts.next().unwrap_or("").trim().to_string();
    let playing = status.eq_ignore_ascii_case("Playing");
    let avail = !title.is_empty() || playing || status.eq_ignore_ascii_case("Paused");
    (avail, playing, title, artist)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nmcli_terse_handles_escaped_colons() {
        let cols = split_nmcli_terse(r"yes:82:WPA2:My\:Home\:WiFi");
        assert_eq!(cols, vec!["yes", "82", "WPA2", "My:Home:WiFi"]);
    }

    #[test]
    fn parse_wifi_networks_deduplicates_and_sorts() {
        let raw = "\
no:40:WPA2:CafeNet
yes:75:WPA2:HomeWiFi
no:90:WPA2:HomeWiFi
no:65:--:OpenGuest
no:80:WPA2:SavedNet
";
        let saved = HashSet::from(["SavedNet".to_string()]);
        let nets = parse_wifi_networks_output(raw, &saved);
        assert_eq!(nets.len(), 4);
        assert_eq!(nets[0].ssid, "HomeWiFi");
        assert!(nets[0].active);
        assert!(nets[0].saved);
        assert_eq!(nets[1].ssid, "SavedNet");
        assert!(nets[1].saved);
        assert_eq!(nets[2].ssid, "OpenGuest");
        assert_eq!(nets[3].ssid, "CafeNet");
    }

    #[test]
    fn parse_bluetooth_info_extracts_alias_and_flags() {
        let raw = "\
Device AA:BB:CC:DD:EE:FF (public)
\tName: JBL Raw
\tAlias: JBL Flip 6
\tPaired: yes
\tConnected: yes
";
        let (name, connected, paired) =
            parse_bluetooth_device_info_output(raw, "Fallback".to_string());
        assert_eq!(name, "JBL Flip 6");
        assert!(connected);
        assert!(paired);
    }

    #[test]
    fn brightness_math_and_priority_are_accurate() {
        assert_eq!(raw_brightness_for_pct(5, 65535.0), 3277);
        assert_eq!(raw_brightness_for_pct(100, 65535.0), 65535);
        assert_eq!(raw_brightness_for_pct(0, 100.0), 5);
        assert_eq!(pct_from_raw_brightness(32768.0, 65535.0), 50);
        assert!(backlight_type_priority("raw") > backlight_type_priority("platform"));
        assert!(backlight_type_priority("platform") > backlight_type_priority("firmware"));
    }
}
