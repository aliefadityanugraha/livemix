//! Tally Lights: TSL UMD 3.1 (UDP) sender and serial port discovery for USB/Arduino tally.

use crate::model::Switcher;
use std::net::{SocketAddr, UdpSocket};
use std::time::{Duration, Instant};

pub const ARDUINO_ROWS: usize = 16;

/// Default Arduino StandardFirmata pin mapping (Preview pin, Active pin) for Tally 1..=16.
pub fn default_arduino_pins() -> Vec<[u8; 2]> {
    let mut pins = vec![[0, 0]; ARDUINO_ROWS];
    let preset = [[2, 3], [4, 5], [6, 7], [8, 9], [10, 11], [12, 13]];
    for (dst, src) in pins.iter_mut().zip(preset) {
        *dst = src;
    }
    pins
}

/// Build an 18-byte TSL UMD v3.1 packet for one tally address (0..=126).
pub fn build_tsl31_packet(address: u8, program: bool, preview: bool, title: &str) -> [u8; 18] {
    let mut pkt = [b' '; 18];
    pkt[0] = address.min(126);
    // Bits 4..5 = brightness (3 = full), bit 0 = Tally 1 (Program), bit 1 = Tally 2 (Preview).
    let mut ctrl: u8 = 0x30;
    if program {
        ctrl |= 0x01;
    }
    if preview {
        ctrl |= 0x02;
    }
    pkt[1] = ctrl;
    for (dst, b) in pkt[2..18].iter_mut().zip(title.bytes()) {
        *dst = if (0x20..=0x7e).contains(&b) { b } else { b'?' };
    }
    pkt
}

#[derive(Default)]
pub struct TslSender {
    socket: Option<UdpSocket>,
    last_state: Vec<(u8, bool, bool, String)>,
    last_send: Option<Instant>,
    pub last_error: Option<String>,
    pub last_sent_packets: u64,
}

impl TslSender {
    pub fn tick(&mut self, s: &Switcher, now: Instant) {
        if !s.cfg.tally_tsl_enabled {
            self.last_state.clear();
            self.last_error = None;
            return;
        }
        let ip = s.cfg.tally_tsl_ip.trim();
        if ip.is_empty() {
            self.last_error = Some("Enter a destination IP address for TSL UMD 3.1.".into());
            return;
        }
        let target: SocketAddr = match format!("{ip}:{}", s.cfg.tally_tsl_port).parse() {
            Ok(addr) => addr,
            Err(_) => {
                self.last_error = Some(format!(
                    "Invalid TSL destination: {ip}:{}",
                    s.cfg.tally_tsl_port
                ));
                return;
            }
        };

        let mut state = Vec::with_capacity(s.inputs.len());
        for (idx, inp) in s.inputs.iter().enumerate() {
            let num = if inp.tally_number > 0 {
                usize::from(inp.tally_number)
            } else {
                idx + 1
            };
            let addr = num.saturating_sub(1).min(126) as u8;
            let pgm = s.tally_contains(s.output, inp.id);
            let pvw = s.tally_contains(s.preview, inp.id);
            state.push((addr, pgm, pvw, inp.title.clone()));
        }

        let heartbeat_due = self
            .last_send
            .is_none_or(|last| now.duration_since(last) >= Duration::from_secs(1));
        if !heartbeat_due && state == self.last_state {
            return;
        }

        if self.socket.is_none() {
            match UdpSocket::bind("0.0.0.0:0") {
                Ok(sock) => {
                    let _ = sock.set_nonblocking(true);
                    self.socket = Some(sock);
                }
                Err(err) => {
                    self.last_error = Some(format!("UDP socket error: {err}"));
                    return;
                }
            }
        }
        let Some(sock) = &self.socket else { return };
        let mut ok = true;
        for (addr, pgm, pvw, title) in &state {
            let pkt = build_tsl31_packet(*addr, *pgm, *pvw, title);
            if let Err(err) = sock.send_to(&pkt, target) {
                self.last_error = Some(format!("TSL send error: {err}"));
                ok = false;
                break;
            }
            self.last_sent_packets += 1;
        }
        if ok {
            self.last_error = None;
            self.last_state = state;
            self.last_send = Some(now);
        }
    }
}

/// Lists available serial/COM ports on this computer without external crates.
pub fn list_serial_ports() -> Vec<String> {
    #[cfg(windows)]
    {
        use windows::core::PCWSTR;
        use windows::Win32::System::Registry::{
            RegCloseKey, RegEnumValueW, RegOpenKeyExW, HKEY, HKEY_LOCAL_MACHINE, KEY_READ,
        };
        let mut ports = Vec::new();
        let subkey: Vec<u16> = "HARDWARE\\DEVICEMAP\\SERIALCOMM\0".encode_utf16().collect();
        let mut hkey = HKEY::default();
        unsafe {
            if RegOpenKeyExW(
                HKEY_LOCAL_MACHINE,
                PCWSTR(subkey.as_ptr()),
                0,
                KEY_READ,
                &mut hkey,
            )
            .is_ok()
            {
                let mut index = 0u32;
                loop {
                    let mut name_buf = [0u16; 256];
                    let mut name_len = name_buf.len() as u32;
                    let mut data_buf = [0u16; 256];
                    let mut data_len = (data_buf.len() * 2) as u32;
                    let mut val_type = 0u32;
                    let res = RegEnumValueW(
                        hkey,
                        index,
                        windows::core::PWSTR(name_buf.as_mut_ptr()),
                        &mut name_len,
                        None,
                        Some(&mut val_type),
                        Some(data_buf.as_mut_ptr() as *mut u8),
                        Some(&mut data_len),
                    );
                    if res.is_err() {
                        break;
                    }
                    let u16_len = (data_len as usize / 2).min(data_buf.len());
                    let val = String::from_utf16_lossy(&data_buf[..u16_len])
                        .trim_matches('\0')
                        .trim()
                        .to_owned();
                    if !val.is_empty() && !ports.contains(&val) {
                        ports.push(val);
                    }
                    index += 1;
                }
                let _ = RegCloseKey(hkey);
            }
        }
        ports.sort();
        ports
    }
    #[cfg(target_os = "macos")]
    {
        let mut ports = Vec::new();
        if let Ok(entries) = std::fs::read_dir("/dev") {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().into_owned();
                if name.starts_with("cu.") {
                    ports.push(format!("/dev/{name}"));
                }
            }
        }
        ports.sort();
        ports
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        Vec::new()
    }
}

#[test]
fn tsl31_packet_encodes_address_tally_and_name() {
    let pkt = build_tsl31_packet(2, true, false, "Camera 3");
    assert_eq!(pkt.len(), 18);
    assert_eq!(pkt[0], 2);
    assert_eq!(pkt[1], 0x31);
    assert_eq!(&pkt[2..18], b"Camera 3        ");
    let pkt_pvw = build_tsl31_packet(0, false, true, "Very Long Camera Name Here");
    assert_eq!(pkt_pvw[0], 0);
    assert_eq!(pkt_pvw[1], 0x32);
    assert_eq!(&pkt_pvw[2..18], b"Very Long Camera");
}

#[test]
fn default_arduino_pins_match_expected_layout() {
    let pins = default_arduino_pins();
    assert_eq!(pins.len(), ARDUINO_ROWS);
    assert_eq!(pins[0], [2, 3]);
    assert_eq!(pins[5], [12, 13]);
    assert_eq!(pins[6], [0, 0]);
    assert_eq!(pins[15], [0, 0]);
}

#[test]
fn tsl_sender_delivers_udp_packets_over_loopback() {
    use crate::model::{Input, Kind};
    let rx = UdpSocket::bind("127.0.0.1:0").unwrap();
    rx.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
    let dest = rx.local_addr().unwrap();

    let mut s = Switcher::empty();
    let a = s.add(Input::new(0, "Cam A", Kind::Blank));
    let b = s.add(Input::new(0, "Cam B", Kind::Blank));
    s.input_mut(a).unwrap().tally_number = 5;
    s.output = Some(a);
    s.preview = Some(b);
    s.cfg.tally_tsl_enabled = true;
    s.cfg.tally_tsl_ip = "127.0.0.1".into();
    s.cfg.tally_tsl_port = dest.port();

    let mut sender = TslSender::default();
    sender.tick(&s, Instant::now());
    assert!(sender.last_error.is_none(), "{:?}", sender.last_error);
    assert_eq!(sender.last_sent_packets, 2);

    let mut buf = [0u8; 32];
    let (n1, _) = rx.recv_from(&mut buf).unwrap();
    assert_eq!(n1, 18);
    assert_eq!(buf[0], 4); // tally_number 5 -> address 4
    assert_eq!(buf[1], 0x31); // Program + full brightness
    assert_eq!(&buf[2..18], b"Cam A           ");

    let (n2, _) = rx.recv_from(&mut buf).unwrap();
    assert_eq!(n2, 18);
    assert_eq!(buf[0], 1); // input #2 -> address 1
    assert_eq!(buf[1], 0x32); // Preview + full brightness
    assert_eq!(&buf[2..18], b"Cam B           ");
}

#[test]
fn list_serial_ports_does_not_panic() {
    let _ports = list_serial_ports();
}
