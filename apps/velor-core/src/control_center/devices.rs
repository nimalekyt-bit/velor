//! One worker per visible popup. No timer or persistent hardware polling thread.
//! COM objects stay on the worker; the UI receives snapshots and IDs only.
use super::*;
use std::sync::mpsc::{self, SyncSender};
use tray_widgets::audio_mixer::{
    Endpoint, Flow, endpoints, list_audio_sessions, select_endpoint, set_session_volume,
};
use tray_widgets::network::{
    Accessory, ConnectionKind, ManualProxy, active_connection_kind, bluetooth_batteries,
    manual_proxy, set_manual_proxy,
};

#[derive(Default)]
pub(super) struct Devices {
    pub outputs: Vec<Endpoint>,
    pub inputs: Vec<Endpoint>,
    pub sessions: Vec<AppAudioSession>,
    pub accessories: Vec<Accessory>,
    pub wifi: Option<bool>,
    pub net_kind: Option<ConnectionKind>,
    pub proxy: Option<ManualProxy>,
    pub audio_ready: bool,
    pub network_ready: bool,
    pub mixer_ready: bool,
}

impl Devices {
    pub fn list(&self, page: Page) -> &[Endpoint] {
        match page {
            Page::Outputs => &self.outputs,
            Page::Inputs => &self.inputs,
            _ => &[],
        }
    }

    pub fn rows(&self, page: Page) -> usize {
        match page {
            Page::Mixer => self.sessions.len(),
            Page::Bluetooth => self.accessories.len(),
            _ => self.list(page).len(),
        }
    }
}

pub(super) enum Job {
    Audio,
    Mixer,
    Connect,
    Select(Flow, String),
    SetLevel(AppAudioSession, f32),
    SetProxy(bool),
}

enum Reply {
    Audio(
        Vec<Endpoint>,
        Vec<Endpoint>,
        Option<tray_widgets::audio_mixer::AudioEndpointSnapshot>,
    ),
    Network(Option<ConnectionKind>, Option<ManualProxy>, Vec<Accessory>),
    Mixer(Vec<AppAudioSession>),
    Settings(&'static str),
    Error,
}

pub(super) struct Worker {
    tx: SyncSender<Job>,
    rx: Receiver<Reply>,
    pending: bool,
    last: Instant,
    last_network: Instant,
}

impl Worker {
    pub fn start() -> Self {
        let (tx, jobs) = mpsc::sync_channel(12);
        let (reply, rx) = mpsc::channel();
        #[cfg(all(test, debug_assertions))]
        if crate::popup_frames::enabled() {
            return Self {
                tx,
                rx,
                pending: false,
                last: Instant::now(),
                last_network: Instant::now(),
            };
        }
        let _ = std::thread::Builder::new()
            .name("velor-control-center".into())
            .spawn(move || {
                while let Ok(job) = jobs.recv() {
                    let value = match job {
                        Job::Audio => audio(),
                        Job::Mixer => Reply::Mixer(list_audio_sessions()),
                        Job::Connect => network(),
                        Job::Select(flow, id) => {
                            if select_endpoint(flow, &id) {
                                audio()
                            } else {
                                Reply::Settings("ms-settings:sound")
                            }
                        }
                        Job::SetLevel(app, level) => {
                            if set_session_volume(&app, level) {
                                Reply::Mixer(list_audio_sessions())
                            } else {
                                Reply::Error
                            }
                        }
                        Job::SetProxy(enabled) => {
                            if set_manual_proxy(enabled) {
                                network()
                            } else {
                                Reply::Settings("ms-settings:network-proxy")
                            }
                        }
                    };
                    if reply.send(value).is_err() {
                        break;
                    }
                    win_platform::wake::signal();
                }
            });
        let _ = tx.try_send(Job::Audio);
        let _ = tx.try_send(Job::Connect);
        Self {
            tx,
            rx,
            pending: false,
            last: Instant::now(),
            last_network: Instant::now(),
        }
    }
}

fn audio() -> Reply {
    Reply::Audio(
        endpoints(Flow::Output),
        endpoints(Flow::Input),
        read_master_audio(),
    )
}

fn network() -> Reply {
    Reply::Network(
        active_connection_kind(),
        manual_proxy(),
        bluetooth_batteries(),
    )
}

impl ControlCenterPopup {
    pub(super) fn queue(&mut self, job: Job) {
        #[cfg(all(test, debug_assertions))]
        if crate::popup_frames::enabled() {
            return;
        }
        if self.worker.tx.try_send(job).is_err() {
            self.failed = true;
        }
    }

    pub(super) fn collect(&mut self, rctx: &mut RenderContext, uniform: bool) -> bool {
        let mut dirty = self.icons.collect(uniform, rctx);
        if self.closing || self.dragging_slider.is_some() || self.pressed_bubble.is_some() {
            return dirty;
        }
        if self.failed && !self.devices.audio_ready {
            self.devices.audio_ready = true;
            self.devices.network_ready = true;
            self.devices.mixer_ready = true;
        }
        while let Ok(reply) = self.worker.rx.try_recv() {
            dirty = true;
            self.worker.pending = false;
            match reply {
                Reply::Audio(out, input, level) => {
                    self.devices.audio_ready = true;
                    self.devices.outputs = out;
                    self.devices.inputs = input;
                    self.apply_audio(level);
                }
                Reply::Network(kind, proxy, bt) => {
                    self.worker.last_network = Instant::now();
                    self.devices.network_ready = true;
                    self.devices.net_kind = kind;
                    self.devices.wifi = kind.map(|k| k != ConnectionKind::Offline);
                    self.devices.proxy = proxy;
                    self.devices.accessories = bt;
                }
                Reply::Mixer(items) => {
                    self.devices.mixer_ready = true;
                    self.devices.sessions = items;
                }
                Reply::Settings(uri) => self.settings(uri),
                Reply::Error => {
                    self.failed = true;
                    self.queue(Job::Mixer);
                }
            }
            self.panel.clamp(self.devices.rows(self.panel.page));
        }
        // The timer is evaluated only during normal visible popup updates, without
        // any background wake request. Scan cached PnP values only while their tile is visible.
        if !self.worker.pending && self.worker.last.elapsed().as_millis() >= 1800 {
            self.worker.last = Instant::now();
            let job = if matches!(self.panel.page, Page::Main | Page::Bluetooth)
                && self.worker.last_network.elapsed().as_secs() >= 10
            {
                Job::Connect
            } else if self.panel.page == Page::Mixer {
                Job::Mixer
            } else {
                Job::Audio
            };
            self.worker.pending = self.worker.tx.try_send(job).is_ok();
        }
        dirty
    }
}
