//! A session with a stand-in for GDB: it answers each command with the reply of the first matching beginning.

use super::*;

type Reply = Box<dyn Fn(&str) -> String + Send + Sync>;
#[derive(Default)]
struct Fake {
    replies: Vec<(&'static str, Reply)>,
    sent: Mutex<Vec<String>>,
    session: Mutex<Option<GdbSession>>,
    silent: bool,
}
impl Pipe for Fake {
    fn write(&self, data: &[u8]) -> R<()> {
        let text = String::from_utf8_lossy(data).into_owned();
        self.sent.lock().unwrap().push(text.clone());
        if self.silent {
            return Ok(());
        }
        let digits = text.bytes().take_while(u8::is_ascii_digit).count();
        let (token, command) = text.trim_end().split_at(digits);
        let reply = self
            .replies
            .iter()
            .find(|(start, _)| command.starts_with(start))
            .map_or("^done".into(), |(_, reply)| reply(command));
        let session = self.session.lock().unwrap().clone().unwrap();
        let line = format!("{token}{reply}");
        std::thread::spawn(move || session.receive(&line));
        Ok(())
    }
    fn terminate(&self) {}
    fn pid(&self) -> u32 {
        0
    }
}
type Events = Arc<Mutex<Vec<(String, Value)>>>;
fn fake(replies: Vec<(&'static str, Reply)>) -> (GdbSession, Arc<Fake>, Events) {
    let events: Events = Arc::default();
    let heard = events.clone();
    let session = GdbSession::new(Arc::new(move |kind, value| {
        heard.lock().unwrap().push((kind.to_string(), value));
    }));
    let fake = Arc::new(Fake {
        replies,
        ..Fake::default()
    });
    *fake.session.lock().unwrap() = Some(session.clone());
    {
        let mut kept = session.kept();
        kept.open = true;
        kept.state = "paused".into();
        kept.files.insert("main.c".into());
        kept.process = Some(fake.clone());
    }
    (session, fake, events)
}
fn says(text: &'static str) -> Reply {
    Box::new(move |_| text.to_string())
}
fn sent(fake: &Fake) -> Vec<String> {
    fake.sent.lock().unwrap().clone()
}
fn refused(result: R<impl std::fmt::Debug>, part: &str) {
    let error = result.unwrap_err();
    assert!(error.contains(part), "{error}");
}

#[test]
fn commands_are_numbered_and_resolved_by_their_token() {
    let (s, gdb, _) = fake(vec![(
        "-data-evaluate-expression",
        says(r#"^done,value="42""#),
    )]);
    assert_eq!(s.evaluate(&json!("count + 1")).unwrap(), "42");
    assert_eq!(sent(&gdb)[0], "1-data-evaluate-expression \"count + 1\"\n");
    // Comparisons only read.
    assert_eq!(s.evaluate(&json!("a[2] == 3")).unwrap(), "42");
}

#[test]
fn watch_expressions_with_side_effects_never_reach_gdb() {
    let (s, gdb, _) = fake(vec![]);
    let long = "x".repeat(251);
    for bad in [
        "x = 1", "x++", "--x", "x += 2", "f()", "a; b", "x <<= 1", "", &long,
    ] {
        refused(s.evaluate(&json!(bad)), "읽기 전용 감시식");
    }
    refused(s.evaluate(&json!(5)), "읽기 전용 감시식");
    assert!(sent(&gdb).is_empty());
}

#[test]
fn an_error_record_is_an_error_with_gdbs_message() {
    let (s, _, _) = fake(vec![(
        "-data-evaluate-expression",
        says(r#"^error,msg="No symbol \"nope\" in current context.""#),
    )]);
    refused(
        s.evaluate(&json!("nope")),
        "No symbol \"nope\" in current context",
    );
}

#[test]
fn stopped_and_running_records_update_the_state_and_are_told() {
    let (s, _, events) = fake(vec![]);
    s.receive(r#"*running,thread-id="all""#);
    assert_eq!(s.state(), "running");
    s.receive(r#"*stopped,reason="end-stepping-range",frame={line="8"}"#);
    assert_eq!(s.state(), "paused");
    s.receive(r#"~"console text\n""#);
    s.receive("not mi at all");
    s.receive(r#"*stopped,reason="exited-normally""#);
    assert_eq!(s.state(), "exited");
    let told: Vec<String> = events
        .lock()
        .unwrap()
        .iter()
        .map(|(_, v)| v.as_str().unwrap_or(field(v, "state")).to_string())
        .collect();
    assert_eq!(
        told,
        [
            "running",
            "paused",
            "console text\n",
            "not mi at all\n",
            "exited"
        ]
    );
}

#[test]
fn the_halt_while_connecting_to_a_board_is_no_pause() {
    // No "??" frame before main.
    let (s, _, events) = fake(vec![]);
    s.kept().state = "starting".into();
    s.receive(r#"*stopped,frame={addr="0x08000ab4",func="??"}"#);
    assert_eq!(s.state(), "starting");
    s.receive(r#"*running,thread-id="all""#);
    s.receive(r#"*stopped,reason="breakpoint-hit",frame={func="main",line="22"}"#);
    let events = events.lock().unwrap();
    let states: Vec<&str> = events.iter().map(|(_, v)| field(v, "state")).collect();
    assert_eq!(states, ["running", "paused"]);
}

#[test]
fn stepping_needs_a_paused_target_and_unknown_actions_are_refused() {
    let (s, gdb, _) = fake(vec![]);
    s.action("over").unwrap();
    assert_eq!(sent(&gdb)[0], "1-exec-next\n");
    s.kept().state = "running".into();
    refused(s.action("into"), "일시정지");
    s.action("pause").unwrap();
    assert_eq!(sent(&gdb)[1], "2-exec-interrupt --all\n");
    refused(s.action("reverse"), "지원하지 않는");
}

#[test]
fn breakpoints_are_checked_replaced_and_reported_as_verified_or_pending() {
    let place: Reply = Box::new(|command| {
        if command.contains("later.c") {
            r#"^done,bkpt={number="2",addr="<PENDING>",line="0"}"#.into()
        } else {
            r#"^done,bkpt={number="1",addr="0x0800",line="12"}"#.into()
        }
    });
    let (s, gdb, events) = fake(vec![("-break-insert", place)]);
    let result = s
        .set_breakpoints(&[
            json!({"file": "main.c", "line": 10}),
            json!({"file": "later.c", "line": 5}),
        ])
        .unwrap();
    let expected = json!([
        {"file": "main.c", "line": 10, "verified": true, "actualLine": 12},
        {"file": "later.c", "line": 5, "verified": false, "actualLine": 5},
    ]);
    assert_eq!(result, expected);
    assert_eq!(events.lock().unwrap()[0].1, expected);
    s.set_breakpoints(&[]).unwrap();
    let all = sent(&gdb);
    assert!(all.contains(&"3-break-delete 1\n".into()), "{all:?}");
    assert!(all.contains(&"4-break-delete 2\n".into()), "{all:?}");
    refused(
        s.set_breakpoints(&[json!({"file": "../x.c", "line": 1})]),
        "중단점 위치",
    );
    refused(
        s.set_breakpoints(&[json!({"file": "main.c", "line": 0})]),
        "중단점 위치",
    );
}

#[test]
fn memory_reads_are_bounded_and_commands_fail_after_the_end() {
    let (s, _, _) = fake(vec![(
        "-data-read-memory-bytes",
        says(r#"^done,memory=[{begin="0x20000000",contents="0102"}]"#),
    )]);
    assert_eq!(
        s.memory(&json!("0x20000000"), &json!(2)).unwrap(),
        json!([{"begin": "0x20000000", "contents": "0102"}])
    );
    for (address, count) in [
        ("$sp", json!(4)),
        ("0x10", json!(0)),
        ("0x10", json!(4097)),
        ("0x10", json!(1.5)),
    ] {
        refused(s.memory(&json!(address), &count), "주소와 길이");
    }
    s.finish("closed");
    assert_eq!(s.state(), "idle");
    refused(s.command("-gdb-version"), "디버거를 먼저 시작");
}

#[test]
fn waiting_commands_fail_when_the_session_ends() {
    let (s, _, _) = fake(vec![]);
    let gdb = Arc::new(Fake {
        silent: true,
        ..Fake::default()
    });
    s.kept().process = Some(gdb.clone());
    let asking = s.clone();
    let waiting = std::thread::spawn(move || asking.command("-exec-continue"));
    while sent(&gdb).is_empty() {
        std::thread::sleep(Duration::from_millis(5));
    }
    s.finish(ENDED);
    refused(waiting.join().unwrap(), "연결이 종료");
}
