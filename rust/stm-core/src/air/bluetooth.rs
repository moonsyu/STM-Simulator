//! The Bluetooth modules (HC-05, HC-06).

use super::*;

impl Air {
    pub(super) fn update_bluetooth(&mut self, m: usize, us: f64, pins: &Pins) {
        let volts = volts(pins);
        let on = (3.3..=6.0).contains(&volts);
        let was = self.modules[m].powered;
        let at = high(pins[2]);
        let b = self.bluetooth(m);
        let hc05 = b.hc05;
        if on && !was && hc05 {
            b.at38400 = at;
        }
        if !on && was {
            self.disconnect(m, us, "전원 꺼짐");
        }
        self.modules[m].powered = on;
        if !on {
            let b = self.bluetooth(m);
            b.at = false;
            b.pair_at = None;
            self.modules[m].input.clear();
            return;
        }
        let b = self.bluetooth(m);
        if hc05 && at != b.at {
            b.at = at;
            if !at {
                b.at38400 = false;
            }
            self.modules[m].input.clear();
        }
        if !hc05
            && !self.modules[m].input.is_empty()
            && us - self.bluetooth(m).last_byte >= HC06_GAP_US
        {
            let line = std::mem::take(&mut self.modules[m].input);
            if self.bluetooth(m).peer.is_none() {
                self.hc06_command(m, &line, us);
            }
        }
        if !self.modules[m].searching() {
            self.bluetooth(m).pair_at = None;
            return;
        }
        let slave = self
            .order
            .iter()
            .copied()
            .find(|s| *s != m && self.modules[*s].discoverable() && self.matches(m, *s));
        let b = self.bluetooth(m);
        match (slave, b.pair_at) {
            (None, _) => b.pair_at = None,
            (Some(_), None) => b.pair_at = Some(us + PAIR_US),
            (Some(s), Some(at)) if us >= at => {
                b.pair_at = None;
                b.peer = Some(Peer::Module(s));
                self.bluetooth(s).peer = Some(Peer::Module(m));
                let text = format!("{} ↔ {} 연결", self.modules[m].name, self.modules[s].name);
                self.note("Bluetooth", us, text);
            }
            _ => {}
        }
    }
    fn matches(&self, master: usize, slave: usize) -> bool {
        let (Some(a), Some(b)) = (self.modules[master].bt(), self.modules[slave].bt()) else {
            return false;
        };
        a.pin == b.pin && (a.cmode == 1.0 || a.bind == BT_ADDRESSES[b.address].join(","))
    }
    pub(super) fn peer_name(&self, peer: Peer) -> &str {
        match peer {
            Peer::Phone => "스마트폰",
            Peer::Module(m) => &self.modules[m].name,
        }
    }
    pub(super) fn disconnect(&mut self, m: usize, us: f64, why: &str) {
        let Some(peer) = self.bluetooth(m).peer.take() else {
            return;
        };
        match peer {
            Peer::Phone => self.phone = None,
            Peer::Module(p) => self.bluetooth(p).peer = None,
        }
        let text = format!(
            "{} ↔ {} 연결 끊김 · {why}",
            self.modules[m].name,
            self.peer_name(peer)
        );
        self.note("Bluetooth", us, text);
    }
    pub(super) fn receive_bluetooth(&mut self, m: usize, frames: &[(f64, u8)]) {
        let hc05 = self.bluetooth(m).hc05;
        for (at, value) in frames.iter().copied() {
            if hc05 && self.bluetooth(m).at {
                let text = &mut self.modules[m].input;
                text.push(char::from(value));
                if text.ends_with(LINE) {
                    let line = std::mem::take(text);
                    self.hc05_command(m, &line[..line.len() - 2], at);
                } else if text.chars().count() > 128 {
                    text.clear();
                }
                continue;
            }
            if let Some(peer) = self.bluetooth(m).peer {
                match (self.air(m, AIR_BLUETOOTH, true), peer) {
                    (Some(_), Peer::Phone) => {
                        self.phone_output.push(char::from(value));
                        keep_last(&mut self.phone_output, OUTPUT);
                    }
                    (Some(delay), Peer::Module(p)) => self.emit(p, &[value], at + delay),
                    (None, _) => {
                        let text = format!(
                            "{}: 재전송 {RETRIES}회 실패 · 1 B 손실",
                            self.modules[m].name
                        );
                        self.note("Bluetooth", at, text);
                    }
                }
                continue;
            }
            // Before pairing an HC-06 reads AT commands; a master or slave HC-05 in communication mode drops what it
            // cannot send.
            if !hc05 {
                let text = &mut self.modules[m].input;
                text.push(char::from(value));
                keep_last(text, 64);
                self.bluetooth(m).last_byte = at;
            }
        }
        let b = self.bluetooth(m);
        let command = b.hc05 && b.at;
        if let (Some(peer), Some(last), false) = (b.peer, frames.last(), command) {
            let text = format!(
                "{} → {} {} B",
                self.modules[m].name,
                self.peer_name(peer),
                frames.len()
            );
            self.note("Bluetooth", last.0, text);
        }
    }
    /// No terminator; the reply follows at once (the module has no OK for anything else).
    fn hc06_command(&mut self, m: usize, line: &str, us: f64) {
        let Some(rest) = line.strip_prefix("AT") else {
            return;
        };
        if rest.is_empty() {
            return self.say(m, "OK", us);
        }
        let Some(rest) = rest.strip_prefix('+').filter(|r| one_line(r)) else {
            return;
        };
        if rest.starts_with("VERSION") {
            self.say(m, "OKlinvorV1.8", us);
        } else if let Some(name) = rest.strip_prefix("NAME") {
            if (1..=20).contains(&name.chars().count()) {
                self.bluetooth(m).name = name.into();
                self.say(m, "OKsetname", us);
            }
        } else if let Some(pin) = rest.strip_prefix("PIN") {
            if is_pin(pin) {
                self.bluetooth(m).pin = pin.into();
                self.say(m, "OKsetPIN", us);
            }
        } else if let Some(code) = rest.strip_prefix("BAUD") {
            if let Some((_, baud)) = HC06_BAUDS.iter().find(|x| x.0 == code) {
                self.say(m, &format!("OK{baud}"), us);
                self.modules[m].baud = *baud;
            }
        }
    }
    fn hc05_command(&mut self, m: usize, line: &str, at: f64) {
        match self.hc05_answer(m, trimmed(line), at) {
            Ok(None) => {}
            Ok(Some(text)) => self.say(m, &format!("{text}OK\r\n"), at),
            Err(code) => self.say(m, &format!("ERROR:({code})\r\n"), at),
        }
    }
    /// The lines before `OK`, None when it has answered itself, or the code of the error.
    fn hc05_answer(&mut self, m: usize, line: &str, at: f64) -> Result<Option<String>, u8> {
        let head = line
            .get(..2)
            .filter(|h| h.eq_ignore_ascii_case("AT"))
            .ok_or(0)?;
        let rest = &line[head.len()..];
        if rest.is_empty() {
            return Ok(Some(String::new()));
        }
        let rest = rest.strip_prefix('+').ok_or(0)?;
        let end = rest
            .find(|c: char| !c.is_ascii_alphabetic())
            .unwrap_or(rest.len());
        let (cmd, tail) = (rest[..end].to_ascii_uppercase(), &rest[end..]);
        let query = tail == "?";
        let value = tail.strip_prefix('=');
        if cmd.is_empty() || !(tail.is_empty() || query || value.is_some_and(one_line)) {
            return Err(0);
        }
        let value = value.unwrap_or("");
        let line = |text: String| Ok(Some(format!("{text}{LINE}")));
        let done = Ok(Some(String::new()));
        let bit = |value: &str| match value {
            "0" => Ok(0.0),
            "1" => Ok(1.0),
            _ => Err(6),
        };
        let baud = self.modules[m].baud;
        let b = self.bluetooth(m);
        match (cmd.as_str(), query) {
            ("RESET" | "ORGL", _) => {
                if cmd == "ORGL" {
                    b.role = "slave".into();
                    b.pin = "1234".into();
                    b.name = "HC-05".into();
                    b.cmode = 1.0;
                    b.bind.clear();
                    self.modules[m].baud = 38400.0;
                }
                self.say(m, "OK\r\n", at);
                self.disconnect(m, at, "모듈 재시작");
                Ok(None)
            }
            ("VERSION", true) => line("+VERSION:2.0-20100601".into()),
            ("ADDR", true) => line(format!("+ADDR:{}", BT_ADDRESSES[b.address].join(":"))),
            ("STATE", true) => line(format!(
                "+STATE:{}",
                if b.peer.is_some() {
                    "CONNECTED"
                } else if b.pair_at.is_some() {
                    "PAIRING"
                } else if b.at38400 {
                    "INITIALIZED"
                } else {
                    "PAIRABLE"
                }
            )),
            ("NAME", true) => line(format!("+NAME:{}", b.name)),
            ("NAME", false) => {
                if value.is_empty() || value.chars().count() > 32 {
                    return Err(4);
                }
                b.name = value.into();
                done
            }
            ("PSWD", true) => line(format!("+PSWD:{}", b.pin)),
            ("PSWD", false) => {
                let pin = value.replace('"', "");
                if !is_pin(&pin) {
                    return Err(5);
                }
                b.pin = pin;
                done
            }
            ("ROLE", true) => line(format!("+ROLE:{}", u8::from(b.role == "master"))),
            ("ROLE", false) => {
                b.role = if bit(value)? == 1.0 {
                    "master"
                } else {
                    "slave"
                }
                .into();
                done
            }
            ("CMODE", true) => line(format!("+CMODE:{}", b.cmode)),
            ("CMODE", false) => {
                b.cmode = bit(value)?;
                done
            }
            ("BIND", true) => {
                let bind = if b.bind.is_empty() { "0:0:0" } else { &b.bind };
                line(format!("+BIND:{}", bind.replace(',', ":")))
            }
            ("BIND", false) => {
                let parts: Vec<&str> = value.split(',').collect();
                let hex = |i: usize, most: usize| {
                    parts.get(i).is_some_and(|p| {
                        (1..=most).contains(&p.len()) && p.bytes().all(|c| c.is_ascii_hexdigit())
                    })
                };
                if parts.len() != 3 || !hex(0, 4) || !hex(1, 2) || !hex(2, 6) {
                    return Err(6);
                }
                b.bind = value.to_lowercase();
                done
            }
            ("UART", true) => line(format!("+UART:{},0,0", js_number(baud))),
            ("UART", false) => {
                let set: Vec<f64> = value.split(',').map(js_to_number).collect();
                if set.len() < 3 || !is_baud(set[0]) || set[1] != 0.0 || set[2] != 0.0 {
                    return Err(7);
                }
                self.say(m, "OK\r\n", at);
                self.modules[m].baud = set[0];
                Ok(None)
            }
            _ => Err(0),
        }
    }
}
