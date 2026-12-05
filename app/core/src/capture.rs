//! Mitschnitt-Weg (experimentell) fuer KWP-Zeitangaben: Anfrage `17 <hi> <lo>` und
//! ISO-TP-Flusskontrolle als rohe CAN-Frames, Antwort per CAN-Log (CRTD) auf der SD-Karte
//! des OVMS mitgeschnitten, danach aus dem Mitschnitt zusammengesetzt.
//!
//! Hintergrund: Die Antwort `57 01 <hi> <lo> ...` verwirft der OVMS-Poller, weil er 0x17
//! als Dienst mit 8-Bit-PID behandelt und `57 <hi>` erwartet (OVMS vehicle_poller.h,
//! POLL_TYPE_HAS_8BIT_PID). Am 26.09. stuerzte das OVMS einmal waehrend des Mitschnitts ab
//! (Event ticker.1@canlog), deshalb nur auf ausdruecklichen Wunsch.

/// Eigene Ausgabezeile des Skripts, wenn nach dem Stopp noch ein Logger in die
/// Temp-Datei schreibt.
pub const LOGGER_LEFT_MARK: &str = "SW451 LOGGER LAEUFT NOCH";

/// Wartezeit nach der Flusskontrolle fuer die Consecutive Frames.
const TAIL_MS: u32 = 150;
/// Pruefanfrage vor dem Mitschnitt: die Fehlerliste, auf die jedes KWP-Modul antwortet,
/// solange es wach ist (so liest die App auch die Fehler).
const GATE_REQUEST: &str = "1802ff00";

/// Datenbytes eines empfangenen Frames (`... 1R11 <ID> <Bytes>`) mit passender ID.
fn rx_frame(line: &str, rx: u16) -> Option<Vec<u8>> {
    let mut tok = line.split_whitespace().skip_while(|t| *t != "1R11");
    tok.next()?;
    if u16::from_str_radix(tok.next()?, 16).ok()? != rx {
        return None;
    }
    tok.map(|t| u8::from_str_radix(t, 16).ok()).collect()
}

/// Setzt ISO-TP-Nachrichten der Empfangs-ID `rx` aus einem CRTD-Mitschnitt zusammen.
/// Single Frame (PCI 0x0L) und First Frame (0x1L LL) plus Consecutive Frames (0x2n)
/// bis zur angegebenen Laenge; Fuellbytes werden abgeschnitten. Unvollstaendige oder
/// aus der Reihe geratene Folgen werden verworfen, nicht als Datensatz geliefert.
pub fn reassemble_isotp(crtd: &str, rx: u16) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    // Laufende Mehrfach-Nachricht: (Soll-Laenge, bisherige Bytes, naechste Sequenznummer).
    let mut open: Option<(usize, Vec<u8>, u8)> = None;
    for line in crtd.lines() {
        let Some(frame) = rx_frame(line, rx) else {
            continue;
        };
        let Some(&pci) = frame.first() else {
            continue;
        };
        let (len, buf, seq) = match pci >> 4 {
            0x0 => {
                open = None;
                let len = usize::from(pci & 0x0F);
                if len > 0 && frame.len() > len {
                    out.push(frame[1..=len].to_vec());
                }
                continue;
            }
            0x1 => {
                let Some(&low) = frame.get(1) else {
                    open = None;
                    continue;
                };
                let len = usize::from(pci & 0x0F) << 8 | usize::from(low);
                // Klassisches CAN: bis 7 Byte gehen in einen Single Frame, ein First
                // Frame darunter ist ungueltig und wird ignoriert (ISO 15765-2).
                if len < 8 {
                    open = None;
                    continue;
                }
                (len, frame[2..].to_vec(), 1)
            }
            0x2 => match open.take() {
                Some((len, mut buf, seq)) if pci & 0x0F == seq => {
                    buf.extend_from_slice(&frame[1..]);
                    (len, buf, (seq + 1) & 0x0F)
                }
                _ => continue,
            },
            _ => continue,
        };
        if buf.len() >= len {
            out.push(buf[..len].to_vec());
            open = None;
        } else {
            open = Some((len, buf, seq));
        }
    }
    out
}

/// Vorbereitung auf dem OVMS (JavaScript, Duktape/ES5), ohne jede Wirkung auf Bus, Logger
/// oder SD-Karte. Legt das globale Hilfsobjekt `sw451` an:
/// - `d` sammelt die DTCs (Zeilen `sw451.d.push("hi lo")`),
/// - `x(c)` fuehrt einen OVMS-Befehl aus und liefert seine Ausgabe,
/// - `w(ms)` wartet aktiv, `t(bytes)` sendet ein rohes Frame an das Modul,
/// - `l()` liefert die Eintraege aus `can log list`, die in UNSERE Temp-Datei schreiben
///   (echtes Format vom 26.09.: `#<id>: open Type:vfs ... Path:<pfad> Size:...`),
/// - `s()` stoppt genau diese per ID. `can log stop` ohne ID wuerde alle CAN-Logger
///   beenden, auch einen Mitschnitt des Nutzers (OVMS canlog.cpp).
///
/// Platzhalter: %PATH% %TX%.
const JS_SETUP: &str = "var sw451={d:[],n:String.fromCharCode(10),\
x:function(c){return OvmsCommand.Exec(c)},\
w:function(m){var t=Date.now();while(Date.now()-t<m){}},\
t:function(b){sw451.x(\"can can1 tx standard %TX% \"+b)},\
l:function(){return sw451.x(\"can log list\").split(\"#\").filter(function(p){\
return p.trim().split(\" \").indexOf(\"Path:%PATH%\")>=0})},\
s:function(){sw451.l().forEach(function(p){sw451.x(\"can log stop \"+parseInt(p,10))})}}";

/// Je DTC eine Zeile, die ihn nur in die Liste schreibt. Platzhalter: %HI% %LO%.
const JS_DTC: &str = "sw451.d.push(\"%HI% %LO%\")";

/// Der ganze Lesevorgang in EINER JS-Ausfuehrung: Die laeuft im Duktape-Task des OVMS zu
/// Ende, auch wenn die SSH-Sitzung abreisst oder die App sie nach der Zeitgrenze beendet.
/// Session wecken (1081) und Pruefanfrage (Fehlerliste), beides wie beim Fehlerlesen.
/// Nur wenn das Modul antwortet (Kopf `Response:`, also Zuendung an): Reste eines
/// abgebrochenen Laufs wegraeumen, Mitschnitt starten, je DTC die Anfrage `03 17 hi lo`
/// und sofort dreimal die Flusskontrolle `30 00 00` (kommt eine zu frueh, ignoriert das
/// Steuergeraet sie; die Klima verlangt sie deutlich schneller als in 300 ms), dann
/// warten. Im finally in jedem Fall den eigenen Logger stoppen, die Datei ausgeben und
/// loeschen und nachpruefen, dass kein Logger mehr in sie schreibt; sonst eine eigene
/// Zeile LOGGER_LEFT_MARK ausgeben. Platzhalter: %TX% %RX% %PATH% %REQ% %TAIL% %MARK%.
const JS_RUN: &str = "sw451.x(\"obdii can1 request device %TX% %RX% 1081\");\
if(sw451.x(\"obdii can1 request device %TX% %RX% %REQ%\").indexOf(\"Response:\")>=0){\
sw451.s();sw451.x(\"vfs rm %PATH%\");sw451.x(\"can log start vfs crtd %PATH% 1:%RX% 1:%TX%\");\
try{sw451.d.forEach(function(k){sw451.t(\"03 17 \"+k);sw451.t(\"30 00 00\");\
sw451.t(\"30 00 00\");sw451.t(\"30 00 00\");sw451.w(%TAIL%)})}\
finally{sw451.s();print(sw451.x(\"vfs cat %PATH%\"));sw451.x(\"vfs rm %PATH%\");\
if(sw451.l().length>0)print(sw451.n+\"%MARK%\"+sw451.n)}}";

/// `script eval '<code>'`: die OVMS-Konsole kennt keine Escapes, der Code darf daher
/// kein einfaches Anfuehrungszeichen enthalten (die Vorlagen oben halten sich daran).
fn eval_line(code: &str) -> String {
    format!("script eval '{code}'")
}

/// Befehlsfolge fuer EINE OVMS-Sitzung zu einem KWP-Modul (tx/rx): Vorbereitung, je DTC
/// eine Zeile fuer die Liste, zum Schluss der ganze Lesevorgang in einer JS-Ausfuehrung
/// (siehe JS_RUN). Nur Lese-Anfragen. Andere CAN-Logger des OVMS bleiben unberuehrt.
/// Ohne DTC leer: dann wird weder gesendet noch geschrieben.
pub fn kwp_times_script(tx: u16, rx: u16, dtcs: &[(u8, u8)], path: &str) -> Vec<String> {
    if dtcs.is_empty() {
        return Vec::new();
    }
    let (tx, rx) = (format!("{tx:x}"), format!("{rx:x}"));
    let mut s = vec![eval_line(
        &JS_SETUP.replace("%PATH%", path).replace("%TX%", &tx),
    )];
    for (hi, lo) in dtcs {
        s.push(eval_line(
            &JS_DTC
                .replace("%HI%", &format!("{hi:02x}"))
                .replace("%LO%", &format!("{lo:02x}")),
        ));
    }
    s.push(eval_line(
        &JS_RUN
            .replace("%PATH%", path)
            .replace("%TX%", &tx)
            .replace("%RX%", &rx)
            .replace("%REQ%", GATE_REQUEST)
            .replace("%TAIL%", &TAIL_MS.to_string())
            .replace("%MARK%", LOGGER_LEFT_MARK),
    ));
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testdata::*;
    use crate::times::parse_kwp_env;

    #[test]
    fn reassemble_real_crtd() {
        // Genau die vier Nachrichten in Mitschnitt-Reihenfolge, Fuellbytes abgeschnitten.
        let msgs = reassemble_isotp(CRTD_REAL, 0x4F8);
        assert_eq!(
            msgs,
            vec![
                MSG_A279.to_vec(),
                MSG_D165.to_vec(),
                MSG_D131.to_vec(),
                MSG_D164.to_vec()
            ]
        );
    }
    #[test]
    fn reassemble_then_parse_real() {
        // Kette Mitschnitt -> Nachricht -> Zeitangaben fuer alle vier Fehler.
        let codes: Vec<(u8, u8)> = reassemble_isotp(CRTD_REAL, 0x4F8)
            .iter()
            .filter_map(|m| parse_kwp_env(m))
            .map(|(hi, lo, _, _)| (hi, lo))
            .collect();
        assert_eq!(
            codes,
            [(0xA2, 0x79), (0xD1, 0x65), (0xD1, 0x31), (0xD1, 0x64)]
        );
    }
    #[test]
    fn reassemble_first_frame_only_is_missing() {
        // Flusskontrolle kam zu frueh: nur First Frame, keine Consecutive Frames.
        let crtd = "\
1790411962.569066 1T11 6B8 03 17 a2 79
1790411962.575935 1T11 6B8 30 00 00
1790411962.571072 1R11 4F8 10 10 57 01 a2 79 20 01
";
        assert!(reassemble_isotp(crtd, 0x4F8).is_empty());
    }
    #[test]
    fn reassemble_incomplete_then_complete() {
        // Ein abgebrochener Ablauf darf den folgenden vollstaendigen nicht verderben.
        let crtd = "\
1790412016.578517 1R11 4F8 10 10 57 01 d1 31 20 00
1790412021.598816 1R11 4F8 10 10 57 01 d1 64 20 00
1790412021.608797 1R11 4F8 21 13 5e 13 a3 13 0a 00
1790412021.618474 1R11 4F8 22 5c e8 9b 0f 06 04 46
";
        assert_eq!(reassemble_isotp(crtd, 0x4F8), vec![MSG_D164.to_vec()]);
    }
    #[test]
    fn reassemble_wrong_sequence_is_dropped() {
        // Consecutive Frame 2 fehlt, stattdessen kommt 3: Folge verwerfen.
        let crtd = "\
1790412021.598816 1R11 4F8 10 10 57 01 d1 64 20 00
1790412021.608797 1R11 4F8 21 13 5e 13 a3 13 0a 00
1790412021.618474 1R11 4F8 23 5c e8 9b 0f 06 04 46
";
        assert!(reassemble_isotp(crtd, 0x4F8).is_empty());
    }
    #[test]
    fn reassemble_ignores_first_frame_below_8_bytes() {
        // ISO 15765-2, klassisches CAN: bis 7 Byte passen in einen Single Frame, ein
        // First Frame mit kleinerer Laenge ist ungueltig und wird ignoriert (auch 0 und 7).
        for crtd in [
            "1.0 1R11 4F8 10 05 57 01 d1 64 20 00\n",
            "1.0 1R11 4F8 10 00 57 01 d1 64 20 00\n",
            "1.0 1R11 4F8 10 07 57 01 d1 64 20 00\n1.1 1R11 4F8 21 aa bb cc dd ee ff 00\n",
        ] {
            assert!(reassemble_isotp(crtd, 0x4F8).is_empty(), "{crtd}");
        }
        // Ein folgender gueltiger Ablauf wird davon nicht verdorben.
        let crtd = "\
1.0 1R11 4F8 10 05 57 01 d1 64 20 00
1790412021.598816 1R11 4F8 10 10 57 01 d1 64 20 00
1790412021.608797 1R11 4F8 21 13 5e 13 a3 13 0a 00
1790412021.618474 1R11 4F8 22 5c e8 9b 0f 06 04 46
";
        assert_eq!(reassemble_isotp(crtd, 0x4F8), vec![MSG_D164.to_vec()]);
    }
    #[test]
    fn reassemble_single_frame_other_ids_and_crlf() {
        // Single Frame (z.B. Negativantwort), fremde IDs und eigene Sendungen ignorieren,
        // CRLF-Zeilenenden der SSH-Konsole vertragen.
        let crtd = "1.0 1T11 6B8 03 17 d1 64\r\n\
                    1.1 1R11 4F9 03 7f 17 12 00 00 00 00\r\n\
                    1.2 1R11 4F8 03 7f 17 12 00 00 00 00\r\n";
        assert_eq!(reassemble_isotp(crtd, 0x4F8), vec![vec![0x7F, 0x17, 0x12]]);
    }

    const PATH: &str = "/sd/n88.crtd";

    /// Nachbildung der OVMS-Konsole fuer die Skriptzeilen (node): jede Zeile laeuft wie
    /// `script eval` im SELBEN JS-Kontext, OvmsCommand.Exec und print sind nachgebildet.
    /// CAN-Logger: `can log start` legt einen an, `can log stop <id>` beendet ihn (ausser
    /// mit stopFails), `can log list` im echten Format vom 26.09. Optionen (JSON): gate
    /// (Antwort auf 1802ff00), cat (Ausgabe von vfs cat), foreign (Pfade fremder Logger),
    /// throwOn (Befehlsteil, bei dem Exec wirft), stopFails.
    const OVMS_SIM: &str = r#"
const vm = require('vm');
const inp = JSON.parse(require('fs').readFileSync(0, 'utf8'));
const o = inp.opts;
const calls = [], errors = [];
let out = '';
let loggers = (o.foreign || []).map((p, i) => ({ id: i + 1, path: p }));
let nextId = loggers.length + 1;
const list = () => loggers.map(l => '#' + l.id + ': open Type:vfs Format:crtd(discard) ' +
  'Filter:1:4f8 1:6b8  Vehicle:SE Path:' + l.path + ' Size:165 Messages:1 Dropped:0 ' +
  'Filtered:0 Rate:0.0%\n  ' + l.path + ': running Size:165\n').join('');
const ctx = vm.createContext({
  print: s => { out += String(s) + '\n'; },
  OvmsCommand: { Exec: c => {
    calls.push(c);
    if (o.throwOn && c.indexOf(o.throwOn) >= 0) throw new Error('Exec: ' + c);
    if (c.startsWith('obdii ')) return c.endsWith(' 1802ff00') ? (o.gate || '') : '';
    if (c === 'can log list') return list();
    let m = /^can log start vfs crtd (\S+) /.exec(c);
    if (m) { loggers.push({ id: nextId++, path: m[1] }); return 'CAN logging to VFS active'; }
    m = /^can log stop (\d+)$/.exec(c);
    if (m) { if (!o.stopFails) loggers = loggers.filter(l => l.id !== +m[1]); return ''; }
    if (c === 'can log stop') { loggers = []; return 'Stopping all loggers'; }
    if (c.startsWith('vfs cat ')) return o.cat || '';
    return '';
  } },
});
for (const l of inp.lines) {
  const m = /^script eval '([^']*)'$/.exec(l);
  if (!m) { errors.push('keine script-eval-Zeile: ' + l); continue; }
  try { vm.runInContext(m[1], ctx); } catch (e) { errors.push(String(e)); }
}
process.stdout.write(JSON.stringify({ calls, out, errors, loggers: loggers.map(l => l.path) }));
"#;

    struct Sim {
        calls: Vec<String>,
        out: String,
        errors: Vec<String>,
        loggers: Vec<String>,
    }

    /// Fuehrt `lines` in der Nachbildung aus; None, wenn node fehlt (dann meldet der Test
    /// das und prueft nur statisch).
    fn simulate(lines: &[String], opts: serde_json::Value) -> Option<Sim> {
        use std::io::Write;
        use std::process::{Command, Stdio};
        let Ok(mut child) = Command::new("node")
            .args(["-e", OVMS_SIM])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
        else {
            eprintln!("node fehlt: Skript-Nachbildung uebersprungen");
            return None;
        };
        let input = serde_json::json!({ "lines": lines, "opts": opts }).to_string();
        child
            .stdin
            .take()
            .expect("stdin")
            .write_all(input.as_bytes())
            .expect("an node");
        let res = child.wait_with_output().expect("node");
        assert!(
            res.status.success(),
            "{}",
            String::from_utf8_lossy(&res.stderr)
        );
        let v: serde_json::Value = serde_json::from_slice(&res.stdout).expect("JSON");
        let strings = |k: &str| -> Vec<String> {
            v[k].as_array()
                .expect(k)
                .iter()
                .map(|x| x.as_str().expect(k).to_string())
                .collect()
        };
        Some(Sim {
            calls: strings("calls"),
            out: v["out"].as_str().expect("out").to_string(),
            errors: strings("errors"),
            loggers: strings("loggers"),
        })
    }

    const GATE_OK: &str = "6b8[4f8] 1802ff00: Response:\n04 a2 79 20 d1 31 20 d1 65 20 d1 64 20          | ..y .1 .e .d    \n";
    const GATE_OFF: &str = "6b8[4f8] 1802ff00: ERROR: timeout waiting for poller/response";
    const FC: &str = "can can1 tx standard 6b8 30 00 00";

    fn own_mark_line(out: &str) -> bool {
        out.lines().any(|l| l.trim() == LOGGER_LEFT_MARK)
    }

    #[test]
    fn script_touches_nothing_before_the_last_line() {
        // Vorbereitung und DTC-Liste haben keine Wirkung auf Bus, Logger oder SD-Karte: bricht
        // die Sitzung vorher ab, bleibt nichts zurueck. Alles Weitere laeuft in EINER
        // JS-Ausfuehrung (letzte Zeile), die auch ohne SSH-Verbindung zu Ende laeuft.
        let s = kwp_times_script(0x6B8, 0x4F8, &[(0xD1, 0x64), (0xA2, 0x79)], PATH);
        assert_eq!(s.len(), 4, "Vorbereitung, zwei DTC, Ausfuehrung");
        assert_eq!(s[1], "script eval 'sw451.d.push(\"d1 64\")'");
        assert_eq!(s[2], "script eval 'sw451.d.push(\"a2 79\")'");
        let Some(sim) = simulate(&s[..3], serde_json::json!({ "gate": GATE_OK })) else {
            return;
        };
        assert!(sim.errors.is_empty(), "{:?}", sim.errors);
        assert!(sim.calls.is_empty(), "{:?}", sim.calls);
    }

    #[test]
    fn script_reads_all_faults_in_one_run_and_stops_only_its_own_logger() {
        let s = kwp_times_script(0x6B8, 0x4F8, &[(0xD1, 0x64), (0xA2, 0x79)], PATH);
        let opts = serde_json::json!({
            "gate": GATE_OK, "cat": "1.0 CXX OVMS CRTD", "foreign": ["/sd/mein.crtd"]
        });
        let Some(sim) = simulate(&s, opts) else {
            return;
        };
        assert!(sim.errors.is_empty(), "{:?}", sim.errors);
        let expected: Vec<&str> = [
            // Session wecken und Pruefanfrage (so wie beim Fehlerlesen), noch ohne Log.
            "obdii can1 request device 6b8 4f8 1081",
            "obdii can1 request device 6b8 4f8 1802ff00",
            // Reste eines abgebrochenen Laufs: kein eigener Logger, Datei weg.
            "can log list",
            "vfs rm /sd/n88.crtd",
            "can log start vfs crtd /sd/n88.crtd 1:4f8 1:6b8",
            // Je DTC die Anfrage, sofort danach dreimal die Flusskontrolle.
            "can can1 tx standard 6b8 03 17 d1 64",
            FC,
            FC,
            FC,
            "can can1 tx standard 6b8 03 17 a2 79",
            FC,
            FC,
            FC,
            // Nur den eigenen Logger (per ID) stoppen, ausgeben, loeschen, nachpruefen.
            "can log list",
            "can log stop 2",
            "vfs cat /sd/n88.crtd",
            "vfs rm /sd/n88.crtd",
            "can log list",
        ]
        .to_vec();
        assert_eq!(sim.calls, expected);
        assert_eq!(
            sim.loggers,
            ["/sd/mein.crtd"],
            "fremder Logger laeuft weiter"
        );
        assert!(sim.out.contains("1.0 CXX OVMS CRTD"), "{}", sim.out);
        assert!(!own_mark_line(&sim.out), "{}", sim.out);
    }

    #[test]
    fn script_without_answer_starts_no_log_and_sends_no_frames() {
        // Zuendung aus: die Pruefanfrage laeuft in den Timeout. Kein Log, keine rohen Frames.
        let s = kwp_times_script(0x6B8, 0x4F8, &[(0xD1, 0x64)], PATH);
        let Some(sim) = simulate(&s, serde_json::json!({ "gate": GATE_OFF })) else {
            return;
        };
        assert!(sim.errors.is_empty(), "{:?}", sim.errors);
        assert_eq!(
            sim.calls,
            [
                "obdii can1 request device 6b8 4f8 1081",
                "obdii can1 request device 6b8 4f8 1802ff00"
            ]
        );
        assert!(sim.out.is_empty(), "{}", sim.out);
    }

    #[test]
    fn script_stops_its_logger_even_if_sending_fails() {
        // Wirft ein Befehl mitten im Ablauf, stoppt der Logger trotzdem (finally), die
        // Temp-Datei wird ausgegeben und geloescht.
        let s = kwp_times_script(0x6B8, 0x4F8, &[(0xD1, 0x64), (0xA2, 0x79)], PATH);
        let opts = serde_json::json!({ "gate": GATE_OK, "throwOn": "03 17 a2 79" });
        let Some(sim) = simulate(&s, opts) else {
            return;
        };
        assert!(
            sim.loggers.is_empty(),
            "Logger laeuft noch: {:?}",
            sim.loggers
        );
        let tail: Vec<&str> = sim
            .calls
            .iter()
            .rev()
            .take(5)
            .rev()
            .map(String::as_str)
            .collect();
        assert_eq!(
            tail,
            [
                "can log list",
                "can log stop 1",
                "vfs cat /sd/n88.crtd",
                "vfs rm /sd/n88.crtd",
                "can log list"
            ]
        );
        // Der Fehler selbst wird gemeldet, nicht verschluckt.
        assert_eq!(sim.errors.len(), 1, "{:?}", sim.errors);
    }

    #[test]
    fn script_reports_its_logger_still_running() {
        // Laesst sich der eigene Logger nicht stoppen, meldet das Skript es in einer eigenen
        // Zeile (die App zeigt dann einen Hinweis).
        let s = kwp_times_script(0x6B8, 0x4F8, &[(0xD1, 0x64)], PATH);
        let opts = serde_json::json!({ "gate": GATE_OK, "stopFails": true });
        let Some(sim) = simulate(&s, opts) else {
            return;
        };
        assert!(sim.errors.is_empty(), "{:?}", sim.errors);
        assert!(own_mark_line(&sim.out), "{}", sim.out);
    }

    #[test]
    fn script_never_stops_all_loggers() {
        // "can log stop" ohne ID beendet ALLE CAN-Logger des OVMS, auch einen Mitschnitt
        // des Nutzers (OVMS canlog.cpp).
        let all = kwp_times_script(0x6B8, 0x4F8, &[(0xD1, 0x64)], PATH).join("\n");
        assert_eq!(
            all.matches("can log stop").count(),
            all.matches("\"can log stop \"+parseInt(").count(),
            "Stopp ohne ID"
        );
    }

    #[test]
    fn script_three_flow_controls_right_after_each_request() {
        // Ohne Wartezeit zwischen Anfrage und Flusskontrolle (die Klima verlangt sie
        // schneller als in 300 ms), erst danach die Wartezeit fuer die Consecutive Frames.
        let s = kwp_times_script(0x6B8, 0x4F8, &[(0xD1, 0x64)], PATH);
        let fc = "sw451.t(\"30 00 00\")";
        let seq = format!("sw451.t(\"03 17 \"+k);{fc};{fc};{fc};sw451.w({TAIL_MS})");
        let last = s.last().expect("Ausfuehrung");
        assert_eq!(last.matches(&seq).count(), 1, "{last}");
        assert_eq!(last.matches("sw451.w(").count(), 1, "{last}");
    }

    #[test]
    fn script_has_no_address_or_credentials() {
        let all = kwp_times_script(0x6B8, 0x4F8, &[(0xD1, 0x64), (0xA2, 0x79)], PATH).join("\n");
        // Keine Adresse (Ziffer.Ziffer) und keine Zugangsdaten im Skript.
        let dotted_number = all
            .as_bytes()
            .windows(3)
            .any(|w| w[0].is_ascii_digit() && w[1] == b'.' && w[2].is_ascii_digit());
        assert!(!dotted_number, "Adresse im Skript");
        assert!(
            !all.contains("ssh") && !all.contains('@'),
            "Zugangsdaten im Skript"
        );
    }
    #[test]
    fn script_lines_fit_ovms_console() {
        // Die OVMS-Konsole (microrl) nimmt hoechstens 799 Zeichen je Zeile und verwirft
        // den Rest stillschweigend. Quoting ohne Escapes: genau ein Paar einfacher
        // Anfuehrungszeichen um den Code, kein Backslash, kein Tab (Tab = Vervollstaendigung).
        let dtcs: Vec<(u8, u8)> = (0..40).map(|i| (0xD1, i)).collect();
        for l in kwp_times_script(0x7A2, 0x7A3, &dtcs, PATH) {
            assert!(l.len() < 800, "{} Zeichen: {l}", l.len());
            assert!(
                l.starts_with("script eval '") && l.ends_with('\''),
                "Quoting: {l}"
            );
            assert_eq!(l.matches('\'').count(), 2, "inneres Hochkomma: {l}");
            assert!(!l.contains(['\\', '\t']), "Backslash oder Tab: {l}");
        }
    }
    #[test]
    fn script_empty_without_dtcs() {
        // Ohne Fehler nichts auf die SD-Karte schreiben und nichts senden.
        assert!(kwp_times_script(0x6B8, 0x4F8, &[], PATH).is_empty());
    }
}
