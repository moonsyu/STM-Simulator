//! The ESP8266 and the commands of its AT firmware.

use super::*;

impl Air {
    pub(super) fn update_wifi(&mut self, m: usize, us: f64, pins: &Pins) {
        let volts = volts(pins);
        let in_range = (3.0..=3.6).contains(&volts);
        let over = volts > 3.6;
        if let Kind::Wifi(w) = &self.modules[m].kind {
            if over && !w.overvolted {
                let text = format!(
                    "{}: VCC {} V · ESP-01은 3.0~3.6 V 전용입니다. 3.3 V에 연결하세요.",
                    self.modules[m].name,
                    to_fixed(volts, 1)
                );
                self.events.push(Event::Note("Wi-Fi", us, text));
            }
        }
        if let Kind::Wifi(w) = &mut self.modules[m].kind {
            w.overvolted = over;
        }
        self.modules[m].powered = in_range;
        // CH_PD is active high with no pull-up on the module; RST idles high and resets when pulled low.
        let on = in_range && high(pins[2]) && (pins[3].is_nan() || pins[3] >= 0.8);
        let s = self.wifi(m);
        if on && !s.enabled && s.boot_at.is_none() {
            s.boot_at = Some(us + BOOT_US);
        }
        if !on && (s.enabled || s.boot_at.is_some()) {
            self.power_down(m, us);
        }
        let s = self.wifi(m);
        if s.boot_at.is_some_and(|at| us >= at) {
            s.boot_at = None;
            s.enabled = true;
            self.say(m, "ready\r\n", us);
        }
    }
    fn power_down(&mut self, m: usize, us: f64) {
        for l in self.wifi(m).links.clone() {
            self.drop_link(m, l, us, false);
        }
        *self.wifi(m) = Station::default();
        self.modules[m].input.clear();
        self.modules[m].baud = self.modules[m].part_baud;
        let on_it: Vec<usize> = self
            .stations()
            .filter(|(_, s)| s.joined == Some(Net::Module(m)))
            .map(|x| x.0)
            .collect();
        for other in on_it {
            let s = self.wifi(other);
            s.joined = None;
            s.ip = None;
            if s.enabled {
                self.say(other, "WIFI DISCONNECT\r\n", us);
            }
            for l in self.wifi(other).links.clone() {
                self.drop_link(other, l, us, false);
            }
        }
    }
    pub(super) fn receive_wifi(&mut self, m: usize, frames: &[(f64, u8)]) {
        if !self.wifi(m).enabled {
            return;
        }
        for (at, value) in frames.iter().copied() {
            let s = self.wifi(m);
            if s.through.is_some() {
                s.held.push(value);
                s.held_at = at;
                if !s.flushing {
                    s.flushing = true;
                    self.timers.push((at + THROUGH_QUIET_US, Timer::Flush(m)));
                }
                continue;
            }
            if let Some((_, length, data)) = &mut s.sending {
                data.push(value);
                if data.len() >= *length {
                    if let Some((link, _, data)) = s.sending.take() {
                        let text = format!("\r\nRecv {} bytes\r\n\r\nSEND OK\r\n", data.len());
                        self.say(m, &text, at);
                        self.transfer(m, link, &data, at);
                    }
                }
                continue;
            }
            if s.echo {
                self.emit(m, &[value], at);
            }
            let text = &mut self.modules[m].input;
            text.push(char::from(value));
            if text.ends_with(LINE) {
                let line = std::mem::take(text);
                self.wifi_command(m, trimmed(&line), at);
            } else if text.chars().count() > 256 {
                text.clear();
            }
        }
    }
    fn wifi_command(&mut self, m: usize, line: &str, at: f64) {
        match self.wifi_answer(m, line, at) {
            Ok(None) => {}
            Ok(Some(list)) => self.say(m, &format!("{}\r\nOK\r\n", lines(&list)), at),
            Err(why) => {
                if !why.is_empty() {
                    let text = format!("{}: {why}", self.modules[m].name);
                    self.note("Wi-Fi", at, text);
                }
                self.say(m, "ERROR\r\n", at);
            }
        }
    }
    /// The lines before `OK`, None when it answers itself or later, or why it is an error (no text: no note).
    fn wifi_answer(
        &mut self,
        m: usize,
        line: &str,
        at: f64,
    ) -> Result<Option<Vec<String>>, String> {
        let done = Ok(Some(Vec::new()));
        let bad = || Err(String::new());
        if line == "AT" {
            return done;
        }
        if line == "ATE0" || line == "ATE1" {
            self.wifi(m).echo = line == "ATE1";
            return done;
        }
        let Some((cmd, query, a)) = at_command(line) else {
            return Err(if line.is_empty() {
                String::new()
            } else {
                format!("지원하지 않는 AT 명령: {line}")
            });
        };
        let arg = |i: usize| a.get(i).map_or("undefined", String::as_str);
        let num = |i: usize| a.get(i).map_or(f64::NAN, |t| js_to_number(t));
        let flag = |i: usize| match num(i) {
            0.0 => Ok(false),
            1.0 => Ok(true),
            _ => Err(String::new()),
        };
        let s = self.wifi(m);
        match cmd {
            "RST" => {
                self.say(m, "\r\nOK\r\n", at);
                self.power_down(m, at);
                self.wifi(m).boot_at = Some(at + BOOT_US);
                Ok(None)
            }
            "GMR" => Ok(Some(
                [
                    "AT version:2.2.0.0(simulated)",
                    "SDK version:v3.4",
                    "compile time:simulated",
                    "Bin version:2.2.0(1MB)",
                ]
                .map(String::from)
                .to_vec(),
            )),
            "UART_CUR" | "UART_DEF" => {
                let baud = num(0);
                if !is_baud(baud) {
                    return Err(format!("지원하지 않는 속도: {}", arg(0)));
                }
                self.say(m, "\r\nOK\r\n", at);
                self.modules[m].baud = baud;
                Ok(None)
            }
            "CWMODE" | "CWMODE_CUR" | "CWMODE_DEF" => {
                if query {
                    return Ok(Some(vec![format!("+CWMODE:{}", s.mode)]));
                }
                let mode = num(0);
                if ![0.0, 1.0, 2.0, 3.0].contains(&mode) {
                    return bad();
                }
                s.mode = mode;
                if mode < 2.0 {
                    s.ap = None;
                }
                done
            }
            "CWSAP" | "CWSAP_CUR" | "CWSAP_DEF" => {
                if query {
                    return match &s.ap {
                        Some(ap) => Ok(Some(vec![format!(
                            "+CWSAP:{},{},{},{},4,0",
                            quoted(&ap.ssid),
                            quoted(&ap.pwd),
                            js_number(ap.channel),
                            ap.ecn
                        )])),
                        None => bad(),
                    };
                }
                if s.mode < 2.0 {
                    return Err("AT+CWSAP는 AT+CWMODE=2 또는 3에서만 됩니다.".into());
                }
                let ecn = num(3);
                let open = ecn == 0.0;
                if arg(0).is_empty()
                    || ![0.0, 2.0, 3.0, 4.0].contains(&ecn)
                    || !open && !(8..=64).contains(&arg(1).chars().count())
                {
                    return Err("AT+CWSAP 값 오류 · 암호는 8~64자, ecn은 0/2/3/4입니다.".into());
                }
                let channel = num(2);
                s.ap = Some(Ap {
                    ssid: arg(0).into(),
                    pwd: if open { String::new() } else { arg(1).into() },
                    channel: if channel.is_nan() || channel == 0.0 {
                        1.0
                    } else {
                        channel
                    },
                    ecn,
                });
                done
            }
            "CWLAP" => {
                let mut seen: Vec<(Ap, String)> = self
                    .order
                    .iter()
                    .filter(|w| **w != m)
                    .filter_map(|w| match &self.modules[*w].kind {
                        Kind::Wifi(w) if w.s.enabled => Some((w.s.ap.clone()?, w.ap_mac.clone())),
                        _ => None,
                    })
                    .collect();
                seen.push((router_ap(), ROUTER_MAC.into()));
                Ok(Some(
                    seen.iter()
                        .enumerate()
                        .map(|(i, (ap, mac))| {
                            format!(
                                "+CWLAP:({},{},{},{},{})",
                                ap.ecn,
                                quoted(&ap.ssid),
                                -40 - i as i32 * 5,
                                quoted(mac),
                                js_number(ap.channel)
                            )
                        })
                        .collect(),
                ))
            }
            "CWJAP" | "CWJAP_CUR" | "CWJAP_DEF" => {
                if query {
                    let Some(net) = s.joined else {
                        return Ok(Some(vec!["No AP".into()]));
                    };
                    let (Some(ap), mac) = self.access_point(net) else {
                        return Ok(Some(vec!["No AP".into()]));
                    };
                    return Ok(Some(vec![format!(
                        "+CWJAP:{},{},{},-40",
                        quoted(&ap.ssid),
                        quoted(&mac),
                        js_number(ap.channel)
                    )]));
                }
                if s.mode != 1.0 && s.mode != 3.0 {
                    return Err("AT+CWJAP는 AT+CWMODE=1 또는 3에서만 됩니다.".into());
                }
                let join =
                    Timer::Join(m, a.first().cloned(), a.get(1).cloned().unwrap_or_default());
                self.timers.push((at + JOIN_US, join));
                Ok(None)
            }
            "CWQAP" => {
                self.leave(m, at);
                done
            }
            "CIFSR" => {
                let Kind::Wifi(w) = &self.modules[m].kind else {
                    return bad();
                };
                let mut out = Vec::new();
                if w.s.ap.is_some() {
                    out.push("+CIFSR:APIP,\"192.168.4.1\"".to_string());
                    out.push(format!("+CIFSR:APMAC,{}", quoted(&w.ap_mac)));
                }
                if w.s.mode == 1.0 || w.s.mode == 3.0 {
                    let ip = w.s.ip.as_deref().unwrap_or("0.0.0.0");
                    out.push(format!("+CIFSR:STAIP,{}", quoted(ip)));
                    out.push(format!("+CIFSR:STAMAC,{}", quoted(&w.sta_mac)));
                }
                Ok(Some(out))
            }
            "CIPMUX" => {
                if query {
                    return Ok(Some(vec![format!("+CIPMUX:{}", u8::from(s.mux))]));
                }
                if !s.links.is_empty() {
                    return Err("연결이 열려 있으면 AT+CIPMUX를 바꿀 수 없습니다.".into());
                }
                if s.server.is_some() {
                    return Err("서버가 열려 있으면 AT+CIPMUX를 바꿀 수 없습니다.".into());
                }
                s.mux = flag(0)?;
                done
            }
            "CIPMODE" => {
                if query {
                    return Ok(Some(vec![format!("+CIPMODE:{}", u8::from(s.cipmode))]));
                }
                let mode = flag(0)?;
                if mode && s.mux {
                    return Err("패스스루(AT+CIPMODE=1)는 AT+CIPMUX=0에서만 됩니다.".into());
                }
                s.cipmode = mode;
                done
            }
            "CIPSERVER" => {
                if !s.mux {
                    return Err("AT+CIPSERVER는 AT+CIPMUX=1 다음에 사용합니다.".into());
                }
                match arg(0) {
                    "0" => s.server = None,
                    "1" => s.server = Some(if a.len() > 1 { num(1) } else { 333.0 }),
                    _ => return bad(),
                }
                done
            }
            "CIPSTART" => self.connect(m, &a, at),
            "CIPDOMAIN" => {
                let host = internet_host(arg(0)).filter(|_| s.joined == Some(Net::Router));
                match host {
                    Some(h) => Ok(Some(vec![format!("+CIPDOMAIN:{}", h.1)])),
                    None => Err(format!(
                        "이름을 찾을 수 없습니다: {} (공유기 STM-Router에 접속해야 인터넷 이름을 찾습니다)",
                        arg(0)
                    )),
                }
            }
            "CIPSTATUS" => {
                let s = self.modules[m].wifi().expect("a Wi-Fi module");
                let state = if !s.links.is_empty() {
                    3
                } else if s.ip.is_some() || s.ap.is_some() {
                    2
                } else {
                    5
                };
                let mut out = vec![format!("STATUS:{state}")];
                out.extend(s.links.iter().map(|l| {
                    let l = &self.links[*l];
                    format!(
                        "+CIPSTATUS:{},{},{},{},{},{}",
                        l.id,
                        quoted(if l.tcp { "TCP" } else { "UDP" }),
                        quoted(&l.host),
                        js_number(l.port),
                        js_number(l.local_port),
                        u8::from(l.server)
                    )
                }));
                Ok(Some(out))
            }
            "CIPSEND" => self.begin_send(m, &a, at),
            "CIPCLOSE" => {
                let id = if s.mux { num(0) } else { 0.0 };
                let Some(link) = self.link(m, id) else {
                    return bad();
                };
                self.drop_link(m, link, at, true);
                done
            }
            _ => Err(format!("지원하지 않는 AT 명령: AT+{cmd}")),
        }
    }
}
