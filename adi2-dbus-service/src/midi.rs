// SPDX-License-Identifier: GPL-3.0-or-later
// Derived from open-adi2-control's src-tauri/src/seq.rs by shells-dw
// (https://github.com/shells-dw/open-adi2-control), licensed GPL-3.0-or-later.

//! ALSA sequencer wrapper for the ADI-2 USB-MIDI port.
//!
//! Heavily inspired by open-adi2-control's seq.rs, but stripped to the minimum needed for a
//! small D-Bus service.

use crate::protocol::{self, Msg, Parsed, Splitter};
use alsa::seq::{
    Addr, ClientIter, Event, EventType, PortCap, PortInfo, PortIter, PortSubscribe, PortType, Seq,
};
use alsa::{poll, Direction, PollDescriptors};
use std::ffi::CString;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc;
use std::time::{Duration, Instant};
use tracing::info;

const CLIENT_NAME: &str = "ADI-2 DAC FS Control";
const RESCAN_EVERY: Duration = Duration::from_secs(3);

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub enum EventIn {
    Opened { port: String, id: u8 },
    Closed { reason: String },
    Params(Vec<protocol::Param>),
    Status(Vec<u8>),
    Problem(String),
}

struct Shared {
    seq: Option<Seq>,
    my_port: i32,
    adi: Option<Addr>,
}

#[derive(Clone)]
#[allow(dead_code)]
pub struct MidiConnection {
    shared: Arc<Mutex<Shared>>,
    stop: Arc<AtomicBool>,
}

#[allow(dead_code)]
impl MidiConnection {
    pub fn write(&self, buf: &[u8]) -> bool {
        let sh = self.shared.lock().unwrap();
        let (Some(seq), Some(dest)) = (sh.seq.as_ref(), sh.adi) else {
            return false;
        };
        let mut ev = Event::new_ext(EventType::Sysex, buf);
        ev.set_source(sh.my_port);
        ev.set_dest(dest);
        ev.set_direct();
        seq.event_output_direct(&mut ev).is_ok()
    }

    pub fn close(&self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}

fn open_client() -> alsa::Result<(Seq, i32)> {
    let seq = Seq::open(None, None, true)?;
    seq.set_client_name(&CString::new(CLIENT_NAME).unwrap())?;
    let mut pi = PortInfo::empty()?;
    pi.set_capability(PortCap::READ | PortCap::WRITE | PortCap::SUBS_WRITE);
    pi.set_type(PortType::MIDI_GENERIC | PortType::APPLICATION);
    pi.set_name(&CString::new("Remote").unwrap());
    seq.create_port(&pi)?;
    let port = pi.get_port();
    let me = Addr {
        client: seq.client_id()?,
        port,
    };
    let sub = PortSubscribe::empty()?;
    sub.set_sender(Addr::system_announce());
    sub.set_dest(me);
    seq.subscribe_port(&sub)?;
    Ok((seq, port))
}

fn model_hint(name: &str) -> Option<u8> {
    let n = name.to_ascii_uppercase();
    if n.contains("ADI-2 DAC") || n.contains("ADI-2DAC") {
        Some(protocol::ID_DAC)
    } else if n.contains("ADI-2/4") {
        Some(protocol::ID_SE)
    } else if n.contains("ADI-2") {
        Some(protocol::ID_PRO)
    } else {
        None
    }
}

fn find_adi(seq: &Seq) -> Option<(Addr, String, u8)> {
    let me = seq.client_id().ok();
    let mut fallback = None;
    for c in ClientIter::new(seq) {
        let cid = c.get_client();
        if Some(cid) == me || cid == 0 {
            continue;
        }
        let cname = c.get_name().unwrap_or("").to_string();
        for pinfo in PortIter::new(seq, cid) {
            let caps = pinfo.get_capability();
            if !(caps.contains(PortCap::READ | PortCap::SUBS_READ)
                && caps.contains(PortCap::WRITE))
            {
                continue;
            }
            let pname = pinfo.get_name().unwrap_or("").to_string();
            if let Some(id) = model_hint(&cname) {
                return Some((pinfo.addr(), cname, id));
            }
            if fallback.is_none() {
                if let Some(id) = model_hint(&pname) {
                    fallback = Some((pinfo.addr(), pname, id));
                }
            }
        }
    }
    fallback
}

fn connect(seq: &Seq, from: Addr, to: Addr) -> alsa::Result<()> {
    let sub = PortSubscribe::empty()?;
    sub.set_sender(from);
    sub.set_dest(to);
    match seq.subscribe_port(&sub) {
        Err(e) if e.errno() == 16 => Ok(()),
        r => r,
    }
}

pub fn start(events: mpsc::UnboundedSender<EventIn>) -> MidiConnection {
    let shared = Arc::new(Mutex::new(Shared {
        seq: None,
        my_port: 0,
        adi: None,
    }));
    let stop = Arc::new(AtomicBool::new(false));
    let (sh, st) = (shared.clone(), stop.clone());
    std::thread::Builder::new()
        .name("alsa-seq".into())
        .spawn(move || run(sh, st, events))
        .expect("seq thread");
    MidiConnection { shared, stop }
}

fn run(shared: Arc<Mutex<Shared>>, stop: Arc<AtomicBool>, events: mpsc::UnboundedSender<EventIn>) {
    let mut last_problem: Option<String> = None;
    let mut report_problem = |p: Option<&str>| {
        if p.map(|s| s.to_string()) != last_problem {
            last_problem = p.map(|s| s.to_string());
            if let Some(msg) = p {
                let _ = events.send(EventIn::Problem(msg.to_string()));
            }
        }
    };

    while !stop.load(Ordering::SeqCst) {
        let (seq, port) = match open_client() {
            Ok(x) => x,
            Err(e) => {
                report_problem(Some(&format!(
                    "Can't open ALSA sequencer: {}. Is snd-seq loaded?",
                    e.errno()
                )));
                sleep_unless(&stop, Duration::from_secs(5));
                continue;
            }
        };
        {
            let mut s = shared.lock().unwrap();
            s.seq = Some(seq);
            s.my_port = port;
            s.adi = None;
        }
        let fds = {
            let s = shared.lock().unwrap();
            let seq = s.seq.as_ref().unwrap();
            (seq, Some(Direction::Capture)).get().unwrap_or_default()
        };
        let mut rescan = true;
        let mut last_scan = Instant::now() - RESCAN_EVERY;
        let mut splitter = Splitter::default();

        'connected: while !stop.load(Ordering::SeqCst) {
            if rescan || (shared.lock().unwrap().adi.is_none() && last_scan.elapsed() >= RESCAN_EVERY)
            {
                rescan = false;
                last_scan = Instant::now();
                let mut s = shared.lock().unwrap();
                let seq = s.seq.as_ref().unwrap();
                let found = find_adi(seq);
                if let (Some((addr, _, _)), Some(cur)) = (&found, s.adi) {
                    if addr.client != cur.client || addr.port != cur.port {
                        s.adi = None;
                        drop(s);
                        let _ = events.send(EventIn::Closed {
                            reason: "unplugged".into(),
                        });
                        rescan = true;
                        continue;
                    }
                }
                let me = Addr {
                    client: seq.client_id().unwrap_or(0),
                    port: s.my_port,
                };
                match (found, s.adi) {
                    (Some((addr, _name, _id)), Some(_)) => {
                        let _ = connect(seq, addr, me).and_then(|_| connect(seq, me, addr));
                        drop(s);
                    }
                    (Some((addr, name, id)), None) => {
                        match connect(seq, addr, me).and_then(|_| connect(seq, me, addr)) {
                            Ok(()) => {
                                s.adi = Some(addr);
                                drop(s);
                                report_problem(None);
                                info!(
                                    "Connected to {} at {}:{}",
                                    name, addr.client, addr.port
                                );
                                let _ = events.send(EventIn::Opened {
                                    port: format!("{} (ALSA {}:{})", name, addr.client, addr.port),
                                    id,
                                });
                            }
                            Err(e) => {
                                drop(s);
                                report_problem(Some(&format!(
                                    "Can't connect to {}: {}",
                                    name, e
                                )));
                            }
                        }
                    }
                    (None, Some(_)) => {
                        s.adi = None;
                        drop(s);
                        let _ = events.send(EventIn::Closed {
                            reason: "unplugged".into(),
                        });
                    }
                    (None, None) => {
                        drop(s);
                        report_problem(Some(
                            "No ADI-2 found. Connect it by USB and set MIDI Control to ON.",
                        ));
                    }
                }
            }

            let mut pfds = fds.clone();
            match poll::poll(&mut pfds, 200) {
                Ok(0) => continue,
                Ok(_) => {}
                Err(_) => continue,
            }

            let mut s = shared.lock().unwrap();
            let adi = s.adi;
            let seq = s.seq.as_mut().unwrap();
            let mut input = seq.input();
            let mut lost = false;
            loop {
                match input.event_input() {
                    Ok(ev) => match ev.get_type() {
                        EventType::Sysex => {
                            if Some(ev.get_source()) == adi {
                                if let Some(d) = ev.get_ext() {
                                    splitter.push(d, |msg| handle_sysex(&events, &msg));
                                }
                            }
                        }
                        EventType::ClientStart | EventType::PortStart => rescan = true,
                        EventType::ClientExit | EventType::PortExit => {
                            if let (Some(a), Some(cur)) = (ev.get_data::<Addr>(), adi) {
                                if a.client == cur.client {
                                    lost = true;
                                }
                            }
                            rescan = true;
                        }
                        EventType::PortUnsubscribed => rescan = true,
                        _ => {}
                    },
                    Err(e) if e.errno() == 11 => break,
                    Err(_) => {
                        drop(input);
                        s.seq = None;
                        drop(s);
                        if adi.is_some() {
                            let _ = events.send(EventIn::Closed {
                                reason: "sequencer error".into(),
                            });
                        }
                        break 'connected;
                    }
                }
            }
            drop(input);
            if lost {
                s.adi = None;
                drop(s);
                let _ = events.send(EventIn::Closed {
                    reason: "unplugged".into(),
                });
            } else {
                drop(s);
            }
        }
        sleep_unless(&stop, Duration::from_millis(500));
    }
    let mut s = shared.lock().unwrap();
    s.adi = None;
    s.seq = None;
}

fn handle_sysex(events: &mpsc::UnboundedSender<EventIn>, msg: &[u8]) {
    match protocol::parse(msg) {
        Some(Parsed {
            msg: Msg::Params(params),
            ..
        }) => {
            let _ = events.send(EventIn::Params(params));
        }
        Some(Parsed {
            msg: Msg::Status(data),
            ..
        }) => {
            let _ = events.send(EventIn::Status(data));
        }
        _ => {}
    }
}

fn sleep_unless(stop: &AtomicBool, d: Duration) {
    let until = Instant::now() + d;
    while Instant::now() < until && !stop.load(Ordering::SeqCst) {
        std::thread::sleep(Duration::from_millis(100));
    }
}
