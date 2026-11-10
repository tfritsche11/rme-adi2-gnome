//! D-Bus service exposing RME ADI-2 DAC FS controls over USB MIDI.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

use tokio::sync::mpsc::UnboundedReceiver;
use tokio::time::{sleep, Duration};
use tracing::{error, info, warn};
use zbus::object_server::{InterfaceRef, SignalEmitter};
use zbus::{interface, Connection};

mod midi;
mod protocol;

use midi::{EventIn, MidiConnection};
use protocol::Param;

/// Channel settings of each output; its EQ / Bass-Treble address is this + 1.
const ADDR_LINE: u8 = 3;
const ADDR_PHONES: u8 = 6;

/// Output ids on D-Bus.
const OUT_LINE: u8 = 0;
const OUT_PHONES: u8 = 1;

/// Device parameter 63 "Do Toggle Outputs" (receive only): toggles Line Out / Phones.
const DEV_TOGGLE_OUTPUTS: u8 = 63;

fn chan_of(output: u8) -> u8 {
    if output == OUT_PHONES {
        ADDR_PHONES
    } else {
        ADDR_LINE
    }
}

/// Status byte 6, bits 1–0 ("active output") → output id.
fn output_from_status(active_out: u8) -> u8 {
    if active_out == 0 {
        OUT_LINE
    } else {
        OUT_PHONES
    }
}

struct Adi2Control {
    midi: MidiConnection,
    params: Arc<Mutex<HashMap<(u8, u8), i32>>>,
    connected: Arc<AtomicBool>,
    detail: Arc<Mutex<String>>,
    /// Output whose settings the per-output methods read and write (OUT_LINE / OUT_PHONES).
    output: Arc<AtomicU8>,
}

impl Adi2Control {
    /// Channel address of the active output.
    fn chan(&self) -> u8 {
        chan_of(self.output.load(Ordering::SeqCst))
    }

    fn cache_get(&self, addr: u8, idx: u8) -> Option<i32> {
        self.params.lock().unwrap().get(&(addr, idx)).copied()
    }

    fn cache_set(&self, addr: u8, idx: u8, value: i32) -> bool {
        let mut p = self.params.lock().unwrap();
        let changed = p.get(&(addr, idx)) != Some(&value);
        p.insert((addr, idx), value);
        changed
    }

    fn send_param(&self, addr: u8, idx: u8, value: i32) {
        let msgs = protocol::params_to_device(protocol::ID_DAC, &[Param { addr, idx, value }]);
        for m in msgs {
            if !self.midi.write(&m) {
                warn!("Failed to send MIDI SysEx to device");
            }
        }
    }
}

#[interface(name = "io.github.tfritsche11.ADI2Control")]
impl Adi2Control {
    #[zbus(out_args("connected", "detail"))]
    async fn get_connection_status(&self) -> zbus::fdo::Result<(bool, String)> {
        Ok((
            self.connected.load(Ordering::SeqCst),
            self.detail.lock().unwrap().clone(),
        ))
    }

    /// Active output: 0 Line Out, 1 Phones/IEM. Volume, source, balance, loudness and
    /// Bass/Treble are stored per output and follow it.
    async fn get_output(&self) -> zbus::fdo::Result<u32> {
        Ok(self.output.load(Ordering::SeqCst) as u32)
    }

    /// Switches the unit to the given output. The unit only has a toggle command, so
    /// nothing is sent when it is already active. OutputChanged follows once the unit's
    /// status message confirms the switch.
    async fn set_output(&self, output: u32) -> zbus::fdo::Result<()> {
        if output > OUT_PHONES as u32 {
            return Err(zbus::fdo::Error::InvalidArgs(format!("unknown output {output}")));
        }
        if output as u8 != self.output.load(Ordering::SeqCst) {
            self.send_param(protocol::DEVICE_ADDR, DEV_TOGGLE_OUTPUTS, 0);
        }
        Ok(())
    }

    async fn get_volume(&self) -> zbus::fdo::Result<f64> {
        Ok(self.cache_get(self.chan(), 12).unwrap_or(0) as f64 / 10.0)
    }

    async fn set_volume(
        &mut self,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
        d_b: f64,
    ) -> zbus::fdo::Result<()> {
        let value = (d_b * 10.0).round() as i32;
        self.cache_set(self.chan(), 12, value);
        self.send_param(self.chan(), 12, value);
        Self::volume_changed(&emitter, value as f64 / 10.0).await?;
        Ok(())
    }

    async fn get_source(&self) -> zbus::fdo::Result<u32> {
        Ok(self.cache_get(self.chan(), 1).unwrap_or(0) as u32)
    }

    async fn set_source(
        &mut self,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
        index: u32,
    ) -> zbus::fdo::Result<()> {
        let value = index.clamp(0, 5) as i32;
        self.cache_set(self.chan(), 1, value);
        self.send_param(self.chan(), 1, value);
        Self::source_changed(&emitter, value as u32).await?;
        Ok(())
    }

    async fn get_balance(&self) -> zbus::fdo::Result<f64> {
        Ok(self.cache_get(self.chan(), 14).unwrap_or(0) as f64 / 100.0)
    }

    async fn set_balance(
        &mut self,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
        value: f64,
    ) -> zbus::fdo::Result<()> {
        let v = (value.clamp(-1.0, 1.0) * 100.0).round() as i32;
        self.cache_set(self.chan(), 14, v);
        self.send_param(self.chan(), 14, v);
        Self::balance_changed(&emitter, v as f64 / 100.0).await?;
        Ok(())
    }

    async fn get_bass_treble_enabled(&self) -> zbus::fdo::Result<bool> {
        Ok(self.cache_get(self.chan() + 1, 20).unwrap_or(0) != 0)
    }

    async fn set_bass_treble_enabled(
        &mut self,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
        enabled: bool,
    ) -> zbus::fdo::Result<()> {
        let value = enabled as i32;
        self.cache_set(self.chan() + 1, 20, value);
        self.send_param(self.chan() + 1, 20, value);
        Self::bass_treble_enabled_changed(&emitter, value != 0).await?;
        Ok(())
    }

    async fn get_bass_gain(&self) -> zbus::fdo::Result<f64> {
        Ok(self.cache_get(self.chan() + 1, 21).unwrap_or(0) as f64 / 2.0)
    }

    async fn set_bass_gain(
        &mut self,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
        d_b: f64,
    ) -> zbus::fdo::Result<()> {
        let value = (d_b * 2.0).round() as i32;
        self.cache_set(self.chan() + 1, 21, value);
        self.send_param(self.chan() + 1, 21, value);
        Self::bass_gain_changed(&emitter, value as f64 / 2.0).await?;
        Ok(())
    }

    async fn get_treble_gain(&self) -> zbus::fdo::Result<f64> {
        Ok(self.cache_get(self.chan() + 1, 24).unwrap_or(0) as f64 / 2.0)
    }

    async fn set_treble_gain(
        &mut self,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
        d_b: f64,
    ) -> zbus::fdo::Result<()> {
        let value = (d_b * 2.0).round() as i32;
        self.cache_set(self.chan() + 1, 24, value);
        self.send_param(self.chan() + 1, 24, value);
        Self::treble_gain_changed(&emitter, value as f64 / 2.0).await?;
        Ok(())
    }

    async fn get_loudness_enabled(&self) -> zbus::fdo::Result<bool> {
        Ok(self.cache_get(self.chan(), 20).unwrap_or(0) != 0)
    }

    async fn set_loudness_enabled(
        &mut self,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
        enabled: bool,
    ) -> zbus::fdo::Result<()> {
        let value = enabled as i32;
        self.cache_set(self.chan(), 20, value);
        self.send_param(self.chan(), 20, value);
        Self::loudness_enabled_changed(&emitter, value != 0).await?;
        Ok(())
    }

    #[zbus(signal)]
    async fn connection_status_changed(
        emitter: &SignalEmitter<'_>,
        connected: bool,
        detail: String,
    ) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn output_changed(emitter: &SignalEmitter<'_>, output: u32) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn volume_changed(emitter: &SignalEmitter<'_>, d_b: f64) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn source_changed(emitter: &SignalEmitter<'_>, index: u32) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn balance_changed(emitter: &SignalEmitter<'_>, value: f64) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn bass_treble_enabled_changed(
        emitter: &SignalEmitter<'_>,
        enabled: bool,
    ) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn bass_gain_changed(emitter: &SignalEmitter<'_>, d_b: f64) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn treble_gain_changed(emitter: &SignalEmitter<'_>, d_b: f64) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn loudness_enabled_changed(
        emitter: &SignalEmitter<'_>,
        enabled: bool,
    ) -> zbus::Result<()>;
}

/// Emits the change signal for a parameter of the active output; other outputs stay silent.
async fn emit_param_signal(emitter: &SignalEmitter<'_>, chan: u8, p: Param) -> zbus::Result<()> {
    let eq = chan + 1;
    match (p.addr, p.idx) {
        (a, 1) if a == chan => Adi2Control::source_changed(emitter, p.value as u32).await,
        (a, 12) if a == chan => Adi2Control::volume_changed(emitter, p.value as f64 / 10.0).await,
        (a, 14) if a == chan => Adi2Control::balance_changed(emitter, p.value as f64 / 100.0).await,
        (a, 20) if a == chan => Adi2Control::loudness_enabled_changed(emitter, p.value != 0).await,
        (a, 20) if a == eq => Adi2Control::bass_treble_enabled_changed(emitter, p.value != 0).await,
        (a, 21) if a == eq => Adi2Control::bass_gain_changed(emitter, p.value as f64 / 2.0).await,
        (a, 24) if a == eq => Adi2Control::treble_gain_changed(emitter, p.value as f64 / 2.0).await,
        _ => Ok(()),
    }
}

async fn run_events(
    mut rx: UnboundedReceiver<EventIn>,
    iface_ref: InterfaceRef<Adi2Control>,
    params: Arc<Mutex<HashMap<(u8, u8), i32>>>,
    connected: Arc<AtomicBool>,
    detail: Arc<Mutex<String>>,
    output: Arc<AtomicU8>,
    midi: MidiConnection,
) {
    let mut last_active_out: Option<u8> = None;
    while let Some(ev) = rx.recv().await {
        let emitter = iface_ref.signal_emitter();
        match ev {
            EventIn::Opened { port, id: _ } => {
                connected.store(true, Ordering::SeqCst);
                *detail.lock().unwrap() = port.clone();
                let _ = Adi2Control::connection_status_changed(emitter, true, port.clone()).await;
                let _ = midi.write(&protocol::request_all(protocol::ID_DAC));
                info!("Connected to {}", port);
            }
            EventIn::Closed { reason } => {
                connected.store(false, Ordering::SeqCst);
                *detail.lock().unwrap() = reason.clone();
                let _ = Adi2Control::connection_status_changed(emitter, false, reason).await;
            }
            EventIn::Problem(msg) => {
                connected.store(false, Ordering::SeqCst);
                *detail.lock().unwrap() = msg.clone();
                let _ = Adi2Control::connection_status_changed(emitter, false, msg).await;
            }
            EventIn::Params(ps) => {
                for p in ps {
                    let changed = {
                        let mut map = params.lock().unwrap();
                        let old = map.get(&(p.addr, p.idx));
                        let c = old != Some(&p.value);
                        map.insert((p.addr, p.idx), p.value);
                        c
                    };
                    if changed {
                        let chan = chan_of(output.load(Ordering::SeqCst));
                        let _ = emit_param_signal(iface_ref.signal_emitter(), chan, p).await;
                    }
                }
            }
            EventIn::Status(data) => {
                let Some(status) = protocol::parse_status(&data) else {
                    continue;
                };
                if last_active_out != Some(status.active_out) {
                    info!("Active output (status bits 1-0): {}", status.active_out);
                    last_active_out = Some(status.active_out);
                }
                let new = output_from_status(status.active_out);
                if output.swap(new, Ordering::SeqCst) != new {
                    let _ = Adi2Control::output_changed(emitter, new as u32).await;
                }
            }
        }
    }
}

#[tokio::main]
async fn main() -> zbus::Result<()> {
    tracing_subscriber::fmt::init();

    let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
    let midi = midi::start(tx);

    let params = Arc::new(Mutex::new(HashMap::new()));
    let connected = Arc::new(AtomicBool::new(false));
    let detail = Arc::new(Mutex::new("initializing".to_string()));
    let output = Arc::new(AtomicU8::new(OUT_LINE));

    let iface = Adi2Control {
        midi: midi.clone(),
        params: params.clone(),
        connected: connected.clone(),
        detail: detail.clone(),
        output: output.clone(),
    };

    let conn = Connection::session().await?;
    conn.object_server().at("/io/github/tfritsche11/ADI2Control", iface).await?;
    conn.request_name("io.github.tfritsche11.ADI2Control").await?;

    let iface_ref = conn
        .object_server()
        .interface::<_, Adi2Control>("/io/github/tfritsche11/ADI2Control")
        .await?;

    // Give ALSA a moment to discover the device, then request the full state.
    sleep(Duration::from_millis(500)).await;
    let _ = midi.write(&protocol::request_all(protocol::ID_DAC));

    tokio::spawn(run_events(
        rx,
        iface_ref,
        params,
        connected,
        detail,
        output,
        midi.clone(),
    ));

    info!("ADI-2 D-Bus service running on io.github.tfritsche11.ADI2Control /io/github/tfritsche11/ADI2Control");

    // The session bus can go away while this process keeps running (e.g. the
    // user bus restarts on re-login while systemd --user survives). zbus does
    // not end the process then, and the service would sit there without its
    // bus name. Ping the bus and exit non-zero so systemd restarts us on the
    // new bus.
    let bus = zbus::fdo::DBusProxy::new(&conn).await?;
    loop {
        sleep(Duration::from_secs(5)).await;
        if let Err(e) = bus.get_id().await {
            error!("Lost the session bus ({e}), exiting");
            std::process::exit(1);
        }
    }
}
