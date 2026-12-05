use crate::capture;
use crate::cells;
use crate::charge::{valid_name, FetchPlan, FetchReport, FetchedFile, LocalFile};
use crate::rdks;
use crate::status;
use crate::times::{self, Times};
use std::io::Write;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

pub struct OvmsConfig {
    pub host: String,
    pub password: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum OvmsResult {
    Data(Vec<u8>),
    BusAsleep,
    NoResponse,
    Nrc(u8),
    SshError(String),
}

const LEGACY: &[&str] = &[
    "-o",
    "ConnectTimeout=8",
    // Stuerzt das OVMS mitten in der Sitzung ab, gibt ssh nach 3 unbeantworteten
    // Keepalives im Abstand von 5 s auf, statt bis zum TCP-Keepalive zu haengen. Jedes
    // Paket vom Modul setzt den Zaehler zurueck; wolfSSH im OVMS beantwortet die Anfrage
    // (REQUEST_FAILURE), ein lebendes Modul wird also nie getrennt.
    "-o",
    "ServerAliveInterval=5",
    "-o",
    "ServerAliveCountMax=3",
    "-o",
    "StrictHostKeyChecking=no",
    "-o",
    "HostKeyAlgorithms=+ssh-rsa",
    "-o",
    "PubkeyAcceptedAlgorithms=+ssh-rsa",
    "-o",
    "KexAlgorithms=+diffie-hellman-group14-sha1",
];

pub fn parse_ovms_output(out: &str) -> OvmsResult {
    let t = out.trim();
    let lower = t.to_lowercase();
    if lower.contains("error") || lower.contains("failed") {
        // Code hinter "code" suchen
        if let Some(idx) = lower.find("code") {
            // Token aus der kleingeschriebenen Kopie schneiden (Hex ist case-insensitiv),
            // damit der in `lower` gefundene Offset und der geschnittene String zusammenpassen.
            let code = lower[idx + 4..].split_whitespace().next().unwrap_or("");
            if let Ok(v) = u32::from_str_radix(code.trim_start_matches("0x"), 16) {
                return match v {
                    0xFFFF_FFFE => OvmsResult::BusAsleep,
                    0xFFFF_FFFF => OvmsResult::NoResponse,
                    n if n > 0 && n < 0x100 => OvmsResult::Nrc(n as u8),
                    _ => OvmsResult::SshError(t.to_string()),
                };
            }
        }
        if lower.contains("transmission failure") {
            return OvmsResult::BusAsleep;
        }
        if lower.contains("timeout") {
            return OvmsResult::NoResponse;
        }
        return OvmsResult::SshError(t.to_string());
    }
    // Erfolg: die obdii-Ausgabe ist eine Kopfzeile ("<tx>[<rx>] <req>: Response:") plus
    // Hexdump mit ASCII-Spalte (OVMS vehicle_shell.cpp). Ohne Kopfzeile kam die Anfrage nie
    // beim OVMS an (SSH-Fehler, falsches Passwort, leere Ausgabe): das ist KEINE leere
    // Antwort, sonst meldete die App "kein Fehler" bzw. "geloescht".
    match hexdump_after(t, "Response:") {
        Some(bytes) => OvmsResult::Data(bytes),
        None if t.is_empty() => OvmsResult::SshError("keine Ausgabe vom OVMS".to_string()),
        None => OvmsResult::SshError(t.to_string()),
    }
}

/// Bytes des Hexdumps hinter der ersten Zeile, die auf `header` endet; None ohne diese
/// Kopfzeile. Je Zeile zaehlt nur der Teil vor der ASCII-Spalte ('|'). Der Hexdump endet
/// an der ersten Zeile, die nicht nur aus 2-stelligen Hex-Bytes besteht; eine leere
/// Antwort ("-") ergibt keine Bytes. (Reales Format, Live-Tests 13.08. und 26.09.)
fn hexdump_after(out: &str, header: &str) -> Option<Vec<u8>> {
    let mut lines = out.lines().skip_while(|l| !l.trim_end().ends_with(header));
    lines.next()?;
    Some(hexdump_rows(lines))
}

/// Bytes der Hexdump-Zeilen bis zur ersten Zeile, die keine ist (siehe hexdump_after).
fn hexdump_rows<'a>(lines: impl Iterator<Item = &'a str>) -> Vec<u8> {
    let mut bytes = Vec::new();
    for line in lines {
        let hexpart = line.split('|').next().unwrap_or("");
        let row: Option<Vec<u8>> = hexpart
            .split_whitespace()
            .map(|tok| match tok.len() {
                2 => u8::from_str_radix(tok, 16).ok(),
                _ => None,
            })
            .collect();
        match row {
            Some(row) if !row.is_empty() => bytes.extend(row),
            _ => break,
        }
    }
    bytes
}

/// sshpass plus ssh mit den LEGACY-Optionen zum Modul, noch ohne Befehl. Das Passwort
/// geht ueber die Umgebung (sshpass -e, SSHPASS), nicht ueber die Kommandozeile, die
/// jeder lokale Nutzer per ps lesen kann.
fn ssh_command(cfg: &OvmsConfig) -> Command {
    let mut c = Command::new("sshpass");
    c.env("SSHPASS", &cfg.password)
        .args(["-e", "ssh"])
        .args(LEGACY)
        .arg(format!("ovms@{}", cfg.host));
    c
}

/// Zeitgrenze fuer eine Einzelabfrage (SSH-Aufbau bis 8 s plus obdii-Timeout bis 3 s).
const SINGLE_TIMEOUT: Duration = Duration::from_secs(25);
/// Mindest-Zeitgrenze fuer eine Mehrbefehls-Sitzung (siehe script_timeout).
const SCRIPT_TIMEOUT: Duration = Duration::from_secs(60);

/// Startet `cmd`, schreibt optional `input` auf stdin (danach EOF) und sammelt stdout
/// und stderr ein. Laeuft der Prozess laenger als `timeout`, wird seine ganze
/// Prozessgruppe (sshpass samt ssh) beendet und ein Fehler geliefert: Ein haengendes
/// OVMS darf die App nicht endlos blockieren.
fn run_with_timeout(
    cmd: Command,
    input: Option<&str>,
    timeout: Duration,
) -> Result<String, String> {
    run_classified(cmd, input, timeout).map_err(|f| f.message)
}

/// Fehlschlag von run_classified: `message` ist der Text, den die bisherigen Aufrufer von
/// run_with_timeout bekommen (unveraendert), `error` seine Einordnung fuer den
/// Fahrzeugstatus und den Verbindungstest.
#[derive(Debug)]
struct RunFailure {
    message: String,
    error: status::ConnError,
}

/// Kern von run_with_timeout mit eingeordnetem Fehler. Laeuft ssh und scheitert selbst
/// (Name nicht aufloesbar, Passwort falsch), ist das hier noch kein Fehler: die Meldung
/// steht in der Ausgabe, eingeordnet wird sie dort (status::session_error).
fn run_classified(
    mut cmd: Command,
    input: Option<&str>,
    timeout: Duration,
) -> Result<String, RunFailure> {
    use status::{ConnError, ConnErrorKind};
    use std::io::Read;
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    let program = cmd.get_program().to_string_lossy().into_owned();
    let mut child = cmd
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| {
            // Fehlt das Programm (sshpass nicht installiert), meldet spawn NotFound.
            let kind = match e.kind() {
                std::io::ErrorKind::NotFound => ConnErrorKind::SshMissing,
                _ => ConnErrorKind::Other,
            };
            RunFailure {
                message: format!("ssh nicht ausfuehrbar: {e}"),
                error: ConnError::new(kind, format!("{program} nicht ausführbar: {e}")),
            }
        })?;
    let written = match (child.stdin.take(), input) {
        (Some(mut stdin), Some(text)) => stdin.write_all(text.as_bytes()),
        _ => Ok(()),
    };
    let reader = |pipe: Option<Box<dyn Read + Send>>| {
        std::thread::spawn(move || {
            let mut buf = Vec::new();
            if let Some(mut p) = pipe {
                let _ = p.read_to_end(&mut buf);
            }
            buf
        })
    };
    let out_t = reader(
        child
            .stdout
            .take()
            .map(|p| Box::new(p) as Box<dyn Read + Send>),
    );
    let err_t = reader(
        child
            .stderr
            .take()
            .map(|p| Box::new(p) as Box<dyn Read + Send>),
    );
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if start.elapsed() >= timeout => {
                kill_group(&mut child);
                // Die Lesethreads nicht abwarten: ein verwaister Enkelprozess koennte die
                // Pipes noch halten. Sie enden von selbst, sobald er stirbt.
                let message = format!(
                    "Zeitüberschreitung nach {} s, OVMS antwortet nicht.",
                    timeout.as_secs_f32().round()
                );
                return Err(RunFailure {
                    error: ConnError::new(ConnErrorKind::Timeout, message.clone()),
                    message,
                });
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(20)),
            Err(e) => {
                return Err(RunFailure {
                    message: format!("ssh nicht ausfuehrbar: {e}"),
                    error: ConnError::new(
                        ConnErrorKind::Other,
                        format!("{program} nicht ausführbar: {e}"),
                    ),
                })
            }
        }
    }
    let stdout = out_t.join().unwrap_or_default();
    let stderr = err_t.join().unwrap_or_default();
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&stdout),
        String::from_utf8_lossy(&stderr)
    );
    match written {
        Ok(()) => Ok(text),
        // Meist hat ssh schon aufgegeben (etwa Name nicht aufloesbar) und stdin geschlossen:
        // der Grund steht dann in seiner Ausgabe.
        Err(e) => Err(RunFailure {
            message: format!("Befehle nicht uebertragen: {e}; {}", text.trim()),
            error: if text.trim().is_empty() {
                ConnError::new(
                    ConnErrorKind::Other,
                    format!("Befehle nicht übertragen: {e}"),
                )
            } else {
                status::session_error(&text)
            },
        }),
    }
}

/// Beendet den Kindprozess samt seiner Prozessgruppe (sshpass startet ssh als Kind).
fn kill_group(child: &mut std::process::Child) {
    #[cfg(unix)]
    {
        let _ = Command::new("kill")
            .args(["-KILL", "--", &format!("-{}", child.id())])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    let _ = child.kill();
    let _ = child.wait();
}

fn run_ovms(cfg: &OvmsConfig, command: &str) -> Result<String, String> {
    let mut cmd = ssh_command(cfg);
    cmd.arg(command);
    run_with_timeout(cmd, None, SINGLE_TIMEOUT)
}

pub fn request(cfg: &OvmsConfig, tx: u16, rx: u16, req_hex: &str) -> OvmsResult {
    let cmd = format!("obdii can1 request device {:X} {:X} {}", tx, rx, req_hex);
    match run_ovms(cfg, &cmd) {
        Ok(s) => parse_ovms_output(&s),
        Err(e) => OvmsResult::SshError(e),
    }
}

/// Temp-Datei fuer den experimentellen Mitschnitt auf der SD-Karte (wird danach
/// geloescht). Name aus der Zeit, als nur das RDKS (N88) so gelesen wurde; beibehalten,
/// damit ein Lauf die Reste eines abgebrochenen frueheren Laufs mit wegraeumt.
const TIMES_LOG_PATH: &str = "/sd/n88.crtd";

/// stdin fuer eine Mehrbefehls-Sitzung: je Befehl eine Zeile, zum Schluss `exit`,
/// damit die Konsole die Sitzung selbst beendet. Ein Zeilenumbruch IN einem Befehl
/// wuerde einen weiteren Befehl einschleusen und wird abgelehnt.
fn script_stdin(lines: &[String]) -> Result<String, String> {
    let mut input = input_lines(lines)?;
    input.push_str("exit\n");
    Ok(input)
}

/// Befehle als stdin-Zeilen, ohne `exit` (die Sitzung geht danach weiter). Ein
/// Zeilenumbruch IN einem Befehl wuerde einen weiteren Befehl einschleusen: abgelehnt.
fn input_lines(lines: &[String]) -> Result<String, String> {
    let mut input = String::new();
    for l in lines {
        if l.contains(['\n', '\r']) {
            return Err(format!("Befehl mit Zeilenumbruch abgelehnt: {l:?}"));
        }
        input.push_str(l);
        input.push('\n');
    }
    Ok(input)
}

/// Zeitgrenze fuer eine Mehrbefehls-Sitzung: mindestens SCRIPT_TIMEOUT, bei vielen
/// Befehlen mehr. Ein stilles Modul kostet je obdii-Anfrage bis 3 s; bricht die Sitzung
/// vorher ab, gingen auch die schon gelesenen Antworten verloren.
fn script_timeout(lines: usize) -> Duration {
    SCRIPT_TIMEOUT.max(Duration::from_secs(20 + 4 * lines as u64))
}

/// Fuehrt mehrere OVMS-Befehle in EINER SSH-Sitzung aus (Befehle ueber stdin, kein
/// Kommandoargument), Ausgabe gesammelt. Schont das Modul: am 26.09. stuerzte es ab,
/// als alle ~3 s eine neue Sitzung aufging.
fn run_ovms_script(cfg: &OvmsConfig, lines: &[String]) -> Result<String, String> {
    run_script_classified(cfg, lines, script_timeout(lines.len())).map_err(|f| f.message)
}

/// Kern von run_ovms_script mit eingeordnetem Fehler und eigener Zeitgrenze.
fn run_script_classified(
    cfg: &OvmsConfig,
    lines: &[String],
    timeout: Duration,
) -> Result<String, RunFailure> {
    let input = script_stdin(lines).map_err(|message| RunFailure {
        error: status::ConnError::new(status::ConnErrorKind::Other, message.clone()),
        message,
    })?;
    run_classified(ssh_command(cfg), Some(&input), timeout)
}

/// Alle obdii-Anfragen `reqs` (tx, rx, Anfrage in Hex) in EINER SSH-Sitzung, Befehle
/// ueber stdin, nichts sonst (kein Skript, kein CAN-Log). Ergebnis je Anfrage in deren
/// Reihenfolge, zugeordnet ueber die Kopfzeile der Antwort (results_from_session). Die
/// Zeitgrenze waechst mit der Zahl der Anfragen (script_timeout). Ersetzt je eine
/// Anmeldung pro Anfrage: am 26.09. stuerzte das OVMS ab, als alle ~3 s eine neue
/// Sitzung aufging.
pub fn session(cfg: &OvmsConfig, reqs: &[(u16, u16, &str)]) -> Vec<OvmsResult> {
    session_with(|lines| run_ovms_script(cfg, lines), reqs)
}

/// Kern von session mit austauschbarem Sitzungs-Runner (fuer Tests ohne SSH). Ohne
/// Anfrage keine Sitzung; scheitert die Sitzung selbst, traegt jede Anfrage den Fehler.
fn session_with<F>(run: F, reqs: &[(u16, u16, &str)]) -> Vec<OvmsResult>
where
    F: FnOnce(&[String]) -> Result<String, String>,
{
    if reqs.is_empty() {
        return Vec::new();
    }
    match run(&obdii_lines(reqs)) {
        Ok(out) => results_from_session(&out, reqs),
        Err(e) => vec![OvmsResult::SshError(e); reqs.len()],
    }
}

/// Kopfzeile einer obdii-Antwort, "<tx>[<rx>] <req>: <Rest>" (OVMS vehicle_shell.cpp,
/// Hex klein, ohne fuehrende Nullen), auch direkt hinter einem Prompt. Liefert tx, rx,
/// Anfrage und Rest ("Response:" oder "ERROR: ..."). Echo, Hexdump und ASCII-Spalte
/// scheitern an tx oder rx (keine reine Hexzahl vor '[' bzw. vor "] ").
fn obdii_header(line: &str) -> Option<(u16, u16, &str, &str)> {
    let (tx, rest) = without_prompt(line).split_once('[')?;
    let (rx, rest) = rest.split_once("] ")?;
    let (req, rest) = rest.split_once(':')?;
    let tx = u16::from_str_radix(tx, 16).ok()?;
    let rx = u16::from_str_radix(rx, 16).ok()?;
    Some((tx, rx, req, rest.trim()))
}

/// Ergebnis je Anfrage aus der gesammelten Ausgabe EINER Sitzung. Zugeordnet wird ueber
/// die Kopfzeile "<tx>[<rx>] <req>:", auch bei "ERROR:"-Zeilen: dieselbe Anfrage an
/// mehrere Module (1802FF00) unterscheiden erst tx und rx. Stellt eine Sitzung dieselbe
/// Anfrage mehrmals, gehoert die n-te Kopfzeile zur n-ten Anfrage. Fehlt die Kopfzeile
/// (Sitzung abgebrochen, falsches Passwort), ist das ein SshError, nie eine leere Antwort.
pub fn results_from_session(out: &str, reqs: &[(u16, u16, &str)]) -> Vec<OvmsResult> {
    let lines: Vec<&str> = out.lines().collect();
    let mut answers: Vec<(u16, u16, &str, Option<OvmsResult>)> = lines
        .iter()
        .enumerate()
        .filter_map(|(i, line)| {
            let (tx, rx, req, rest) = obdii_header(line)?;
            let result = if rest == "Response:" {
                OvmsResult::Data(hexdump_rows(lines[i + 1..].iter().copied()))
            } else {
                parse_ovms_output(rest)
            };
            Some((tx, rx, req, Some(result)))
        })
        .collect();
    if answers.is_empty() {
        let why = session_failure(out);
        return vec![OvmsResult::SshError(why); reqs.len()];
    }
    reqs.iter()
        .map(|(tx, rx, req)| {
            answers
                .iter_mut()
                .find(|(t, r, q, a)| {
                    a.is_some() && (t, r) == (tx, rx) && q.eq_ignore_ascii_case(req)
                })
                .and_then(|(_, _, _, a)| a.take())
                .unwrap_or_else(|| {
                    OvmsResult::SshError(format!("keine Antwort auf {req} in der Sitzung"))
                })
        })
        .collect()
}

/// Warum eine Sitzung keine einzige Antwort brachte: ihre letzte aussagekraeftige Zeile
/// (z.B. die SSH-Meldung auf stderr), ohne Begruessung davor, Echo, "exit" und "logout".
fn session_failure(out: &str) -> String {
    out.lines()
        .rev()
        .map(without_prompt)
        .find(|l| !l.is_empty() && !l.starts_with("obdii ") && !["exit", "logout"].contains(l))
        .unwrap_or("keine Ausgabe vom OVMS")
        .to_string()
}

/// Befehl, mit dem die Loeschsitzung zuerst die Geschwindigkeit liest.
const SPEED_COMMAND: &str = "metrics list v.p.speed";
/// Metrik der Fahrzeuggeschwindigkeit (OVMS-Standardmetrik).
const SPEED_METRIC: &str = "v.p.speed";
/// Einheiten, in denen `metrics list` die Geschwindigkeit ausgibt.
const SPEED_UNITS: [&str; 3] = ["km/h", "mph", "m/s"];
/// So lange wartet die Loeschsitzung auf die Geschwindigkeit (SSH-Aufbau bis 8 s plus
/// Anmeldung); danach endet sie, ohne etwas ans Modul zu senden.
const SPEED_WAIT: Duration = Duration::from_secs(20);

/// Stillstand laut `v.p.speed`, gelesen in der Loeschsitzung selbst.
#[derive(Debug, Clone, PartialEq)]
pub enum Standstill {
    /// Geschwindigkeit 0 mit Einheit.
    Stopped,
    /// Geschwindigkeit ungleich 0, Wert samt Einheit wie ausgegeben (z.B. "12km/h").
    Moving(String),
    /// Nicht lesbar (leer, ohne Zahl oder Einheit, keine Metrikzeile, keine Sitzung); der
    /// Text ist der Rohwert oder der Grund.
    Unknown(String),
}

/// Stillstand aus dem Wert von `v.p.speed` ("0km/h"). Nur eine Zahl mit bekannter Einheit
/// zaehlt; alles andere ist nicht lesbar und damit kein Stillstand. Jeder Wert ungleich 0
/// ist Fahrt, auch ein negativer (rueckwaerts).
fn speed_standstill(val: &str) -> Standstill {
    let val = val.trim();
    let unknown = || Standstill::Unknown(val.to_string());
    let Some(num) = SPEED_UNITS
        .iter()
        .find_map(|u| val.strip_suffix(u).map(str::trim))
    else {
        return unknown();
    };
    if num.is_empty()
        || !num
            .bytes()
            .all(|c| c.is_ascii_digit() || b"+-.".contains(&c))
    {
        return unknown();
    }
    match num.parse::<f64>() {
        Ok(v) if !v.is_finite() => unknown(),
        Ok(v) if v.abs() > 0.0 => Standstill::Moving(val.to_string()),
        Ok(_) => Standstill::Stopped,
        Err(_) => unknown(),
    }
}

/// Alle vollstaendigen Zeilen von `v.p.speed` in der bisherigen Ausgabe der Loeschsitzung,
/// in ihrer Reihenfolge: je Zeile das Byte-Ende (hinter dem Zeilenende) und der Stillstand.
/// Eine Zeile ohne Zeilenende ist noch unvollstaendig und zaehlt nicht. Das Echo
/// ("metrics list v.p.speed") beginnt nicht mit dem Namen und zaehlt nicht.
fn speed_lines(out: &str) -> Vec<(usize, Standstill)> {
    let mut found = Vec::new();
    let mut pos = 0;
    while let Some(nl) = out[pos..].find('\n') {
        let end = pos + nl + 1;
        let line = without_prompt(&out[pos..end]);
        if let Some(rest) = line.strip_prefix(SPEED_METRIC) {
            if rest.is_empty() || rest.starts_with(char::is_whitespace) {
                found.push((end, speed_standstill(rest)));
            }
        }
        pos = end;
    }
    found
}

/// Was eine Sitzung als Naechstes schickt (run_staged).
#[derive(Debug)]
enum Stage {
    /// Noch nichts, weiter auf Ausgabe warten.
    Wait,
    /// Diese Zeilen schicken und danach wieder fragen; die Antwort darf hoechstens so lange
    /// dauern, sonst endet die Sitzung mit `exit`.
    More(String, Duration),
    /// Diese Zeilen schicken, danach EOF.
    Last(String),
}

/// Entscheidet waehrend einer Sitzung, was folgt: bekommt die Ausgabe bisher.
type NextStage<'a> = dyn FnMut(&str) -> Stage + 'a;

/// Ergebnis der Loeschsitzung: der gelesene Stillstand und, nur wenn beide Messungen 0
/// zeigten, je Anfrage der Entscheidung ein Ergebnis in deren Reihenfolge. Ohne Stillstand
/// ging keine Schreibanfrage ans Modul.
#[derive(Debug, Clone, PartialEq)]
pub struct Guarded {
    pub standstill: Standstill,
    pub results: Vec<OvmsResult>,
}

/// Eine obdii-Anfrage mit eigenem Text: tx, rx, Anfrage in Hex.
pub type Request = (u16, u16, String);

/// obdii-Befehlszeilen zu Anfragen (tx, rx, Anfrage in Hex).
fn obdii_lines<S: AsRef<str>>(reqs: &[(u16, u16, S)]) -> Vec<String> {
    reqs.iter()
        .map(|(tx, rx, req)| format!("obdii can1 request device {tx:x} {rx:x} {}", req.as_ref()))
        .collect()
}

/// Loeschen nur am stehenden Fahrzeug und nur, was vorher gelesen wurde, alles in EINER
/// SSH-Sitzung: Zuerst liest die Sitzung `v.p.speed`. Nur bei 0 folgen die Leseanfragen
/// `reads` (der Fehlerspeicher, wie er jetzt ist) und eine zweite Messung von `v.p.speed`.
/// Zeigt auch sie 0, bekommt `decide` die Antworten auf `reads` und liefert, was danach in
/// dieselbe Sitzung geht (Sitzungswechsel, Loeschen, Nachlesen; hoechstens `max_writes`
/// Anfragen, davon haengt die Zeitgrenze ab). Sonst endet die Sitzung mit `exit`, und
/// nichts Schreibendes erreicht ein Modul. Ergebnisse wie bei session, nur fuer die
/// Anfragen aus `decide`.
pub fn guarded_session<D>(
    cfg: &OvmsConfig,
    reads: &[(u16, u16, &str)],
    max_writes: usize,
    decide: D,
) -> Guarded
where
    D: FnOnce(&[OvmsResult]) -> Vec<Request>,
{
    let total = guarded_total(reads.len(), max_writes);
    guarded_with(
        |first: &str, next: &mut NextStage<'_>| {
            run_staged(ssh_command(cfg), first, SPEED_WAIT, total, next)
        },
        reads,
        decide,
    )
}

/// Harte Zeitgrenze der Loeschsitzung: die Wartezeit jeder Stufe (Geschwindigkeit, Lesen
/// samt zweiter Messung) plus die Zeit fuer bis zu `max_writes` Schreibanfragen. Kuerzer
/// duerfte sie nicht sein, sonst endete eine langsame Sitzung, nachdem die Loeschbefehle
/// schon raus sind.
fn guarded_total(reads: usize, max_writes: usize) -> Duration {
    SPEED_WAIT + script_timeout(reads + 1) + script_timeout(max_writes)
}

/// Kern von guarded_session mit austauschbarem Sitzungs-Runner (fuer Tests ohne SSH). Der
/// Runner schickt `first` und danach, was `next` je Stufe liefert (wartet `next` zu
/// lange, nur `exit`). Gezaehlt werden nur Messungen, auf die hin `next` waehrend der
/// Sitzung entschieden hat, nie eine spaeter gelesene Zeile.
fn guarded_with<R, D>(run: R, reads: &[(u16, u16, &str)], decide: D) -> Guarded
where
    R: FnOnce(&str, &mut NextStage<'_>) -> Result<String, String>,
    D: FnOnce(&[OvmsResult]) -> Vec<Request>,
{
    // Lesen, dann die zweite Messung. Ungueltige Anfragen (Zeilenumbruch): gar nichts.
    let read_input = input_lines(&obdii_lines(reads))
        .map(|r| format!("{r}{SPEED_COMMAND}\n"))
        .ok();
    let read_wait = script_timeout(reads.len() + 1);
    let mut decide = Some(decide);
    // Waehrend der Sitzung entschieden: erste und zweite Messung, und bei Stillstand die
    // gesendeten Anfragen samt der Stelle, ab der ihre Antworten stehen.
    let mut first: Option<Standstill> = None;
    let mut second: Option<Standstill> = None;
    let mut sent: Option<(usize, Vec<Request>)> = None;
    let out = {
        let mut next = |out: &str| -> Stage {
            let speeds = speed_lines(out);
            if first.is_none() {
                let Some((_, s)) = speeds.first() else {
                    return Stage::Wait;
                };
                first = Some(s.clone());
                return match (s, &read_input) {
                    (Standstill::Stopped, Some(r)) => Stage::More(r.clone(), read_wait),
                    _ => Stage::Last("exit\n".to_string()),
                };
            }
            let Some((end, s)) = speeds.get(1) else {
                return Stage::Wait;
            };
            second = Some(s.clone());
            if *s != Standstill::Stopped {
                return Stage::Last("exit\n".to_string());
            }
            let answers = results_from_session(&out[speeds[0].0..*end], reads);
            let writes = decide.take().map_or_else(Vec::new, |d| d(&answers));
            let input = script_stdin(&obdii_lines(&writes)).unwrap_or_else(|_| "exit\n".into());
            sent = Some((*end, writes));
            Stage::Last(input)
        };
        run(&format!("{SPEED_COMMAND}\n"), &mut next)
    };
    let failed = |standstill| Guarded {
        standstill,
        results: Vec::new(),
    };
    let why = |out: &Result<String, String>| match out {
        Ok(o) => session_failure(o),
        Err(e) => e.clone(),
    };
    match (first, second, sent) {
        (None, _, _) => failed(Standstill::Unknown(why(&out))),
        (Some(s), _, _) if s != Standstill::Stopped => failed(s),
        (_, None, _) => failed(Standstill::Unknown(format!(
            "keine zweite Messung vor dem Löschen: {}",
            why(&out)
        ))),
        (_, Some(s), _) if s != Standstill::Stopped => failed(s),
        (_, _, None) => failed(Standstill::Unknown(why(&out))),
        (_, _, Some((after, writes))) => Guarded {
            standstill: Standstill::Stopped,
            results: match out {
                Ok(o) => results_from_session(o.get(after..).unwrap_or(""), &writes_ref(&writes)),
                // Die Anfragen gingen raus, dann brach die Sitzung ab: keine gilt als
                // beantwortet.
                Err(e) => vec![OvmsResult::SshError(e); writes.len()],
            },
        },
    }
}

/// Anfragen mit geliehenem Anfragetext (fuer results_from_session).
fn writes_ref(w: &[Request]) -> Vec<(u16, u16, &str)> {
    w.iter().map(|(tx, rx, r)| (*tx, *rx, r.as_str())).collect()
}

/// Startet `cmd` (die SSH-Sitzung), schickt `first` auf stdin und ruft `next` mit der
/// Ausgabe bisher auf: `More` geht in DIESELBE Sitzung, danach wird weiter gefragt;
/// `Last` geht hinein, danach EOF. Wartet `next` laenger als die Stufe darf (`wait` fuer die
/// erste, danach die Zeit aus `More`), geht nur `exit`. Endet der Prozess vorher (z.B.
/// falsches Passwort), kehrt die Funktion sofort zurueck. Laeuft alles laenger als
/// `total`, wird die Prozessgruppe beendet und ein Fehler geliefert.
fn run_staged<F>(
    mut cmd: Command,
    first: &str,
    wait: Duration,
    total: Duration,
    mut next: F,
) -> Result<String, String>
where
    F: FnMut(&str) -> Stage,
{
    use std::io::Read;
    use std::sync::mpsc;
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    let mut child = cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("ssh nicht ausfuehrbar: {e}"))?;
    // stdout und stderr laufen in der Reihenfolge des Eintreffens in einen Kanal.
    let (tx, rx) = mpsc::channel::<Vec<u8>>();
    let pump = |pipe: Option<Box<dyn Read + Send>>, tx: mpsc::Sender<Vec<u8>>| {
        std::thread::spawn(move || {
            let Some(mut p) = pipe else { return };
            let mut buf = [0u8; 4096];
            while let Ok(n @ 1..) = p.read(&mut buf) {
                if tx.send(buf[..n].to_vec()).is_err() {
                    break;
                }
            }
        })
    };
    pump(
        child
            .stdout
            .take()
            .map(|p| Box::new(p) as Box<dyn Read + Send>),
        tx.clone(),
    );
    pump(
        child
            .stderr
            .take()
            .map(|p| Box::new(p) as Box<dyn Read + Send>),
        tx,
    );
    let mut stdin = child.stdin.take();
    // Schreibfehler (Prozess schon weg) zeigen sich an der fehlenden Antwort.
    let send = |stdin: &mut Option<std::process::ChildStdin>, text: &str| {
        if let Some(s) = stdin.as_mut() {
            let _ = s.write_all(text.as_bytes());
            let _ = s.flush();
        }
    };
    send(&mut stdin, first);
    let start = Instant::now();
    let mut stage_end = start + wait;
    let mut raw: Vec<u8> = Vec::new();
    loop {
        if stdin.is_some() {
            match next(&String::from_utf8_lossy(&raw)) {
                Stage::Wait if Instant::now() >= stage_end => {
                    send(&mut stdin, "exit\n");
                    stdin = None; // EOF
                }
                Stage::Wait => {}
                Stage::More(text, w) => {
                    send(&mut stdin, &text);
                    stage_end = Instant::now() + w;
                }
                Stage::Last(text) => {
                    send(&mut stdin, &text);
                    stdin = None; // EOF
                }
            }
        }
        if start.elapsed() >= total {
            kill_group(&mut child);
            return Err(format!(
                "Zeitüberschreitung nach {} s, OVMS antwortet nicht.",
                total.as_secs_f32().round()
            ));
        }
        match rx.recv_timeout(Duration::from_millis(20)) {
            Ok(chunk) => raw.extend(chunk),
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }
    drop(stdin);
    // Beide Ausgaben sind zu; der Prozess endet gleich. Nicht ewig warten.
    while start.elapsed() < total {
        match child.try_wait() {
            Ok(None) => std::thread::sleep(Duration::from_millis(20)),
            _ => break,
        }
    }
    if matches!(child.try_wait(), Ok(None)) {
        kill_group(&mut child);
    }
    Ok(String::from_utf8_lossy(&raw).into_owned())
}

/// Zeitangaben der Fehler eines UDS-Moduls (tx/rx) ueber `19 06 <DTC> FF`, alle in EINER
/// Sitzung als gewoehnliche obdii-Anfragen (kein CAN-Log, keine rohen Frames). Ergebnis
/// in der Reihenfolge von `dtcs`; ohne Antwort `Missing`, bei Ablehnung `Rejected`.
pub fn read_times_uds(cfg: &OvmsConfig, tx: u16, rx: u16, dtcs: &[[u8; 3]]) -> Vec<Times> {
    uds_times_with(|lines| run_ovms_script(cfg, lines), tx, rx, dtcs)
}

/// Kern von read_times_uds mit austauschbarem Sitzungs-Runner (fuer Tests ohne SSH).
fn uds_times_with<F>(run: F, tx: u16, rx: u16, dtcs: &[[u8; 3]]) -> Vec<Times>
where
    F: FnOnce(&[String]) -> Result<String, String>,
{
    let reqs: Vec<String> = dtcs
        .iter()
        .map(|d| format!("1906{:02x}{:02x}{:02x}ff", d[0], d[1], d[2]))
        .collect();
    let plan: Vec<(u16, u16, &str)> = reqs.iter().map(|r| (tx, rx, r.as_str())).collect();
    dtcs.iter()
        .zip(session_with(run, &plan))
        .map(|(d, r)| match r {
            OvmsResult::Data(b) => times::uds_times(*d, &b),
            OvmsResult::Nrc(n) => Times::Rejected(n),
            _ => Times::Missing,
        })
        .collect()
}

/// EXPERIMENTELL: Zeitangaben der Fehler eines KWP-Moduls (tx/rx) ueber den Mitschnitt
/// auf der SD-Karte (capture.rs), genau EINE Sitzung mit EINEM Mitschnitt. Fehlende
/// Antworten werden nicht automatisch nachgeholt: jeder weitere Mitschnitt waere ein
/// weiterer Zyklus aus Log-Start und -Stopp, und genau der liess das OVMS am 26.09.
/// abstuerzen; die Rueckfrage in der App deckt einen. Ergebnis in der Reihenfolge von
/// `dtcs`, generisch (das RDKS-Sensorfeld deutet der Aufrufer mit rdks::with_sensor). Bei
/// jedem Fehlschlag (kein SSH, Zuendung aus, keine SD, kein Log) `Missing`, nie Panik.
pub fn read_times_kwp(cfg: &OvmsConfig, tx: u16, rx: u16, dtcs: &[(u8, u8)]) -> KwpTimes {
    kwp_times_with(|lines| run_ovms_script(cfg, lines), tx, rx, dtcs)
}

/// Ergebnis des experimentellen Mitschnitts.
#[derive(Debug, Clone, PartialEq)]
pub struct KwpTimes {
    /// Je angefragtem Fehler, in der Reihenfolge der Anfrage.
    pub times: Vec<Times>,
    /// Nach dem Stopp schrieb noch ein Logger in die Temp-Datei (eigene Ausgabezeile des
    /// Skripts, capture::LOGGER_LEFT_MARK).
    pub logger_left_running: bool,
}

/// Kern von read_times_kwp mit austauschbarem Sitzungs-Runner (fuer Tests ohne SSH).
fn kwp_times_with<F>(mut run: F, tx: u16, rx: u16, dtcs: &[(u8, u8)]) -> KwpTimes
where
    F: FnMut(&[String]) -> Result<String, String>,
{
    if dtcs.is_empty() {
        return KwpTimes {
            times: Vec::new(),
            logger_left_running: false,
        };
    }
    let Ok(out) = run(&capture::kwp_times_script(tx, rx, dtcs, TIMES_LOG_PATH)) else {
        return KwpTimes {
            times: vec![Times::Missing; dtcs.len()],
            logger_left_running: false,
        };
    };
    KwpTimes {
        times: kwp_times_from_log(&out, rx, dtcs),
        // Nur die eigene Zeile zaehlt, nicht das Echo der Eingabe (enthaelt den Text im Code).
        logger_left_running: out.lines().any(|l| l.trim() == capture::LOGGER_LEFT_MARK),
    }
}

/// NRC "Antwort kommt noch" (requestCorrectlyReceived-ResponsePending), keine Ablehnung.
const NRC_PENDING: u8 = 0x78;

/// Zeitangaben je Fehler aus einem CRTD-Mitschnitt der Empfangs-ID. Positive Antworten
/// (`57 01 hi lo ...`) tragen den DTC selbst. Negativantworten (`7F 17 <NRC>`) nicht: Weil
/// das Skript die Anfragen streng nacheinander stellt, gehoert die i-te Antwort auf 0x17
/// zur i-ten Anfrage, aber nur, wenn genau so viele Antworten wie Anfragen da sind.
fn kwp_times_from_log(out: &str, rx: u16, dtcs: &[(u8, u8)]) -> Vec<Times> {
    let answers: Vec<Vec<u8>> = capture::reassemble_isotp(out, rx)
        .into_iter()
        .filter(|m| m.first() == Some(&0x57) || m.starts_with(&[0x7F, 0x17]))
        .collect();
    let found: Vec<(u8, u8, Times)> = answers
        .iter()
        .filter_map(|m| times::parse_kwp_env(m))
        .map(|(hi, lo, _status, t)| (hi, lo, t))
        .collect();
    let in_order = answers.len() == dtcs.len();
    dtcs.iter()
        .enumerate()
        .map(|(i, d)| {
            if let Some(t) = find_times(&found, d) {
                return t.clone();
            }
            match answers.get(i).map(Vec::as_slice) {
                Some(&[0x7F, 0x17, nrc]) if in_order && nrc != NRC_PENDING => Times::Rejected(nrc),
                _ => Times::Missing,
            }
        })
        .collect()
}

fn find_times<'a>(found: &'a [(u8, u8, Times)], d: &(u8, u8)) -> Option<&'a Times> {
    found
        .iter()
        .find(|(h, l, _)| (*h, *l) == *d)
        .map(|(_, _, t)| t)
}

/// Eingelernte Sensor-IDs des RDKS (Anfrage 2101), leer wenn nicht lesbar.
pub fn sensor_ids(cfg: &OvmsConfig, tx: u16, rx: u16) -> Vec<String> {
    sensor_ids_from(request(cfg, tx, rx, rdks::SENSOR_ID_REQUEST))
}

fn sensor_ids_from(r: OvmsResult) -> Vec<String> {
    match r {
        OvmsResult::Data(b) => rdks::parse_sensor_ids(&b),
        _ => Vec::new(),
    }
}

/// Schluessel der RDKS-Botschaft 0x2FF im RE-Werkzeug des OVMS (vom Plugin tpms451.js
/// gestartet).
const TPM_A1_KEY: &str = "can1/2ff";

/// Befehle der Reifendruck-Sitzung: letzter 0x2FF-Frame, letzter bekannter Stand des
/// Plugins (Druck, Warnung je Rad) und Zuendung.
const TYRE_COMMANDS: [&str; 4] = [
    "re list can1/2ff",
    "metrics list v.t.pressure",
    "metrics list v.t.alert",
    "metrics list v.e.on",
];

/// Zeile ohne Leerraum am Rand und ohne einen Prompt der OVMS-Konsole davor ("OVMS# ",
/// "OVMS> "): Ohne Echo der Eingabe stuende die Ausgabe direkt dahinter.
fn without_prompt(line: &str) -> &str {
    let t = line.trim();
    ["OVMS#", "OVMS>"]
        .iter()
        .find_map(|p| t.strip_prefix(p))
        .map_or(t, str::trim_start)
}

/// Letzter Frame zu `key` aus der Ausgabe von `re list`: Zeile
/// "<key> <records> <ms> <Bytes> | <ASCII>". None ohne solche Zeile.
fn re_list_frame(out: &str, key: &str) -> Option<Vec<u8>> {
    out.lines().map(without_prompt).find_map(|line| {
        // Nur der Teil vor der ASCII-Spalte; die darf selbst '|' enthalten.
        let mut tok = line.split('|').next().unwrap_or("").split_whitespace();
        if !tok.next()?.eq_ignore_ascii_case(key) {
            return None;
        }
        // Anzahl der Frames und Abstand in ms.
        for _ in 0..2 {
            tok.next()?.parse::<u64>().ok()?;
        }
        let bytes: Vec<u8> = tok
            .map_while(|t| match t.len() {
                2 => u8::from_str_radix(t, 16).ok(),
                _ => None,
            })
            .collect();
        (!bytes.is_empty()).then_some(bytes)
    })
}

/// Wert der Metrik `name` aus der Ausgabe von `metrics list` (Zeile "<name>  <Wert>"),
/// Some("") bei einer Metrik ohne Wert, None ohne Zeile. Das Echo der Eingabe
/// ("OVMS# metrics list <name>") beginnt nicht mit dem Namen und zaehlt nicht.
fn metric_value<'a>(out: &'a str, name: &str) -> Option<&'a str> {
    out.lines().map(without_prompt).find_map(|line| {
        let rest = line.strip_prefix(name)?;
        (rest.is_empty() || rest.starts_with(char::is_whitespace)).then(|| rest.trim())
    })
}

/// Genau vier durch Komma getrennte Werte, sonst None.
fn four(val: &str) -> Option<[&str; 4]> {
    let parts: Vec<&str> = val.split(',').map(str::trim).collect();
    parts.try_into().ok()
}

/// v.t.pressure ("2.725,2.775,3.05,3.225bar", auch psi oder kPa) in kPa je Rad, auf
/// 0,1 kPa gerundet wie im Plugin. Werte bis 0 und alles, was keine vier Werte mit
/// bekannter Einheit sind, zaehlen nicht.
fn pressure_metric_kpa(val: &str) -> [Option<f32>; 4] {
    const UNITS: [(&str, f64); 3] = [("bar", 100.0), ("psi", 6.89476), ("kPa", 1.0)];
    let parsed = UNITS
        .iter()
        .find_map(|(unit, factor)| Some((four(val.strip_suffix(unit)?)?, *factor)));
    let Some((parts, factor)) = parsed else {
        return [None; 4];
    };
    parts.map(|p| {
        p.parse::<f64>()
            .ok()
            .filter(|v| *v > 0.0)
            .map(|v| ((v * factor * 10.0).round() / 10.0) as f32)
    })
}

/// v.t.alert ("0,0,1,1"): Warnung je Rad, wenn der Wert ueber 0 liegt.
fn alert_metric(val: &str) -> [bool; 4] {
    four(val).map_or([false; 4], |parts| {
        parts.map(|p| p.parse::<f64>().is_ok_and(|v| v > 0.0))
    })
}

/// v.e.on ("yes" oder "no"), sonst None.
fn on_metric(val: &str) -> Option<bool> {
    match val {
        "yes" => Some(true),
        "no" => Some(false),
        _ => None,
    }
}

/// Reifendruck-Karte aus EINER SSH-Sitzung (re list und drei Metriken).
pub fn tyre_pressures(cfg: &OvmsConfig) -> rdks::TyreReport {
    tyres_with(|lines| run_ovms_script(cfg, lines))
}

/// Kern von tyre_pressures mit austauschbarem Sitzungs-Runner (fuer Tests ohne SSH).
/// Ohne Sitzung oder ohne eine einzige erwartete Zeile (z.B. falsches Passwort) ist die
/// Karte nicht verfuegbar. Unbekannte Zuendung gilt nicht als "an".
fn tyres_with<F>(run: F) -> rdks::TyreReport
where
    F: FnOnce(&[String]) -> Result<String, String>,
{
    let lines: Vec<String> = TYRE_COMMANDS.iter().map(|c| c.to_string()).collect();
    let Ok(out) = run(&lines) else {
        return rdks::TyreReport::unavailable();
    };
    let frame = re_list_frame(&out, TPM_A1_KEY);
    let pressure = metric_value(&out, "v.t.pressure");
    let alert = metric_value(&out, "v.t.alert");
    let on = metric_value(&out, "v.e.on");
    if frame.is_none() && pressure.is_none() && alert.is_none() && on.is_none() {
        return rdks::TyreReport::unavailable();
    }
    rdks::tyre_report(
        frame.as_deref(),
        on.and_then(on_metric),
        pressure.map_or([None; 4], pressure_metric_kpa),
        alert.map_or([false; 4], alert_metric),
    )
}

/// Befehle der Zellwerte-Sitzung (nur Metriken lesen, kein CAN-Senden). `metrics list`
/// filtert per Teilstring: `v.b.` liefert alle v.b.* und xse.v.b.* (Zellkapazitaeten).
/// Nie `metrics list xse` oder etwas mit `mybms`: xse.mybms.batt.vin enthaelt die FIN.
const CELL_COMMANDS: [&str; 4] = [
    "metrics list v.b.",
    "metrics list v.e.on",
    "metrics list v.c.charging",
    "metrics list m.monotonic",
];

/// Zellwerte des Hochvoltakkus aus EINER SSH-Sitzung (vier Metrik-Abfragen).
pub fn cell_values(cfg: &OvmsConfig) -> cells::CellReport {
    cells_with(|lines| run_ovms_script(cfg, lines))
}

/// Kern von cell_values mit austauschbarem Sitzungs-Runner (fuer Tests ohne SSH). Ohne
/// Sitzung oder ohne eine einzige Zellmetrik (z.B. falsches Passwort) ist die Karte nicht
/// verfuegbar. Gelesen werden nur die bekannten Metriken, die Rohausgabe bleibt hier.
fn cells_with<F>(run: F) -> cells::CellReport
where
    F: FnOnce(&[String]) -> Result<String, String>,
{
    let lines: Vec<String> = CELL_COMMANDS.iter().map(|c| c.to_string()).collect();
    let Ok(out) = run(&lines) else {
        return cells::CellReport::unavailable();
    };
    cells::cell_report(|name| metric_value(&out, name))
}

/// Befehle der Status-Sitzung fuer Dashboard und Verbindungstest: nur Metriken lesen, kein
/// CAN-Senden (auch bei schlafendem Bus kein Wecken). Je Metrik eine Zeile mit vollem
/// Namen; `metrics list` filtert per Teilstring, keiner davon passt auf die FIN-Metrik
/// xse.mybms.batt.vin. Reihenfolge wie status::STATUS_METRICS.
pub const STATUS_COMMANDS: [&str; 6] = [
    "metrics list v.b.soc",
    "metrics list xse.v.b.real.soc",
    "metrics list v.b.soh",
    "metrics list v.p.odometer",
    "metrics list v.e.on",
    "metrics list v.c.charging",
];

/// Zeitgrenze der Status-Sitzung, wie beim frueheren Verbindungstest (SSH-Aufbau bis 8 s,
/// sechs Metriken antworten sofort): ein nicht erreichbares OVMS meldet sich bald.
const STATUS_TIMEOUT: Duration = SINGLE_TIMEOUT;

/// Fahrzeugstatus aus EINER SSH-Sitzung (sechs Metrik-Abfragen, kein CAN-Senden). Liefert
/// auch den Verbindungszustand: erreichbar, oder der eingeordnete Grund.
pub fn vehicle_status(cfg: &OvmsConfig) -> status::StatusReport {
    status_with(|lines| run_script_classified(cfg, lines, STATUS_TIMEOUT).map_err(|f| f.error))
}

/// Kern von vehicle_status mit austauschbarem Sitzungs-Runner (fuer Tests ohne SSH).
/// Erreichbar ist das OVMS nur, wenn die Sitzung mindestens eine erwartete Metrikzeile
/// brachte; sonst steht der Grund aus der Ausgabe (etwa die Meldung von ssh) im Ergebnis.
/// Kein zweiter Versuch.
fn status_with<F>(run: F) -> status::StatusReport
where
    F: FnOnce(&[String]) -> Result<String, status::ConnError>,
{
    let lines: Vec<String> = STATUS_COMMANDS.iter().map(|c| c.to_string()).collect();
    let out = match run(&lines) {
        Ok(out) => out,
        Err(e) => return status::StatusReport::unreachable(e),
    };
    status::status_report(|name| metric_value(&out, name))
        .unwrap_or_else(|| status::StatusReport::unreachable(status::session_error(&out)))
}

/// Ordner der Ladeprotokolle des Plugins auf der SD-Karte des Moduls.
pub const CHARGE_DIR: &str = "/sd/usr/sternwarte/ladung/";
/// Wurzel der SD-Karte: bleibt sie leer, ist keine Karte da.
const SD_DIR: &str = "/sd/";
/// Hoechstens so viele Dateien holt eine Sitzung (`vfs cat`).
const CHARGE_MAX_CAT: usize = 5;
/// Hoechstens so viele Dateien loescht eine Sitzung (`vfs rm`); begrenzt die Zeitgrenze.
const CHARGE_MAX_RM: usize = 50;
/// Hinweise der Holen-Sitzung.
const CHARGE_EMPTY_NOTE: &str = "Auf der SD-Karte liegen keine Ladevorgänge.";
const CHARGE_NO_SD_NOTE: &str =
    "Das OVMS zeigt keine SD-Karte. Ohne SD-Karte kann das Plugin nichts aufzeichnen.";
const CHARGE_UNREADABLE_NOTE: &str = "Die Dateiliste des OVMS war nicht lesbar.";

/// Die Konsole in Abschnitte: je Prompt ("OVMS#", "OVMS>") das Echo des Befehls (bis zum
/// Zeilenende) und die Ausgabe bis zum naechsten Prompt, auch mitten in einer Zeile (eine
/// Datei ohne Zeilenende am Schluss bekommt den Prompt direkt angehaengt). Je Abschnitt:
/// Echo, Ausgabe ohne Wagenruecklauf (ein Zeilenende am Schluss bleibt, wie es ist) und ob
/// schon ein weiterer Prompt folgte. Ein Prompt ohne vollstaendiges Echo zaehlt nicht.
fn console_sections(out: &str) -> Vec<(String, String, bool)> {
    let mut marks: Vec<usize> = out
        .match_indices("OVMS#")
        .chain(out.match_indices("OVMS>"))
        .map(|(i, _)| i)
        .collect();
    marks.sort_unstable();
    let mut sections = Vec::new();
    for (k, &i) in marks.iter().enumerate() {
        let end = marks.get(k + 1).copied().unwrap_or(out.len());
        let seg = &out[i + "OVMS#".len()..end];
        let Some(nl) = seg.find('\n') else { continue };
        sections.push((
            seg[..nl].trim().to_string(),
            seg[nl + 1..].replace('\r', ""),
            k + 1 < marks.len(),
        ));
    }
    sections
}

/// Ausgabe des Befehls `cmd`: der Abschnitt hinter seinem Echo bis zum naechsten Prompt.
/// None, wenn das Echo fehlt oder noch kein Prompt folgt (die Ausgabe ist dann noch nicht
/// vollstaendig oder die Sitzung riss ab).
fn command_output(out: &str, cmd: &str) -> Option<String> {
    console_sections(out)
        .into_iter()
        .find(|(echo, _, _)| echo == cmd)
        .and_then(|(_, body, closed)| closed.then_some(body))
}

/// Groessenangabe von `vfs ls`: ganze Zahl oder Zahl mit einer Nachkommastelle und `k`/`M`.
fn valid_size_token(tok: &str) -> bool {
    let num = tok.strip_suffix(['k', 'M']).unwrap_or(tok);
    let mut parts = num.split('.');
    let (int, frac) = (parts.next().unwrap_or(""), parts.next());
    let unit = num.len() != tok.len();
    !int.is_empty()
        && int.bytes().all(|c| c.is_ascii_digit())
        && parts.next().is_none()
        && match frac {
            None => true,
            Some(f) => unit && f.len() == 1 && f.bytes().all(|c| c.is_ascii_digit()),
        }
}

/// Datum "dd-Mon-YYYY" und Uhrzeit "HH:MM" einer Zeile von `vfs ls`.
fn ls_date_time(date: &str, time: &str) -> bool {
    let (d, t) = (date.as_bytes(), time.as_bytes());
    d.len() == 11
        && d[..2].iter().all(u8::is_ascii_digit)
        && d[2] == b'-'
        && d[3..6].iter().all(u8::is_ascii_alphabetic)
        && d[6] == b'-'
        && d[7..].iter().all(u8::is_ascii_digit)
        && t.len() == 5
        && t[..2].iter().all(u8::is_ascii_digit)
        && t[2] == b':'
        && t[3..].iter().all(u8::is_ascii_digit)
}

/// Eine Zeile im Layout von `vfs ls`: Groesse (oder `[DIR]`, `[P]`, `[P][DIR]`), Datum,
/// Uhrzeit, Name, genau vier Teile. Liefert Groesse und Name, sonst None.
fn ls_entry(line: &str) -> Option<(&str, &str)> {
    let toks: Vec<&str> = line.split_whitespace().collect();
    let [size, date, time, name] = toks[..] else {
        return None;
    };
    let kind = ["[DIR]", "[P]", "[P][DIR]"].contains(&size);
    (ls_date_time(date, time) && (kind || valid_size_token(size))).then_some((size, name))
}

/// Alle nicht leeren Zeilen der Ausgabe haben das Layout von `vfs ls` (eine Fehlermeldung
/// oder Fremdes macht die Liste unlesbar).
fn ls_readable(out: &str) -> bool {
    out.lines()
        .filter(|l| !l.trim().is_empty())
        .all(|l| ls_entry(l).is_some())
}

/// Dateien aus der Ausgabe von `vfs ls`: Name und Groesse wie angezeigt ("564", "712.4k",
/// "2.1M"). Verzeichnisse, fremde Namen, Pfade, Zeilen ausserhalb des Layouts und doppelte
/// Namen fallen weg.
fn parse_vfs_ls(out: &str) -> Vec<(String, String)> {
    let mut files: Vec<(String, String)> = Vec::new();
    for (size, name) in out.lines().filter_map(ls_entry) {
        if valid_name(name) && valid_size_token(size) && !files.iter().any(|(n, _)| n == name) {
            files.push((name.to_string(), size.to_string()));
        }
    }
    files
}

/// Passt die angezeigte Groesse zur lokalen Kopie? Ganze Zahl exakt; `k`/`M` (1024er) mit
/// einer Nachkommastelle, also bis 0,05 Einheiten daneben. Alles andere passt nie.
fn size_matches(listed: &str, local_bytes: u64) -> bool {
    if !valid_size_token(listed) {
        return false;
    }
    let factor: f64 = match listed.chars().last() {
        Some('k') => 1024.0,
        Some('M') => 1024.0 * 1024.0,
        _ => return listed.parse::<u64>() == Ok(local_bytes),
    };
    let Ok(shown) = listed[..listed.len() - 1].parse::<f64>() else {
        return false;
    };
    (local_bytes as f64 / factor - shown).abs() <= 0.05 + 1e-9
}

/// Ist die gelistete Groesse sicher groesser als die lokale Kopie (ausserhalb der Rundung)?
fn listed_larger(listed: &str, local_bytes: u64) -> bool {
    if !valid_size_token(listed) || size_matches(listed, local_bytes) {
        return false;
    }
    let factor: f64 = match listed.chars().last() {
        Some('k') => 1024.0,
        Some('M') => 1024.0 * 1024.0,
        _ => return listed.parse::<u64>().is_ok_and(|n| n > local_bytes),
    };
    listed[..listed.len() - 1]
        .parse::<f64>()
        .is_ok_and(|shown| shown * factor > local_bytes as f64)
}

/// Was die Sitzung tut. `rm` nur fuer gelistete Dateien mit gueltigem Namen, deren lokale
/// Kopie da ist, zur Anzeige passt und endgueltig ist: sie hat eine E-Zeile, oder sie wurde
/// geholt, als schon eine juengere Ladedatei gelistet war (`final_copy`), und auch jetzt
/// ist eine juengere gelistet. Die juengste Datei ohne E-Zeile bleibt immer. `cat` fuer
/// fehlende und lokal noch offene Dateien, die nicht in `rm` stehen, aelteste zuerst,
/// hoechstens 5.
pub fn fetch_plan(listing: &[(String, String)], local: &[LocalFile]) -> FetchPlan {
    let mut listed: Vec<&(String, String)> = Vec::new();
    for e in listing {
        if valid_name(&e.0) && !listed.iter().any(|x| x.0 == e.0) {
            listed.push(e);
        }
    }
    listed.sort_by(|a, b| a.0.cmp(&b.0));
    let youngest = listed.last().map(|e| e.0.as_str());
    let (mut rm, mut cat, mut mismatch) = (Vec::new(), Vec::new(), Vec::new());
    for (name, size) in listed.iter().map(|e| (&e.0, &e.1)) {
        let younger_listed = youngest != Some(name.as_str());
        let Some(l) = local.iter().find(|l| &l.name == name) else {
            cat.push(name.clone());
            continue;
        };
        let final_now = l.closed || (younger_listed && l.final_copy);
        if size_matches(size, l.bytes) {
            if !final_now {
                cat.push(name.clone());
            } else if l.clean {
                rm.push(name.clone());
            }
            // Kopie mit Problemen: bleibt auf dem Modul, wird nicht jedes Mal neu geholt.
        } else if listed_larger(size, l.bytes) || !final_now {
            // Die Datei ist gewachsen oder die Kopie war nur ein Zwischenstand: neu holen
            // (die Ablage behaelt den laengeren Text).
            cat.push(name.clone());
        } else {
            mismatch.push(name.clone());
        }
    }
    let more = cat.len() > CHARGE_MAX_CAT;
    cat.truncate(CHARGE_MAX_CAT);
    rm.truncate(CHARGE_MAX_RM);
    FetchPlan {
        rm,
        cat,
        mismatch,
        more,
    }
}

/// Inhalte der `vfs cat`-Befehle zu `files`: je Datei der Abschnitt hinter ihrem Echo bis
/// zum naechsten Prompt, genau wie ausgegeben (ohne angehaengtes Zeilenende). None bei
/// Fehlermeldung des Moduls, leerem oder unvollstaendigem Abschnitt (kein Prompt dahinter)
/// oder Inhalt ohne Kopfzeile.
fn split_cat(out: &str, files: &[String]) -> Vec<(String, Option<String>)> {
    files
        .iter()
        .map(|f| {
            let body = command_output(out, &format!("vfs cat {CHARGE_DIR}{f}"))
                .filter(|b| b.starts_with("K,") || b.starts_with("L,"));
            (f.clone(), body)
        })
        .collect()
}

/// Wartezeit der zweiten Stufe: 20 s, 15 s je `vfs cat` und 2 s je `vfs rm`.
fn charge_second_wait(cats: usize, rms: usize) -> Duration {
    Duration::from_secs(20 + 15 * cats as u64 + 2 * rms as u64)
}

/// Harte Zeitgrenze der Sitzung: Wartezeit der ersten Stufe plus die der zweiten.
fn charge_total(cats: usize, rms: usize) -> Duration {
    SPEED_WAIT + charge_second_wait(cats, rms)
}

/// Ergebnis der ersten Stufe.
enum ChargeOutcome {
    /// `vfs ls /sd/` zeigt nichts.
    NoSd,
    /// Ladeordner leer oder fehlt.
    Empty,
    /// Antwort ausserhalb des Layouts oder Fehlermeldung.
    Unreadable,
    Plan(FetchPlan),
}

/// Kern von charge_fetch mit austauschbarem Sitzungs-Runner (fuer Tests ohne SSH). Erste
/// Stufe `vfs ls /sd/` und `vfs ls <CHARGE_DIR>`; erst wenn der Prompt hinter der zweiten
/// Liste da ist, folgen `vfs rm` und `vfs cat` aus fetch_plan, dann `exit` (hat die Liste
/// keinen Plan, nur `exit`). Jeder Pfad entsteht aus einem gelisteten Namen mit gueltigem
/// Muster unter CHARGE_DIR. `vfs ls` zeigt bei fehlender Karte oder fehlendem Ordner gar
/// nichts; deshalb braucht jede Meldung die Ausgabe beider Listen (ADR 0014).
fn charge_fetch_with<R>(run: R, local: &[LocalFile]) -> FetchReport
where
    R: FnOnce(&str, &mut NextStage<'_>) -> Result<String, String>,
{
    let sd_cmd = format!("vfs ls {SD_DIR}");
    let ls_cmd = format!("vfs ls {CHARGE_DIR}");
    let mut decided: Option<(Vec<String>, ChargeOutcome)> = None;
    // Letzter Befehl der zweiten Stufe: ist seine Ausgabe da, endet die Sitzung.
    let mut tail: Option<String> = None;
    let out = {
        let mut next = |out: &str| -> Stage {
            if let Some(last) = &tail {
                return match command_output(out, last) {
                    Some(_) => Stage::Last("exit\n".to_string()),
                    None => Stage::Wait,
                };
            }
            if decided.is_some() {
                return Stage::Wait;
            }
            let (Some(sd), Some(body)) =
                (command_output(out, &sd_cmd), command_output(out, &ls_cmd))
            else {
                return Stage::Wait;
            };
            let listing = parse_vfs_ls(&body);
            let names = listing.iter().map(|e| e.0.clone()).collect();
            let outcome = if sd.trim().is_empty() {
                ChargeOutcome::NoSd
            } else if !ls_readable(&body) {
                ChargeOutcome::Unreadable
            } else if listing.is_empty() {
                ChargeOutcome::Empty
            } else {
                ChargeOutcome::Plan(fetch_plan(&listing, local))
            };
            let stage = match &outcome {
                ChargeOutcome::Plan(p) if !(p.rm.is_empty() && p.cat.is_empty()) => {
                    let mut input = String::new();
                    for n in &p.rm {
                        input.push_str(&format!("vfs rm {CHARGE_DIR}{n}\n"));
                    }
                    for n in &p.cat {
                        input.push_str(&format!("vfs cat {CHARGE_DIR}{n}\n"));
                    }
                    tail = input.lines().last().map(|l| l.to_string());
                    Stage::More(input, charge_second_wait(p.cat.len(), p.rm.len()))
                }
                _ => Stage::Last("exit\n".to_string()),
            };
            decided = Some((names, outcome));
            stage
        };
        run(&format!("{sd_cmd}\n{ls_cmd}\n"), &mut next)
    };
    let mut report = FetchReport {
        available: false,
        listed: 0,
        removed: Vec::new(),
        fetched: Vec::new(),
        failed: Vec::new(),
        mismatch: Vec::new(),
        more: false,
        note: None,
    };
    let Some((names, outcome)) = decided else {
        report.note = Some(match &out {
            Ok(o) => session_failure(o),
            Err(e) => e.clone(),
        });
        return report;
    };
    report.listed = names.len();
    let out = match out {
        Ok(o) => o,
        Err(e) => {
            // Die Befehle gingen raus, dann riss die Sitzung ab: nichts gilt als erledigt.
            report.note = Some(e);
            return report;
        }
    };
    let plan = match outcome {
        ChargeOutcome::NoSd => {
            report.available = true;
            report.note = Some(CHARGE_NO_SD_NOTE.to_string());
            return report;
        }
        ChargeOutcome::Empty => {
            report.available = true;
            report.note = Some(CHARGE_EMPTY_NOTE.to_string());
            return report;
        }
        ChargeOutcome::Unreadable => {
            report.note = Some(CHARGE_UNREADABLE_NOTE.to_string());
            return report;
        }
        ChargeOutcome::Plan(p) => p,
    };
    report.available = true;
    report.more = plan.more;
    report.mismatch = plan.mismatch.clone();
    for n in &plan.rm {
        // Nur die Bestaetigung des Moduls zaehlt als geloescht.
        match command_output(&out, &format!("vfs rm {CHARGE_DIR}{n}")) {
            Some(b) if b.lines().any(|l| l.trim() == "VFS File deleted") => {
                report.removed.push(n.clone());
            }
            _ => report.failed.push(n.clone()),
        }
    }
    for (name, body) in split_cat(&out, &plan.cat) {
        match body {
            Some(text) => {
                let final_copy = text.lines().any(|l| l.starts_with("E,"))
                    || names.iter().any(|n| n.as_str() > name.as_str());
                report.fetched.push(FetchedFile {
                    name,
                    text,
                    final_copy,
                });
            }
            None => report.failed.push(name),
        }
    }
    report
}

/// Ladevorgaenge holen und aufraeumen in EINER SSH-Sitzung (siehe charge_fetch_with).
pub fn charge_fetch(cfg: &OvmsConfig, local: &[LocalFile]) -> FetchReport {
    let total = charge_total(CHARGE_MAX_CAT, CHARGE_MAX_RM);
    charge_fetch_with(
        |first: &str, next: &mut NextStage<'_>| {
            run_staged(ssh_command(cfg), first, SPEED_WAIT, total, next)
        },
        local,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::times::TimeInfo;

    #[test]
    fn run_with_timeout_returns_output() {
        let mut c = Command::new("sh");
        c.args(["-c", "echo hallo; echo fehler >&2"]);
        let out = run_with_timeout(c, None, Duration::from_secs(5)).expect("Ausgabe");
        assert!(out.contains("hallo"));
        assert!(out.contains("fehler"));
    }

    #[test]
    fn run_with_timeout_feeds_stdin() {
        let c = Command::new("cat");
        let out =
            run_with_timeout(c, Some("zeile1\nzeile2\n"), Duration::from_secs(5)).expect("Ausgabe");
        assert_eq!(out, "zeile1\nzeile2\n");
    }

    #[test]
    fn run_with_timeout_kills_hanging_process() {
        // Ein haengendes OVMS darf die App nicht endlos blockieren.
        let mut c = Command::new("sleep");
        c.arg("30");
        let t0 = Instant::now();
        let err = run_with_timeout(c, None, Duration::from_millis(300)).unwrap_err();
        assert!(err.contains("Zeitüberschreitung"), "{err}");
        assert!(t0.elapsed() < Duration::from_secs(5), "nicht abgebrochen");
    }

    #[test]
    fn run_with_timeout_reports_missing_program() {
        let c = Command::new("/nicht/vorhanden/sshpass");
        let err = run_with_timeout(c, None, Duration::from_secs(1)).unwrap_err();
        assert!(err.contains("nicht ausfuehrbar"), "{err}");
    }
    #[test]
    fn parse_data_hex() {
        match parse_ovms_output("7e7[7ef] 22f190: Response:\nff 01 23 00 08 | .. #..\n") {
            OvmsResult::Data(v) => assert_eq!(v, vec![0xFF, 0x01, 0x23, 0x00, 0x08]),
            _ => panic!("expected Data"),
        }
    }
    #[test]
    fn parse_bus_asleep_code() {
        assert!(matches!(
            parse_ovms_output("ERROR: request failed with response error code FFFFFFFE"),
            OvmsResult::BusAsleep
        ));
    }
    #[test]
    fn parse_timeout_code() {
        assert!(matches!(
            parse_ovms_output("ERROR: request failed with response error code FFFFFFFF"),
            OvmsResult::NoResponse
        ));
    }
    #[test]
    fn parse_txfailure_text() {
        assert!(matches!(
            parse_ovms_output("ERROR: transmission failure (CAN bus error)"),
            OvmsResult::BusAsleep
        ));
    }
    #[test]
    fn parse_empty_ok() {
        // Positive Antwort ohne Nutzdaten (echte RDKS-Ausgabe auf 1092, 26.09.): Kopfzeile
        // plus "-" -> Data(leer).
        match parse_ovms_output("6b8[4f8] 1092: Response:\n-\n") {
            OvmsResult::Data(v) => assert!(v.is_empty()),
            other => panic!("erwartet Data, war {other:?}"),
        }
    }
    #[test]
    fn parse_without_response_header_is_ssh_error() {
        // SSH-Fehler ohne "error"/"failed" im Text und die leere Ausgabe (sshpass bei
        // falschem Passwort) duerfen nicht als leere Antwort durchgehen: sonst meldet die
        // App "kein Fehler" bzw. "geloescht", obwohl nichts beim OVMS ankam.
        for out in [
            "ssh: connect to host ovms port 22: Connection timed out\n",
            "ssh: connect to host ovms port 22: Connection refused\n",
            "ssh: Could not resolve hostname ovms: Name or service not known\n",
            "Permission denied (password).\n",
            "Timeout, server ovms not responding.\n",
            "",
            "\n",
        ] {
            assert!(
                matches!(parse_ovms_output(out), OvmsResult::SshError(_)),
                "{out:?}"
            );
        }
    }
    #[test]
    fn parse_ignores_lines_after_hexdump() {
        // Hex-aehnliche Woerter nach dem Hexdump (z.B. SSH-Meldungen auf stderr mit
        // Hostnamen wie "ab") gehoeren nicht zur Antwort.
        let out = "6b8[4f8] 1802ff00: Response:\n00                | .\nConnection to ab closed.\n";
        match parse_ovms_output(out) {
            OvmsResult::Data(v) => assert_eq!(v, vec![0x00]),
            other => panic!("erwartet Data, war {other:?}"),
        }
    }
    #[test]
    fn parse_nrc_code() {
        // Code < 0x100 -> UDS-Negativantwort (NRC)
        assert!(matches!(
            parse_ovms_output("ERROR: request failed with response error code 22"),
            OvmsResult::Nrc(0x22)
        ));
    }
    #[test]
    fn parse_timeout_text() {
        // Klartext-Timeout ohne Code -> NoResponse
        assert!(matches!(
            parse_ovms_output("ERROR: timeout waiting for response"),
            OvmsResult::NoResponse
        ));
    }
    #[test]
    fn parse_unknown_error_is_ssherror() {
        // Fehler ohne Code, ohne bekannten Klartext -> SshError
        assert!(matches!(
            parse_ovms_output("ERROR: something weird happened"),
            OvmsResult::SshError(_)
        ));
    }
    // Zeilen im Format von `re list` ("<key> <records> <ms> <Bytes> | <ASCII>") mit echten
    // 0x2FF-Frames (doc/rdks_451.md).
    const RE_NORMAL: &str =
        "can1/2ff                  18234   1000 06 c0 04 5a 57 59 59 fe | ...ZWYY.\n";
    const RE_ONLY_HR: &str =
        "can1/2ff                    412   1000 06 c0 04 ff ff ff 81 fe | ........\n";
    const RE_FAULT: &str =
        "can1/2ff                   3310   1000 55 e0 04 66 64 ff ff fe | U..fd...\n";
    const RE_STARTUP: &str =
        "can1/2ff                      1      0 0f c0 04 ff ff ff ff ff | ........\n";
    const RE_STANDSTILL: &str =
        "can1/2ff                      2   1000 66 c0 04 ff ff ff ff fe | f.......\n";
    const M_PRESSURE: &str = "v.t.pressure                             2.725,2.775,3.05,3.225bar\n";
    const M_ALERT: &str = "v.t.alert                                0,0,1,1\n";
    const M_ON: &str = "v.e.on                                   yes\n";
    const M_OFF: &str = "v.e.on                                   no\n";

    fn bytes(hex: &str) -> Vec<u8> {
        hex.split_whitespace()
            .map(|t| u8::from_str_radix(t, 16).unwrap())
            .collect()
    }

    #[test]
    fn re_list_frame_real_lines() {
        for (line, hex) in [
            (RE_NORMAL, "06 c0 04 5a 57 59 59 fe"),
            (RE_ONLY_HR, "06 c0 04 ff ff ff 81 fe"),
            (RE_FAULT, "55 e0 04 66 64 ff ff fe"),
            (RE_STARTUP, "0f c0 04 ff ff ff ff ff"),
            (RE_STANDSTILL, "66 c0 04 ff ff ff ff fe"),
        ] {
            assert_eq!(re_list_frame(line, TPM_A1_KEY), Some(bytes(hex)), "{line}");
        }
    }
    #[test]
    fn re_list_frame_ignores_echo_header_and_other_ids() {
        // Echo der Eingabe und Kopfzeile enthalten den Schluessel bzw. Zahlen, sind aber
        // keine Datenzeile; 0x2F0 ist eine andere Botschaft.
        let out = format!(
            "OVMS# re list can1/2ff\nkey                     records     ms last\n\
             can1/2f0                     5   1000 01 02 03 04 05 06 07 08 | ........\n{RE_FAULT}"
        );
        assert_eq!(
            re_list_frame(&out, TPM_A1_KEY),
            Some(bytes("55 e0 04 66 64 ff ff fe"))
        );
        // RE-Werkzeug aus oder 0x2FF nie gesehen: kein Frame.
        assert_eq!(
            re_list_frame(
                "OVMS# re list can1/2ff\nError: RE not running\n",
                TPM_A1_KEY
            ),
            None
        );
        assert_eq!(re_list_frame("key records ms last\n", TPM_A1_KEY), None);
    }
    #[test]
    fn re_list_frame_ascii_column_may_contain_anything() {
        // Die ASCII-Spalte darf Leerzeichen, Hex-aehnliche Woerter und '|' enthalten.
        let line = "can1/2ff 7 1000 06 c0 04 20 7c 41 42 fe | ... |AB.\n";
        assert_eq!(
            re_list_frame(line, TPM_A1_KEY),
            Some(bytes("06 c0 04 20 7c 41 42 fe"))
        );
    }
    #[test]
    fn metric_value_real_lines_not_echo() {
        let out = format!(
            "OVMS# metrics list v.t.pressure\n{M_PRESSURE}OVMS# metrics list v.e.on\n{M_ON}"
        );
        assert_eq!(
            metric_value(&out, "v.t.pressure"),
            Some("2.725,2.775,3.05,3.225bar")
        );
        assert_eq!(metric_value(&out, "v.e.on"), Some("yes"));
        assert_eq!(metric_value(&out, "v.t.alert"), None);
        // Metrik ohne Wert.
        assert_eq!(
            metric_value(
                "v.t.pressure                             \n",
                "v.t.pressure"
            ),
            Some("")
        );
        // Nur der ganze Name zaehlt.
        assert_eq!(metric_value("v.e.onx  yes\n", "v.e.on"), None);
    }
    #[test]
    fn output_right_behind_the_prompt_counts() {
        // Ohne Echo stuende die Ausgabe direkt hinter dem Prompt; das Echo selbst bleibt
        // auch nach dem Abschneiden des Prompts keine Datenzeile.
        let out = format!("OVMS# {}OVMS# {M_ON}", RE_NORMAL.trim_start());
        assert_eq!(
            re_list_frame(&out, TPM_A1_KEY),
            Some(bytes("06 c0 04 5a 57 59 59 fe"))
        );
        assert_eq!(metric_value(&out, "v.e.on"), Some("yes"));
        assert_eq!(
            metric_value("OVMS> v.t.alert   0,0,1,1\n", "v.t.alert"),
            Some("0,0,1,1")
        );
        assert_eq!(metric_value("OVMS# metrics list v.e.on\n", "v.e.on"), None);
        assert_eq!(re_list_frame("OVMS# re list can1/2ff\n", TPM_A1_KEY), None);
    }
    #[test]
    fn pressure_metric_in_bar_psi_and_kpa() {
        let want = [Some(272.5), Some(277.5), Some(305.0), Some(322.5)];
        assert_eq!(pressure_metric_kpa("2.725,2.775,3.05,3.225bar"), want);
        assert_eq!(pressure_metric_kpa("39.52,40.25,44.24,46.77psi"), want);
        assert_eq!(pressure_metric_kpa("272.5,277.5,305,322.5kPa"), want);
    }
    #[test]
    fn pressure_metric_rejects_what_is_no_real_value() {
        // Werte bis 0 sind nie gesehene Raeder.
        assert_eq!(
            pressure_metric_kpa("0,2.775,-1,3.225bar"),
            [None, Some(277.5), None, Some(322.5)]
        );
        for val in [
            "",
            "2.725,2.775,3.05bar",
            "2.725,2.775,3.05,3.225",
            "a,b,c,dbar",
        ] {
            let r = pressure_metric_kpa(val);
            assert!(r.iter().take(3).all(Option::is_none), "{val:?} -> {r:?}");
        }
    }
    #[test]
    fn alert_and_on_metric() {
        assert_eq!(alert_metric("0,0,1,1"), [false, false, true, true]);
        assert_eq!(alert_metric("2,2,2,2"), [true; 4]);
        assert_eq!(alert_metric(""), [false; 4]);
        assert_eq!(alert_metric("1,1"), [false; 4]);
        assert_eq!(on_metric("yes"), Some(true));
        assert_eq!(on_metric("no"), Some(false));
        assert_eq!(on_metric(""), None);
    }

    use rdks::{RdksState, TyreSource};

    /// Reifendruck-Sitzung mit echten Zeilen: Frame, Druck, Warnung, Zuendung.
    fn tyre_session(
        re: &'static str,
        on: &'static str,
    ) -> impl FnOnce(&[String]) -> Result<String, String> {
        move |l: &[String]| Ok(session(l, &[re, M_PRESSURE, M_ALERT, on], ""))
    }

    #[test]
    fn tyres_one_session_with_frame_and_metrics() {
        let mut calls: Vec<Vec<String>> = Vec::new();
        let r = tyres_with(|l: &[String]| {
            calls.push(l.to_vec());
            Ok(session(l, &[RE_NORMAL, M_PRESSURE, M_ALERT, M_ON], ""))
        });
        assert_eq!(calls.len(), 1, "nur EINE Sitzung");
        assert_eq!(
            calls[0],
            [
                "re list can1/2ff",
                "metrics list v.t.pressure",
                "metrics list v.t.alert",
                "metrics list v.e.on"
            ]
        );
        assert!(r.available);
        assert_eq!(r.state, RdksState::Normal);
        let kpa: Vec<Option<f32>> = r.wheels.iter().map(|w| w.kpa).collect();
        assert_eq!(kpa, [Some(225.0), Some(217.5), Some(222.5), Some(222.5)]);
        assert!(r.wheels.iter().all(|w| w.source == TyreSource::Current));
        assert_eq!(r.frame.as_deref(), Some("06 c0 04 5a 57 59 59 fe"));
    }
    #[test]
    fn tyres_ignition_off_shows_last_known_from_metric() {
        let r = tyres_with(tyre_session(RE_NORMAL, M_OFF));
        assert_eq!(r.state, RdksState::IgnitionOff);
        let kpa: Vec<Option<f32>> = r.wheels.iter().map(|w| w.kpa).collect();
        assert_eq!(kpa, [Some(272.5), Some(277.5), Some(305.0), Some(322.5)]);
        assert!(r.wheels.iter().all(|w| w.source == TyreSource::LastKnown));
        // v.t.alert vom Plugin: Warnung hinten.
        let warn: Vec<bool> = r.wheels.iter().map(|w| w.warn).collect();
        assert_eq!(warn, [false, false, true, true]);
    }
    #[test]
    fn tyres_real_frames_through_the_session() {
        let r = tyres_with(tyre_session(RE_FAULT, M_ON));
        assert_eq!(r.state, RdksState::Fault);
        let src: Vec<TyreSource> = r.wheels.iter().map(|w| w.source).collect();
        use TyreSource::{Current, LastKnown};
        assert_eq!(src, [Current, Current, LastKnown, LastKnown]);
        assert_eq!(
            tyres_with(tyre_session(RE_STARTUP, M_ON)).state,
            RdksState::Startup
        );
        assert_eq!(
            tyres_with(tyre_session(RE_STANDSTILL, M_ON)).state,
            RdksState::Unavailable
        );
        let r = tyres_with(tyre_session(RE_ONLY_HR, M_ON));
        assert_eq!(r.wheels[3].source, Current);
        assert_eq!(r.wheels[0].source, LastKnown);
    }
    #[test]
    fn tyres_without_frame_or_ignition_metric() {
        // RE-Werkzeug aus: kein Frame. Leere Zuendungsmetrik gilt nicht als "an", aber
        // auch nicht als "aus": der Zuendzustand ist unbekannt.
        let r = tyres_with(|l: &[String]| {
            Ok(session(
                l,
                &["Error: RE not running\n", M_PRESSURE, M_ALERT, "v.e.on\n"],
                "",
            ))
        });
        assert!(r.available);
        assert_eq!(r.state, RdksState::IgnitionUnknown);
        assert!(r.wheels.iter().all(|w| w.source == TyreSource::LastKnown));
        // Ohne v.e.on-Zeile ebenso.
        let r =
            tyres_with(|l: &[String]| Ok(session(l, &[RE_NORMAL, M_PRESSURE, M_ALERT, ""], "")));
        assert_eq!(r.state, RdksState::IgnitionUnknown);
        assert!(r.wheels.iter().all(|w| w.source == TyreSource::LastKnown));
        // Kein Frame und kein Plugin-Wert: kein Wert, aber keine Aussage ueber die Sensoren.
        let r = tyres_with(|l: &[String]| {
            Ok(session(l, &["", "v.t.pressure\n", "v.t.alert\n", M_ON], ""))
        });
        assert_eq!(r.state, RdksState::NoFrame);
        assert!(r.wheels.iter().all(|w| w.source == TyreSource::NoValue));
    }
    #[test]
    fn tyres_ssh_failure_is_unavailable() {
        let mut n = 0;
        let r = tyres_with(|_: &[String]| {
            n += 1;
            Err("ssh nicht ausfuehrbar".to_string())
        });
        assert_eq!(n, 1, "kein zweiter Versuch");
        assert_eq!(r, rdks::TyreReport::unavailable());
        // sshpass bei falschem Passwort: Ausgabe ohne eine der erwarteten Zeilen.
        let r = tyres_with(|_: &[String]| Ok("Permission denied (password).\n".to_string()));
        assert_eq!(r, rdks::TyreReport::unavailable());
    }

    // Zellwerte des Hochvoltakkus (cells_with) mit echten Sitzungen vom 23.10.2026.
    use crate::testdata::{SESSION_CELLS_ASLEEP, SESSION_CELLS_AWAKE};

    fn cells_from(out: &str) -> cells::CellReport {
        cells_with(|_: &[String]| Ok(out.to_string()))
    }
    fn near(a: Option<f32>, b: f64) -> bool {
        a.is_some_and(|a| (f64::from(a) - b).abs() < 1e-4)
    }

    #[test]
    fn cells_one_session_with_the_four_commands() {
        let mut calls: Vec<Vec<String>> = Vec::new();
        let r = cells_with(|l: &[String]| {
            calls.push(l.to_vec());
            Ok(SESSION_CELLS_AWAKE.to_string())
        });
        assert_eq!(calls.len(), 1, "nur EINE Sitzung");
        assert_eq!(
            calls[0],
            [
                "metrics list v.b.",
                "metrics list v.e.on",
                "metrics list v.c.charging",
                "metrics list m.monotonic"
            ]
        );
        assert!(r.available);
    }
    #[test]
    fn cell_commands_never_reach_the_vin() {
        // xse.mybms.batt.vin enthaelt die FIN. Nur `metrics list` mit festem Filter, kein
        // xse ausser xse.v.b., nichts mit mybms oder vin.
        const FIN_METRIC: &str = "xse.mybms.batt.vin";
        for c in CELL_COMMANDS {
            let lower = c.to_lowercase();
            for bad in ["mybms", "vin", "batt"] {
                assert!(!lower.contains(bad), "{c}: {bad}");
            }
            if lower.contains("xse") {
                assert!(lower.contains("xse.v.b."), "{c}");
            }
            let filter = lower
                .strip_prefix("metrics list ")
                .expect("nur metrics list");
            // Ohne Filter listet das OVMS alle Metriken, mit Schalter ("-c") andere Zeilen.
            assert!(!filter.is_empty(), "{c}");
            assert!(!filter.starts_with('-'), "{c}");
            assert!(!filter.contains(char::is_whitespace), "{c}");
            // metrics list filtert per Teilstring (ovms_metrics.cpp, strstr): der Filter
            // darf auf den Namen der FIN-Metrik nicht passen.
            assert!(!FIN_METRIC.contains(filter), "{c}");
        }
    }
    #[test]
    fn cells_real_session_ignition_on() {
        // Bytes wie ueber SSH: CRLF, Echo mit "\r\r".
        let r = cells_from(SESSION_CELLS_AWAKE);
        assert!(r.available);
        assert_eq!(r.live, Some(true));
        assert_eq!(r.cells.len(), 93);
        assert_eq!(r.temps.len(), 9);
        let idx: Vec<u16> = r.cells.iter().map(|c| c.index).collect();
        assert_eq!(idx, (1..=93).collect::<Vec<u16>>());
        assert!(r.cells.iter().all(|c| {
            c.voltage.is_some()
                && c.voltage_min.is_some()
                && c.voltage_max.is_some()
                && c.dev_max.is_some()
                && c.capacity_ah.is_some()
                && c.capacity_min_ah.is_some()
        }));
        // Wert, min und max kommen aus der jeweils eigenen Liste.
        let c1 = &r.cells[0];
        assert_eq!(
            (c1.voltage, c1.voltage_min, c1.voltage_max, c1.dev_max),
            (Some(4.135), Some(3.455), Some(4.193), Some(0.0132))
        );
        assert!(near(c1.capacity_ah, 18136.0 / 360.0));
        assert!(near(c1.capacity_min_ah, 16815.0 / 360.0));
        assert_eq!(r.cells[92].voltage, Some(4.112));
        // Zelle 63: Warnstufe 1, groesste Abweichung -43 mV, schwaechste Kapazitaet.
        let c63 = &r.cells[62];
        assert_eq!(c63.index, 63);
        assert_eq!(c63.voltage, Some(4.11));
        assert_eq!(c63.dev_max, Some(-0.04313));
        assert_eq!(c63.alert, 1);
        assert!(near(c63.capacity_ah, 17806.0 / 360.0));
        assert!(near(c63.capacity_min_ah, 16179.0 / 360.0));
        let warned: Vec<u16> = r
            .cells
            .iter()
            .filter(|c| c.alert > 0)
            .map(|c| c.index)
            .collect();
        assert_eq!(warned, [63]);
        let p = &r.pack;
        assert_eq!((p.soc, p.real_soc), (Some(98.5), Some(97.1)));
        assert_eq!(p.soh, Some(95.1175));
        assert_eq!(p.hv_voltage, Some(386.8));
        assert_eq!(
            (p.voltage_avg, p.voltage_min, p.voltage_max),
            (Some(4.13031), Some(4.108), Some(4.136))
        );
        assert_eq!(
            (p.voltage_stddev, p.voltage_stddev_max),
            (Some(0.00583), Some(0.0100995))
        );
        assert_eq!(
            (p.voltage_min_cell, p.voltage_max_cell),
            (Some(62), Some(92))
        );
        assert_eq!(
            (p.temp_avg, p.temp_min, p.temp_max),
            (Some(15.67), Some(14.9688), Some(16.3906))
        );
        assert!(near(p.capacity_avg_ah, 18002.1 / 360.0));
        assert_eq!(
            (p.capacity_min_cell, p.capacity_max_cell),
            (Some(63), Some(22))
        );
        // Gelesen wird xse.v.b.p.capacity.quality (combined.quality hat hier denselben Wert).
        assert_eq!(p.capacity_quality, Some(0.750729));
        assert_eq!(p.last_meas_days, Some(0));
        assert_eq!(r.stats_since_secs, Some(2349908));
        let t1 = &r.temps[0];
        assert_eq!(
            (t1.index, t1.temp, t1.min, t1.max, t1.alert),
            (1, Some(14.9688), Some(9.40625), Some(27.4688), 0)
        );
        assert_eq!(r.temps[8].index, 9);
        assert_eq!(r.temps[8].max, Some(29.7969));
        assert!(r.temps.iter().all(|t| t.alert == 0));
    }
    #[test]
    fn cells_real_session_asleep_is_last_known_state() {
        let r = cells_from(SESSION_CELLS_ASLEEP);
        assert!(r.available);
        assert_eq!(r.live, Some(false), "Zuendung, Laden und HV: no");
        assert_eq!(r.cells.len(), 93);
        assert_eq!(r.temps.len(), 9);
        let p = &r.pack;
        assert_eq!((p.soc, p.real_soc), (Some(100.0), Some(97.8)));
        assert_eq!(p.soh, Some(86.4904));
        assert_eq!(p.hv_voltage, Some(4.5));
        assert_eq!(
            (p.voltage_min_cell, p.voltage_max_cell),
            (Some(62), Some(18))
        );
        assert_eq!(
            (p.capacity_min_cell, p.capacity_max_cell),
            (Some(63), Some(23))
        );
        assert!(near(p.capacity_avg_ah, 16805.6 / 360.0));
        assert_eq!(p.capacity_quality, Some(0.67248));
        assert_eq!(p.last_meas_days, Some(6));
        assert!(near(r.cells[62].capacity_ah, 16191.0 / 360.0));
        assert_eq!(r.cells[62].alert, 1);
        assert_eq!(r.stats_since_secs, Some(2349221));
        // Kein Zuruecksetzen zwischen beiden Sitzungen: min/max/Abweichung je Zelle gleich.
        let awake = cells_from(SESSION_CELLS_AWAKE);
        let stats = |r: &cells::CellReport| -> Vec<_> {
            r.cells
                .iter()
                .map(|c| (c.voltage_min, c.voltage_max, c.dev_max, c.alert))
                .collect()
        };
        assert_eq!(stats(&r), stats(&awake));
        assert!(awake.stats_since_secs > r.stats_since_secs);
    }
    #[test]
    fn cells_real_cell_numbers_are_one_based() {
        // Gegen die echten Listen: Zellnummer n ist der n-te Wert.
        for s in [SESSION_CELLS_AWAKE, SESSION_CELLS_ASLEEP] {
            let r = cells_from(s);
            let p = &r.pack;
            let cell = |n: Option<u16>| &r.cells[usize::from(n.expect("Zellnummer")) - 1];
            assert_eq!(cell(p.voltage_min_cell).voltage, p.voltage_min);
            assert_eq!(cell(p.voltage_max_cell).voltage, p.voltage_max);
            let caps: Vec<f32> = r.cells.iter().filter_map(|c| c.capacity_ah).collect();
            let min = caps.iter().copied().fold(f32::INFINITY, f32::min);
            let max = caps.iter().copied().fold(f32::NEG_INFINITY, f32::max);
            assert_eq!(cell(p.capacity_min_cell).capacity_ah, Some(min));
            assert_eq!(cell(p.capacity_max_cell).capacity_ah, Some(max));
            // SOH des OVMS: Kapazitaet der schwaechsten Zelle in Ah / 52 Ah.
            let soh = f64::from(min) / 52.0 * 100.0;
            assert!(near(p.soh.map(|v| v / 100.0), soh / 100.0), "{soh}");
        }
    }
    #[test]
    fn cells_fin_line_never_reaches_the_result() {
        // Erfundene FIN. Selbst wenn eine solche Zeile in der Ausgabe stuende, aendert sie
        // nichts und landet nirgends im Ergebnis.
        let fin = "xse.mybms.batt.vin                       WME0000000000000\r\n";
        let clean = cells_from(SESSION_CELLS_AWAKE);
        for before in [
            "OVMS# metrics list v.b.",
            "v.b.c.voltage ",
            "xse.v.b.real.soc",
            "OVMS# metrics list m.monotonic",
        ] {
            let pos = SESSION_CELLS_AWAKE.find(before).expect(before);
            let mut out = SESSION_CELLS_AWAKE.to_string();
            out.insert_str(pos, fin);
            let r = cells_from(&out);
            assert_eq!(r, clean, "{before}");
            let json = serde_json::to_string(&r).expect("serialisierbar");
            for bad in ["WME", "0000000000000", "mybms", "vin"] {
                assert!(!json.contains(bad), "{before}: {bad}");
            }
        }
        // Als Wert einer gelesenen Metrik ist sie keine Zahl und kein Schalter: kein Wert.
        let r = cells_from(
            "v.b.c.voltage                            WME0000000000000\n\
             v.e.on                                   WME0000000000000\n",
        );
        assert_eq!(r.cells.len(), 1);
        assert_eq!(r.cells[0].voltage, None);
        assert_eq!(r.live, None);
        assert!(!serde_json::to_string(&r).unwrap().contains("WME"));
    }
    #[test]
    fn cells_empty_metrics_after_restart() {
        // Zeilen ohne Wert (etwa nach einem Neustart des OVMS bei schlafendem Auto): das
        // OVMS hat geantwortet, kennt aber noch keine Zellwerte.
        let r = cells_with(|l: &[String]| {
            Ok(session(
                l,
                &[
                    "v.b.c.voltage\nv.b.c.voltage.alert\nv.b.c.temp\nxse.v.b.c.capacity\nv.b.soh\n",
                    M_OFF,
                    "v.c.charging\n",
                    "m.monotonic                              42Sec\n",
                ],
                "",
            ))
        });
        assert!(r.available);
        assert!(r.cells.is_empty() && r.temps.is_empty());
        assert_eq!(r.pack.soh, None);
        assert_eq!(r.live, Some(false));
        assert_eq!(r.stats_since_secs, Some(42));
    }
    #[test]
    fn cells_ssh_failure_is_unavailable() {
        let mut n = 0;
        let r = cells_with(|_: &[String]| {
            n += 1;
            Err("ssh nicht ausfuehrbar".to_string())
        });
        assert_eq!(n, 1, "kein zweiter Versuch");
        assert_eq!(r, cells::CellReport::unavailable());
        // sshpass bei falschem Passwort: Ausgabe ohne eine der erwarteten Zeilen.
        let r = cells_from("Permission denied (password).\n");
        assert_eq!(r, cells::CellReport::unavailable());
        // Nur Echo der Befehle, keine Ausgabe.
        let r = cells_with(|l: &[String]| Ok(session(l, &[], "")));
        assert_eq!(r, cells::CellReport::unavailable());
    }

    // Fahrzeugstatus (status_with) mit der echten Sitzung vom 23.10.2026 (Auto schlief).
    use crate::testdata::{ODOMETER_PLACEHOLDER, SESSION_STATUS_ASLEEP};
    use status::{ConnError, ConnErrorKind, StatusReport};

    fn status_from(out: &str) -> StatusReport {
        status_with(|_: &[String]| Ok(out.to_string()))
    }

    #[test]
    fn status_one_session_with_the_six_commands() {
        let mut calls: Vec<Vec<String>> = Vec::new();
        let r = status_with(|l: &[String]| {
            calls.push(l.to_vec());
            Ok(SESSION_STATUS_ASLEEP.to_string())
        });
        assert_eq!(calls.len(), 1, "nur EINE Sitzung");
        assert_eq!(
            calls[0],
            [
                "metrics list v.b.soc",
                "metrics list xse.v.b.real.soc",
                "metrics list v.b.soh",
                "metrics list v.p.odometer",
                "metrics list v.e.on",
                "metrics list v.c.charging"
            ]
        );
        assert!(r.reachable);
    }
    #[test]
    fn status_commands_send_nothing_on_can() {
        // Verbindungstest und Dashboard lesen nur Metriken: kein obdii (frueher 3E00 an das
        // BMS), kein re, kein vfs, kein Skript. Je Zeile genau ein `metrics list` mit dem
        // vollen Namen einer Metrik aus status.rs, der nicht auf die FIN-Metrik passt.
        const FIN_METRIC: &str = "xse.mybms.batt.vin";
        assert_eq!(STATUS_COMMANDS.len(), status::STATUS_METRICS.len());
        for (c, m) in STATUS_COMMANDS.iter().zip(status::STATUS_METRICS) {
            let lower = c.to_lowercase();
            for bad in ["obdii", "can1", "3e00", "mybms", "vin", "batt"] {
                assert!(!lower.contains(bad), "{c}: {bad}");
            }
            let filter = c.strip_prefix("metrics list ").expect("nur metrics list");
            assert_eq!(filter, m);
            assert!(!filter.is_empty(), "{c}");
            assert!(!filter.starts_with('-'), "{c}");
            assert!(!filter.contains(char::is_whitespace), "{c}");
            assert!(!FIN_METRIC.contains(filter), "{c}");
        }
        // Zeitgrenze wie beim frueheren Verbindungstest.
        assert_eq!(STATUS_TIMEOUT, SINGLE_TIMEOUT);
    }
    #[test]
    fn status_real_session_asleep() {
        // Bytes wie ueber SSH: Begruessung, CRLF, Echo mit "\r\r".
        assert_eq!(ODOMETER_PLACEHOLDER, "12345km");
        let r = status_from(SESSION_STATUS_ASLEEP);
        assert_eq!(
            r,
            StatusReport {
                reachable: true,
                error: None,
                soc: Some(100.0),
                real_soc: Some(98.3),
                soh: Some(95.1175),
                odometer_km: Some(12345.0),
                live: Some(false),
            }
        );
    }
    #[test]
    fn status_odometer_in_miles_is_converted() {
        // Benutzereinstellung Meilen: das OVMS haengt "M" an; "mi" ebenso. 1 mi = 1,609344 km.
        for (value, km) in [("7671M", 12345.3), ("1000mi", 1609.3), ("12345", 12345.0)] {
            let out = SESSION_STATUS_ASLEEP.replace(ODOMETER_PLACEHOLDER, value);
            assert_eq!(status_from(&out).odometer_km, Some(km), "{value}");
        }
        // Unbekannte Einheit: kein Wert, die Sitzung bleibt erreichbar.
        let out = SESSION_STATUS_ASLEEP.replace(ODOMETER_PLACEHOLDER, "12345ft");
        let r = status_from(&out);
        assert!(r.reachable);
        assert_eq!(r.odometer_km, None);
        assert_eq!(r.soc, Some(100.0));
    }
    #[test]
    fn status_awake_and_charging_is_live() {
        let r = status_with(|l: &[String]| {
            Ok(session(
                l,
                &[
                    "v.b.soc                                  98.5%\n",
                    "xse.v.b.real.soc                         97.1%\n",
                    "v.b.soh                                  95.1175%\n",
                    "v.p.odometer                             12345km\n",
                    "v.e.on                                   no\n",
                    "v.c.charging                             yes\n",
                ],
                "",
            ))
        });
        assert!(r.reachable);
        assert_eq!(r.live, Some(true), "Laden");
        assert_eq!((r.soc, r.real_soc), (Some(98.5), Some(97.1)));
    }
    #[test]
    fn status_empty_metrics_are_reachable_without_values() {
        // Zeilen ohne Wert (etwa nach einem Neustart des OVMS bei schlafendem Auto): das
        // OVMS hat geantwortet, kennt aber noch nichts. Kein Wert wird erfunden.
        let r = status_with(|l: &[String]| {
            Ok(session(
                l,
                &[
                    "v.b.soc\n",
                    "xse.v.b.real.soc\n",
                    "v.b.soh\n",
                    "v.p.odometer\n",
                    "v.e.on\n",
                    "v.c.charging\n",
                ],
                "",
            ))
        });
        assert_eq!(
            r,
            StatusReport {
                reachable: true,
                error: None,
                soc: None,
                real_soc: None,
                soh: None,
                odometer_km: None,
                live: None,
            }
        );
    }
    #[test]
    fn status_ssh_failures_are_classified() {
        // Ausgaben gescheiterter Sitzungen (ssh und sshpass auf stderr, keine Metrikzeile):
        // nicht erreichbar, Grund und erste Fehlerzeile. Kein zweiter Versuch.
        let name = "ssh: Could not resolve hostname ovms.local: Name or service not known";
        let dns =
            "ssh: Could not resolve hostname ovms.local: Temporary failure in name resolution";
        let auth = "Permission denied, please try again.";
        let timed_out = "ssh: connect to host ovms.local port 22: Connection timed out";
        let no_route = "ssh: connect to host ovms.local port 22: No route to host";
        let refused = "ssh: connect to host ovms.local port 22: Connection refused";
        let unreachable = "ssh: connect to host ovms.local port 22: Network is unreachable";
        let no_ssh = "SSHPASS: Failed to run command: No such file or directory";
        for (out, kind, detail) in [
            (format!("{name}\r\n"), ConnErrorKind::NameNotResolved, name),
            (format!("{dns}\r\n"), ConnErrorKind::NameNotResolved, dns),
            (
                format!("{auth}\r\n{auth}\r\n"),
                ConnErrorKind::AuthFailed,
                auth,
            ),
            (
                format!("{timed_out}\r\n"),
                ConnErrorKind::Unreachable,
                timed_out,
            ),
            (
                format!("{no_route}\r\n"),
                ConnErrorKind::Unreachable,
                no_route,
            ),
            (
                format!("{refused}\r\n"),
                ConnErrorKind::Unreachable,
                refused,
            ),
            (
                format!("{unreachable}\r\n"),
                ConnErrorKind::Unreachable,
                unreachable,
            ),
            (format!("{no_ssh}\n"), ConnErrorKind::SshMissing, no_ssh),
            (
                String::new(),
                ConnErrorKind::Other,
                "Keine Ausgabe vom OVMS.",
            ),
        ] {
            let mut n = 0;
            let r = status_with(|_: &[String]| {
                n += 1;
                Ok(out.clone())
            });
            assert_eq!(n, 1, "kein zweiter Versuch");
            assert_eq!(
                r,
                StatusReport::unreachable(ConnError::new(kind, detail)),
                "{out:?}"
            );
        }
        // Nur Begruessung und Echo, keine Metrikzeile: nicht erreichbar (keine Antwort).
        let r = status_with(|l: &[String]| Ok(session(l, &[], "")));
        assert_eq!(
            r,
            StatusReport::unreachable(ConnError::new(
                ConnErrorKind::Other,
                "Keine erwartete Antwort vom OVMS."
            ))
        );
        // Fehler des Runners (Zeitgrenze der App, sshpass fehlt) gehen unveraendert durch.
        for e in [
            ConnError::new(
                ConnErrorKind::Timeout,
                "Zeitüberschreitung nach 25 s, OVMS antwortet nicht.",
            ),
            ConnError::new(
                ConnErrorKind::SshMissing,
                "sshpass nicht ausführbar: No such file or directory (os error 2)",
            ),
        ] {
            let r = status_with(|_: &[String]| Err(e.clone()));
            assert_eq!(r, StatusReport::unreachable(e));
        }
    }
    #[test]
    fn status_fin_line_never_reaches_the_result() {
        // Erfundene FIN, wie in cells_fin_line_never_reaches_the_result.
        let fin = "xse.mybms.batt.vin                       WME0000000000000\r\n";
        let clean = status_from(SESSION_STATUS_ASLEEP);
        for before in ["OVMS# metrics list v.b.soc", "v.b.soh ", "v.c.charging "] {
            let pos = SESSION_STATUS_ASLEEP.find(before).expect(before);
            let mut out = SESSION_STATUS_ASLEEP.to_string();
            out.insert_str(pos, fin);
            let r = status_from(&out);
            assert_eq!(r, clean, "{before}");
            let json = serde_json::to_string(&r).expect("serialisierbar");
            for bad in ["WME", "0000000000000", "mybms", "vin"] {
                assert!(!json.contains(bad), "{before}: {bad}");
            }
        }
    }
    #[test]
    fn run_classified_missing_program_is_ssh_missing() {
        // sshpass nicht installiert: spawn meldet NotFound. Die bisherige Meldung fuer die
        // uebrigen Aufrufer bleibt gleich.
        let c = Command::new("/nicht/vorhanden/sshpass");
        let f = run_classified(c, None, Duration::from_secs(1)).unwrap_err();
        assert_eq!(f.error.kind, ConnErrorKind::SshMissing);
        assert!(
            f.error
                .detail
                .starts_with("/nicht/vorhanden/sshpass nicht ausführbar: "),
            "{}",
            f.error.detail
        );
        assert!(
            f.message.starts_with("ssh nicht ausfuehrbar: "),
            "{}",
            f.message
        );
    }
    #[test]
    fn run_classified_timeout_of_the_app() {
        let mut c = Command::new("sleep");
        c.arg("30");
        let t0 = Instant::now();
        let f = run_classified(c, None, Duration::from_millis(300)).unwrap_err();
        assert!(t0.elapsed() < Duration::from_secs(5), "nicht abgebrochen");
        assert_eq!(f.error.kind, ConnErrorKind::Timeout);
        assert_eq!(f.error.detail, f.message);
        assert!(
            f.message.starts_with("Zeitüberschreitung nach "),
            "{}",
            f.message
        );
    }
    #[test]
    fn run_classified_ssh_message_is_output() {
        // ssh scheitert selbst: die Meldung kommt als Ausgabe (stderr), eingeordnet wird
        // sie in status_with. Exit-Code 255 wie bei ssh.
        let mut c = Command::new("sh");
        c.args([
            "-c",
            "echo 'ssh: Could not resolve hostname ovms.local: Name or service not known' >&2; exit 255",
        ]);
        let out = run_classified(c, None, Duration::from_secs(5)).expect("Ausgabe");
        let r = status_from(&out);
        assert_eq!(
            r.error.map(|e| e.kind),
            Some(ConnErrorKind::NameNotResolved)
        );
    }
    #[test]
    fn run_classified_closed_stdin_keeps_the_ssh_reason() {
        // ssh gibt auf und schliesst stdin, bevor die Befehle drin sind: Schreiben scheitert
        // (Broken pipe), der Grund steht in seiner Ausgabe. Mehr als ein Pipe-Puffer, damit
        // das Schreiben sicher auf das geschlossene Ende trifft.
        let mut c = Command::new("sh");
        c.args([
            "-c",
            "exec 0<&-; echo 'ssh: Could not resolve hostname ovms.local: Temporary failure in name resolution' >&2; exit 255",
        ]);
        let input = "metrics list v.b.soc\n".repeat(20_000);
        let f = run_classified(c, Some(&input), Duration::from_secs(5)).unwrap_err();
        assert!(
            f.message.starts_with("Befehle nicht uebertragen: "),
            "{}",
            f.message
        );
        assert_eq!(
            f.error,
            ConnError::new(
                ConnErrorKind::NameNotResolved,
                "ssh: Could not resolve hostname ovms.local: Temporary failure in name resolution"
            )
        );
    }
    #[test]
    fn parse_real_hexdump_with_records() {
        // Reales obdii-Format (Live-Test): Kopfzeile, dann Hex + ASCII-Spalte. SAM 0x79 + 2 Records.
        let out = "7e7[7ef] 1902ff: Response:\n79 1d 78 00 40 1a 21 73 40 | y.x.@.!s@\n";
        match parse_ovms_output(out) {
            OvmsResult::Data(v) => {
                assert_eq!(
                    v,
                    vec![0x79, 0x1d, 0x78, 0x00, 0x40, 0x1a, 0x21, 0x73, 0x40]
                )
            }
            other => panic!("erwartet Data, war {other:?}"),
        }
    }
    #[test]
    fn parse_real_hexdump_sam_only() {
        // Bestaetigt-Read ohne Treffer (190208): nur SAM, ASCII-Spalte.
        let out = "7e5[7ed] 190208: Response:\nff                | .\n";
        match parse_ovms_output(out) {
            OvmsResult::Data(v) => assert_eq!(v, vec![0xFF]),
            other => panic!("erwartet Data, war {other:?}"),
        }
    }
    #[test]
    fn parse_real_hexdump_multiline() {
        // Mehrere Datenzeilen werden zusammengefuegt.
        let out = "7e7[7ef] 1902ff: Response:\n79 1d 78 00 40 | y.x.@\n1a 21 73 40 | .!s@\n";
        match parse_ovms_output(out) {
            OvmsResult::Data(v) => {
                assert_eq!(
                    v,
                    vec![0x79, 0x1d, 0x78, 0x00, 0x40, 0x1a, 0x21, 0x73, 0x40]
                )
            }
            other => panic!("erwartet Data, war {other:?}"),
        }
    }
    #[test]
    fn parse_real_rdks_clear_and_timeout() {
        // Echte RDKS-Ausgaben vom 26.09.: Loeschen (14FF00) = Data, Zuendung aus = Timeout.
        match parse_ovms_output(
            "6b8[4f8] 14ff00: Response:\nff 00                                           | ..\n",
        ) {
            OvmsResult::Data(v) => assert_eq!(v, vec![0xFF, 0x00]),
            other => panic!("erwartet Data, war {other:?}"),
        }
        assert!(matches!(
            parse_ovms_output("6b8[4f8] 3e01: ERROR: timeout waiting for poller/response"),
            OvmsResult::NoResponse
        ));
    }
    #[test]
    fn sensor_ids_real_2101() {
        // Echte Antwort auf 2101 (26.09.), ASCII-Spalte mit Backslashes.
        let out = "6b8[4f8] 2101: Response:\n00 5c b3 8e 00 5c c7 91 00 5c d2 a4 00 5c e8 9b | .\\...\\...\\...\\..\n";
        assert_eq!(
            sensor_ids_from(parse_ovms_output(out)),
            ["05CB38E", "05CC791", "05CD2A4", "05CE89B"]
        );
        // Zuendung aus: keine IDs, keine Panik.
        let off = "6b8[4f8] 2101: ERROR: timeout waiting for poller/response";
        assert!(sensor_ids_from(parse_ovms_output(off)).is_empty());
    }
    fn args_of(c: &Command) -> Vec<String> {
        c.get_args()
            .map(|a| a.to_string_lossy().into_owned())
            .collect()
    }
    #[test]
    fn ssh_command_keeps_password_out_of_command_line() {
        // Die Kommandozeile ist fuer alle lokalen Nutzer lesbar (ps, /proc/<pid>/cmdline),
        // die Umgebung nur fuer den eigenen: Passwort per sshpass -e und SSHPASS.
        let cfg = OvmsConfig {
            host: "ovms".into(),
            password: "nur-ein-test-7".into(),
        };
        let c = ssh_command(&cfg);
        let args = args_of(&c);
        assert_eq!(c.get_program(), "sshpass");
        assert!(
            !args.iter().any(|a| a.contains("nur-ein-test-7")),
            "Passwort in der Kommandozeile: {args:?}"
        );
        assert_eq!(args.first().map(String::as_str), Some("-e"));
        assert!(c
            .get_envs()
            .any(|(k, v)| k == "SSHPASS" && v == Some(std::ffi::OsStr::new("nur-ein-test-7"))));
        assert_eq!(args.last().map(String::as_str), Some("ovms@ovms"));
    }
    #[test]
    fn ssh_command_gives_up_on_dead_ovms() {
        // Stuerzt das OVMS mitten in der Sitzung ab, soll ssh nach wenigen unbeantworteten
        // Keepalives aufgeben statt bis zum TCP-Keepalive (Stunden) zu haengen.
        let args = args_of(&ssh_command(&OvmsConfig {
            host: "ovms".into(),
            password: String::new(),
        }));
        for opt in [
            "ServerAliveInterval=5",
            "ServerAliveCountMax=3",
            "ConnectTimeout=8",
        ] {
            assert!(
                args.windows(2).any(|w| w[0] == "-o" && w[1] == opt),
                "{opt} fehlt: {args:?}"
            );
        }
    }
    #[test]
    fn script_stdin_one_line_per_command_then_exit() {
        let lines = vec!["can log stop".to_string(), "vfs cat /sd/x".to_string()];
        assert_eq!(
            script_stdin(&lines).unwrap(),
            "can log stop\nvfs cat /sd/x\nexit\n"
        );
    }
    #[test]
    fn script_stdin_rejects_embedded_newline() {
        // Ein Zeilenumbruch im Befehl wuerde einen weiteren Befehl einschleusen.
        assert!(script_stdin(&["vfs cat /sd/x\nreboot".to_string()]).is_err());
        assert!(script_stdin(&["vfs cat /sd/x\rreboot".to_string()]).is_err());
    }

    fn stored(t: &Times) -> &TimeInfo {
        match t {
            Times::Stored(i) => i,
            other => panic!("erwartet Stored, war {other:?}"),
        }
    }

    /// Ausgabe einer Mehrbefehls-Sitzung wie von der OVMS-Konsole: jede Eingabezeile als
    /// Echo hinter dem Prompt, danach ihre Ausgabe (answers, fehlende = keine Ausgabe),
    /// zum Schluss `tail` (z.B. der ausgegebene Mitschnitt).
    fn session(lines: &[String], answers: &[&str], tail: &str) -> String {
        let mut o = String::new();
        for (i, l) in lines.iter().enumerate() {
            o.push_str(&format!("OVMS# {l}\n"));
            o.push_str(answers.get(i).copied().unwrap_or(""));
        }
        o.push_str(tail);
        o.push_str("OVMS# exit\n");
        o
    }

    #[test]
    fn script_timeout_grows_with_lines() {
        // Ein stilles Modul kostet je obdii-Anfrage bis 3 s, dazu bis 8 s SSH-Aufbau: auch
        // viele Fehler duerfen die Sitzung nicht vorzeitig abbrechen.
        assert_eq!(script_timeout(1), SCRIPT_TIMEOUT);
        assert!(script_timeout(30) >= Duration::from_secs(8 + 3 * 30));
        assert!(script_timeout(40) > script_timeout(30));
    }

    // UDS: echte Antworten auf 1906<DTC>FF vom 26.09. (NLG6, CSHV). Die KOM-Antwort ist
    // fuer den Test auf die NLG6-Adressen umgeschrieben (zweiter Fehler am selben Modul).
    const NLG6_P0D28: &str = "61a[483] 19060d28fbff: Response:\n0d 28 fb 28 01 01 13 a3 13 a3 09 28 02 02 04 6b | .(.(.......(...k\n01 03 03 ff 70 4a 00 00 00 00 00 00 00 00 0f 4f | ....pJ.........O\n09 7c 0a 08 09 6d ff 03 03 04 6b 01 03 03 ff 6f | .|...m....k....o\n4a 00 00 00 00 00 00 00 00 0f 4e 09 86 0a 00 09 | J.........N.....\n63 ff 00 01 1f 01 80 00 00 00 00 01 86 3b b9 d4 | c............;..\nb9 27 54 26 19 10 33 00 00 c0                   | .'T&..3...      \n";
    const NLG6_U0100: &str = "61a[483] 1906c10000ff: Response:\nc1 00 00 28 01 00 13 a7 13 a7 01 09             | ...(........    \n";
    const CSHV_B1F67: &str = "62d[62f] 19069f6716ff: Response:\n9f 67 16 08 01 ff ff ff ff                      | .g.......       \n";

    #[test]
    fn uds_times_all_faults_in_one_session_without_can_log() {
        let mut calls: Vec<Vec<String>> = Vec::new();
        let r = uds_times_with(
            |l: &[String]| {
                calls.push(l.to_vec());
                Ok(session(l, &[NLG6_P0D28, NLG6_U0100], ""))
            },
            0x61A,
            0x483,
            &[[0x0D, 0x28, 0xFB], [0xC1, 0x00, 0x00]],
        );
        assert_eq!(calls.len(), 1, "nur EINE Sitzung");
        // Nur Poller-Anfragen: kein CAN-Log, keine rohen Frames, kein Skript.
        assert_eq!(
            calls[0],
            [
                "obdii can1 request device 61a 483 19060d28fbff",
                "obdii can1 request device 61a 483 1906c10000ff"
            ]
        );
        assert_eq!(r.len(), 2);
        let (a, b) = (stored(&r[0]), stored(&r[1]));
        assert_eq!(
            (a.first_km, a.last_km, a.count, a.cycles_since_last),
            (80432, 80432, 9, 40)
        );
        assert!(a.more_raw.starts_with("02 02 04 6B"));
        assert_eq!(
            (b.first_km, b.last_km, b.count, b.cycles_since_last),
            (80496, 80496, 1, 9)
        );
    }
    #[test]
    fn uds_times_not_stored_missing_and_rejected() {
        // Echte CSHV-Antwort (nur FF), dazu ein Fehler ohne Antwort (Timeout) und einer,
        // den das Steuergeraet ablehnt (NRC 0x31). Die Antworten kommen hier in anderer
        // Reihenfolge als die Anfragen: zugeordnet wird ueber den Anfragetext.
        let answers = [
            "62d[62f] 1906c15500ff: ERROR: request failed with response error code 31\n",
            "62d[62f] 1906c15400ff: ERROR: timeout waiting for poller/response\n",
            CSHV_B1F67,
        ];
        let r = uds_times_with(
            |l: &[String]| Ok(session(l, &answers, "")),
            0x62D,
            0x62F,
            &[[0x9F, 0x67, 0x16], [0xC1, 0x54, 0x00], [0xC1, 0x55, 0x00]],
        );
        assert_eq!(r, [Times::NotStored, Times::Missing, Times::Rejected(0x31)]);
    }
    #[test]
    fn uds_times_ssh_error_marks_all_missing() {
        let mut n = 0;
        let r = uds_times_with(
            |_: &[String]| {
                n += 1;
                Err("ssh nicht ausfuehrbar".to_string())
            },
            0x61A,
            0x483,
            &[[0x0D, 0x28, 0xFB], [0xC1, 0x00, 0x00]],
        );
        assert_eq!(r, [Times::Missing, Times::Missing]);
        assert_eq!(n, 1, "kein zweiter Versuch");
    }
    #[test]
    fn uds_times_no_dtcs_no_session() {
        let mut n = 0;
        let r = uds_times_with(
            |_: &[String]| {
                n += 1;
                Ok(String::new())
            },
            0x61A,
            0x483,
            &[],
        );
        assert!(r.is_empty());
        assert_eq!(n, 0);
    }

    // KWP: Auszuege aus dem echten RDKS-Mitschnitt vom 26.09. (Kopf + vollstaendige Folgen).
    const CRTD_HEAD: &str = "1790411954.358326 CXX OVMS CRTD\n1790411954.358326 CVR 3.1\n";
    const CRTD_A279: &str = "\
1790411962.569066 1T11 6B8 03 17 a2 79
1790411962.571072 1R11 4F8 10 10 57 01 a2 79 20 01
1790411962.575935 1T11 6B8 30 00 00
1790411962.579484 1R11 4F8 21 13 53 13 a2 10 0d ff
1790411962.591277 1R11 4F8 22 ff ff ff 0f 06 04 46
";
    const CRTD_D164: &str = "\
1790412021.590349 1T11 6B8 03 17 d1 64
1790412021.598816 1R11 4F8 10 10 57 01 d1 64 20 00
1790412021.601007 1T11 6B8 30 00 00
1790412021.608797 1R11 4F8 21 13 5e 13 a3 13 0a 00
1790412021.618474 1R11 4F8 22 5c e8 9b 0f 06 04 46
";
    // D164 nur mit First Frame (Flusskontrolle zu frueh).
    const CRTD_D164_FF_ONLY: &str = "\
1790412021.590349 1T11 6B8 03 17 d1 64
1790412021.598816 1R11 4F8 10 10 57 01 d1 64 20 00
";
    const A279: (u8, u8) = (0xA2, 0x79);
    const D164: (u8, u8) = (0xD1, 0x64);
    const D131: (u8, u8) = (0xD1, 0x31);

    #[test]
    fn kwp_times_one_session_in_requested_order() {
        let mut calls: Vec<Vec<String>> = Vec::new();
        let crtd = format!("{CRTD_HEAD}{CRTD_D164}{CRTD_A279}");
        let r = kwp_times_with(
            |l: &[String]| {
                calls.push(l.to_vec());
                Ok(session(l, &[], &crtd))
            },
            0x6B8,
            0x4F8,
            &[A279, D164],
        );
        assert_eq!(calls.len(), 1, "nur EINE Sitzung");
        let run = calls[0].last().expect("Ausfuehrung");
        assert!(run.contains("request device 6b8 4f8 1802ff00"), "{run}");
        // Reihenfolge wie angefragt, nicht wie im Mitschnitt.
        assert_eq!(r.times.len(), 2);
        assert_eq!(stored(&r.times[0]).last_km, 80416);
        // Generisch: das Sensorfeld bleibt roh (RDKS-Deutung macht der Aufrufer).
        assert_eq!(stored(&r.times[1]).extra_raw, "005CE89B");
        assert_eq!(stored(&r.times[1]).sensor_id, None);
        assert!(!r.logger_left_running);
    }
    #[test]
    fn kwp_times_missing_is_not_fetched_in_a_second_capture() {
        // Jeder Mitschnitt ist ein Zyklus aus Log-Start und -Stopp, und genau der hat das
        // OVMS am 26.09. abstuerzen lassen. Die Rueckfrage deckt EINEN Mitschnitt: fehlt
        // eine Antwort (hier D164 nur mit First Frame), bleibt sie fehlend.
        let mut calls: Vec<Vec<String>> = Vec::new();
        let crtd = format!("{CRTD_HEAD}{CRTD_A279}{CRTD_D164_FF_ONLY}");
        let r = kwp_times_with(
            |l: &[String]| {
                calls.push(l.to_vec());
                Ok(session(l, &[], &crtd))
            },
            0x6B8,
            0x4F8,
            &[A279, D164, D131],
        );
        assert_eq!(calls.len(), 1, "kein zweiter Mitschnitt");
        assert_eq!(stored(&r.times[0]).count, 16);
        assert_eq!(r.times[1..], [Times::Missing, Times::Missing]);
    }
    #[test]
    fn kwp_times_negative_answers_in_order_are_rejected() {
        // Die Anfragen laufen streng nacheinander: Kommen genau so viele Antworten auf
        // 0x17 wie Anfragen, gehoert eine Negativantwort 7F 17 <NRC> zu ihrer Anfrage.
        let neg = "1.0 1T11 6B8 03 17 d1 64\n1.1 1R11 4F8 03 7f 17 12 00 00 00 00\n";
        let crtd = format!("{CRTD_HEAD}{CRTD_A279}{neg}");
        let r = kwp_times_with(
            |l: &[String]| Ok(session(l, &[], &crtd)),
            0x6B8,
            0x4F8,
            &[A279, D164],
        );
        assert_eq!(stored(&r.times[0]).count, 16);
        assert_eq!(r.times[1], Times::Rejected(0x12));
        // Alle abgelehnt.
        let crtd = format!("{CRTD_HEAD}{neg}{neg}");
        let r = kwp_times_with(
            |l: &[String]| Ok(session(l, &[], &crtd)),
            0x6B8,
            0x4F8,
            &[A279, D164],
        );
        assert_eq!(r.times, [Times::Rejected(0x12), Times::Rejected(0x12)]);
    }
    #[test]
    fn kwp_times_negative_answer_without_clear_order_stays_missing() {
        // Eine Antwort fehlt ganz: welche Anfrage abgelehnt wurde, ist offen.
        let neg = "1.1 1R11 4F8 03 7f 17 12 00 00 00 00\n";
        let crtd = format!("{CRTD_HEAD}{neg}");
        let r = kwp_times_with(
            |l: &[String]| Ok(session(l, &[], &crtd)),
            0x6B8,
            0x4F8,
            &[A279, D164],
        );
        assert_eq!(r.times, [Times::Missing, Times::Missing]);
        // "Antwort kommt noch" (NRC 0x78) ist keine Ablehnung.
        let pending = "1.1 1R11 4F8 03 7f 17 78 00 00 00 00\n";
        let crtd = format!("{CRTD_HEAD}{pending}");
        let r = kwp_times_with(
            |l: &[String]| Ok(session(l, &[], &crtd)),
            0x6B8,
            0x4F8,
            &[D164],
        );
        assert_eq!(r.times, [Times::Missing]);
    }
    #[test]
    fn kwp_times_reports_logger_left_running() {
        // Eigene Ausgabezeile des Skripts; das Echo der Eingabezeile (enthaelt denselben
        // Text im Code) zaehlt nicht.
        let tail = format!("{CRTD_HEAD}{CRTD_A279}\n{}\n", capture::LOGGER_LEFT_MARK);
        let r = kwp_times_with(
            |l: &[String]| Ok(session(l, &[], &tail)),
            0x6B8,
            0x4F8,
            &[A279],
        );
        assert!(r.logger_left_running);
        assert_eq!(stored(&r.times[0]).count, 16);
        let plain = format!("{CRTD_HEAD}{CRTD_A279}");
        let r = kwp_times_with(
            |l: &[String]| Ok(session(l, &[], &plain)),
            0x6B8,
            0x4F8,
            &[A279],
        );
        assert!(!r.logger_left_running);
    }
    #[test]
    fn kwp_times_klima_twelve_byte_answer() {
        // Die echte Klima-Antwort auf 17 90 88 (12 Byte, ohne Sensorfeld), hier als
        // Mitschnitt mit First Frame und einem Consecutive Frame (Fuellbyte 00) notiert.
        let crtd = format!(
            "{CRTD_HEAD}1.0 1T11 7A2 03 17 90 88\n1.1 1R11 7A3 10 0c 57 01 90 88 20 01\n\
             1.2 1T11 7A2 30 00 00\n1.3 1R11 7A3 21 13 9e 13 a6 02 17 00\n"
        );
        let r = kwp_times_with(
            |l: &[String]| Ok(session(l, &[], &crtd)),
            0x7A2,
            0x7A3,
            &[(0x90, 0x88)],
        );
        let t = stored(&r.times[0]);
        assert_eq!(
            (t.first_km, t.last_km, t.count, t.cycles_since_last),
            (80352, 80480, 2, 23)
        );
        assert_eq!(t.extra_raw, "");
    }
    #[test]
    fn kwp_times_ignition_off_gives_missing() {
        // Zuendung aus: die Pruefanfrage laeuft in den Timeout, das Skript startet keinen
        // Mitschnitt und gibt nichts aus.
        let mut n = 0;
        let r = kwp_times_with(
            |l: &[String]| {
                n += 1;
                Ok(session(l, &[], ""))
            },
            0x6B8,
            0x4F8,
            &[A279],
        );
        assert_eq!(r.times, [Times::Missing]);
        assert_eq!(n, 1);
    }
    #[test]
    fn kwp_times_ssh_error_gives_missing() {
        let mut n = 0;
        let r = kwp_times_with(
            |_: &[String]| {
                n += 1;
                Err("ssh nicht ausfuehrbar".to_string())
            },
            0x6B8,
            0x4F8,
            &[A279, D164],
        );
        assert_eq!(r.times, [Times::Missing, Times::Missing]);
        assert_eq!(n, 1);
    }
    #[test]
    fn kwp_times_without_sd_card_gives_missing() {
        // Keine SD-Karte: Log startet nicht, vfs cat findet nichts.
        let mut n = 0;
        let r = kwp_times_with(
            |l: &[String]| {
                n += 1;
                Ok(session(l, &[], "Error: VFS file cannot be opened\n"))
            },
            0x6B8,
            0x4F8,
            &[A279, D164],
        );
        assert_eq!(r.times, [Times::Missing, Times::Missing]);
        assert_eq!(n, 1);
    }
    #[test]
    fn kwp_times_no_dtcs_no_session() {
        let mut n = 0;
        let r = kwp_times_with(
            |_: &[String]| {
                n += 1;
                Ok(String::new())
            },
            0x6B8,
            0x4F8,
            &[],
        );
        assert!(r.times.is_empty());
        assert_eq!(n, 0, "ohne Fehler keine Skript-Sitzung");
    }
    #[test]
    fn parse_real_hexdump_then_decode() {
        // End-to-End mit echten BMS-Bytes: Hexdump -> Bytes -> DTC-Dekodierung.
        use crate::dtc::parse_dtc_response;
        let out = "7e7[7ef] 1902ff: Response:\n79 1d 78 00 40 0c 46 00 50 | y.x.@.F.P\n";
        if let OvmsResult::Data(v) = parse_ovms_output(out) {
            let dtcs = parse_dtc_response(&v);
            assert_eq!(dtcs.len(), 2);
            assert_eq!(dtcs[0].display, "P1D78-00");
            assert_eq!(dtcs[1].display, "P0C46-00");
        } else {
            panic!("erwartet Data");
        }
    }

    // Mehrbefehls-Sitzungen mit echten Ausgaben vom 26.09. (testdata.rs).
    use crate::testdata::{
        SESSION_CLEAR, SESSION_EXTENDED, SESSION_PROBE, SESSION_READ, SESSION_SCAN,
    };
    use OvmsResult::{NoResponse, Nrc, SshError};

    fn data(hex: &str) -> OvmsResult {
        OvmsResult::Data(bytes(hex))
    }

    fn data_len(r: &OvmsResult) -> usize {
        match r {
            OvmsResult::Data(b) => b.len(),
            other => panic!("erwartet Data, war {other:?}"),
        }
    }

    #[test]
    fn session_same_request_at_several_modules_by_tx_and_rx() {
        // Sechs Module bekamen in derselben Sitzung dieselbe Anfrage 1902FF: zugeordnet
        // wird ueber tx und rx der Kopfzeile, nicht ueber die Anfrage allein. Hier in
        // anderer Reihenfolge gefragt als gesendet.
        let reqs = [
            (0x62D, 0x62F, "1902FF"),
            (0x75A, 0x4AB, "1902FF"),
            (0x7E6, 0x7EE, "1902FF"),
            (0x7E7, 0x7EF, "1902FF"),
        ];
        let r = results_from_session(SESSION_READ, &reqs);
        assert_eq!(r.len(), 4);
        assert_eq!(r[0], data("09 9f 67 16 08"));
        assert_eq!(
            r[1],
            data("39 13 b4 00 10 95 9f 00 10 95 a1 00 10 c1 00 00 28 c1 9b 00 10")
        );
        assert_eq!(r[2], data("ff"));
        // BMS: fuenf volle Zeilen und eine mit 5 Byte.
        assert_eq!(data_len(&r[3]), 85);
    }
    #[test]
    fn session_real_read_kwp_wake_and_fault_lists() {
        // "Response:" mit "-" ist eine leere positive Antwort (1081 -> 50 81).
        let reqs = [
            (0x782, 0x783, "1081"),
            (0x782, 0x783, "1802FF00"),
            (0x7A2, 0x7A3, "1081"),
            (0x7A2, 0x7A3, "1802FF00"),
            (0x6B8, 0x4F8, "1081"),
            (0x6B8, 0x4F8, "1802FF00"),
        ];
        assert_eq!(
            results_from_session(SESSION_READ, &reqs),
            [
                data(""),
                data("00"),
                data(""),
                data("02 90 88 20 90 84 20"),
                data(""),
                data("00")
            ]
        );
    }
    #[test]
    fn session_error_lines_are_assigned_by_header_too() {
        // Je Modul zwei Anfragen: 19 04 abgelehnt (NRC 0x12), 19 06 mit Daten.
        let reqs = [
            (0x61A, 0x483, "19060D28FBFF"),
            (0x61A, 0x483, "19040D28FBFF"),
            (0x75A, 0x4AB, "1906C10000FF"),
            (0x62D, 0x62F, "19069F6716FF"),
            (0x62D, 0x62F, "19049F6716FF"),
            (0x61A, 0x483, "190302"),
        ];
        let r = results_from_session(SESSION_EXTENDED, &reqs);
        assert_eq!(data_len(&r[0]), 90);
        assert_eq!(r[1], Nrc(0x12));
        assert_eq!(r[2], data("c1 00 00 28 01 00 13 a7 13 a7 01 09"));
        assert_eq!(r[3], data("9f 67 16 08 01 ff ff ff ff"));
        assert_eq!(r[4], Nrc(0x12));
        assert_eq!(r[5], Nrc(0x12));
    }
    #[test]
    fn session_probe_excerpt_nrcs_timeouts_and_bare_response() {
        // Im gefilterten Auszug folgt auf "1081: Response:" direkt die naechste Kopfzeile:
        // leere Antwort, nicht die Bytes eines anderen Moduls.
        let reqs = [
            (0x7A0, 0x7A1, "3E00"),
            (0x7A0, 0x7A1, "1081"),
            (0x7A0, 0x7A1, "190208"),
            (0x7A0, 0x7A1, "1802FF00"),
            (0x784, 0x785, "190208"),
            (0x796, 0x797, "1802FF00"),
            (0x769, 0x601, "1802FF00"),
        ];
        assert_eq!(
            results_from_session(SESSION_PROBE, &reqs),
            [
                Nrc(0x12),
                data(""),
                Nrc(0x80),
                data("01 97 20 20"),
                Nrc(0x11),
                data("02 55 02 30 55 11 30"),
                NoResponse
            ]
        );
    }
    #[test]
    fn session_with_banner_and_prompt_before_the_echo() {
        // Kurze Sendeadresse (0x1C) steht in der Kopfzeile ohne fuehrende Null: "1c[7ff]".
        let reqs = [
            (0x7A0, 0x7A1, "1081"),
            (0x769, 0x601, "3E00"),
            (0x1C, 0x7FF, "3E00"),
        ];
        assert_eq!(
            results_from_session(SESSION_SCAN, &reqs),
            [data(""), NoResponse, NoResponse]
        );
    }
    #[test]
    fn session_real_clear_sequence() {
        let reqs = [
            (0x61A, 0x483, "14FFFFFF"),
            (0x61A, 0x483, "190208"),
            (0x7A2, 0x7A3, "1092"),
            (0x7A2, 0x7A3, "14FF00"),
            (0x7A2, 0x7A3, "1081"),
            (0x7A2, 0x7A3, "1802FF00"),
        ];
        assert_eq!(
            results_from_session(SESSION_CLEAR, &reqs),
            [
                data(""),
                data("7b"),
                data(""),
                data("ff 00"),
                data(""),
                data("00")
            ]
        );
    }
    #[test]
    fn session_same_request_twice_gets_its_answers_in_order() {
        let out =
            "6b8[4f8] 1802ff00: Response:\n04 a2 79 20 d1 31 20 d1 65 20 d1 64 20 | ..y .1 .e .d\n\
                   6b8[4f8] 1802ff00: Response:\n00                | .\n";
        let reqs = [(0x6B8, 0x4F8, "1802FF00"); 2];
        assert_eq!(
            results_from_session(out, &reqs),
            [data("04 a2 79 20 d1 31 20 d1 65 20 d1 64 20"), data("00")]
        );
    }
    #[test]
    fn session_without_answer_is_ssh_error_never_empty_data() {
        // Bricht die Sitzung ab (OVMS startet neu), fehlen spaetere Kopfzeilen. Das ist
        // keine leere Antwort, sonst meldete die App "kein Fehler" bzw. "geloescht".
        let r = results_from_session(
            SESSION_CLEAR,
            &[(0x7A2, 0x7A3, "1802FF00"), (0x6B8, 0x4F8, "1802FF00")],
        );
        assert_eq!(r[0], data("00"));
        assert!(
            matches!(&r[1], SshError(m) if m.contains("1802FF00")),
            "{:?}",
            r[1]
        );
    }
    #[test]
    fn session_without_any_header_says_why() {
        // Letzte aussagekraeftige Zeile statt Begruessung und Echo.
        for (out, want) in [
            ("", "keine Ausgabe vom OVMS"),
            ("\r\n", "keine Ausgabe vom OVMS"),
            (
                "Permission denied (password).\n",
                "Permission denied (password).",
            ),
            (
                "Welcome to the Open Vehicle Monitoring System (OVMS) - SSH Console\r\n\
                 OVMS# obdii can1 request device 7e7 7ef 190208\r\r\n\
                 Connection to ovms closed by remote host.\r\n",
                "Connection to ovms closed by remote host.",
            ),
        ] {
            let r =
                results_from_session(out, &[(0x7E7, 0x7EF, "190208"), (0x7E5, 0x7ED, "190208")]);
            assert_eq!(
                r,
                [SshError(want.to_string()), SshError(want.to_string())],
                "{out:?}"
            );
        }
    }
    #[test]
    fn session_sends_all_requests_as_obdii_lines_in_one_session() {
        let mut calls: Vec<Vec<String>> = Vec::new();
        let r = session_with(
            |l: &[String]| {
                calls.push(l.to_vec());
                Ok(SESSION_CLEAR.to_string())
            },
            &[
                (0x61A, 0x483, "14FFFFFF"),
                (0x61A, 0x483, "190208"),
                (0x7A2, 0x7A3, "1802FF00"),
            ],
        );
        assert_eq!(
            calls,
            [[
                "obdii can1 request device 61a 483 14FFFFFF",
                "obdii can1 request device 61a 483 190208",
                "obdii can1 request device 7a2 7a3 1802FF00"
            ]]
        );
        assert_eq!(r, [data(""), data("7b"), data("00")]);
    }
    #[test]
    fn session_ssh_failure_marks_every_request() {
        let mut n = 0;
        let msg = "Zeitüberschreitung nach 108 s, OVMS antwortet nicht.";
        let r = session_with(
            |_: &[String]| {
                n += 1;
                Err(msg.to_string())
            },
            &[(0x7E7, 0x7EF, "190208"), (0x7E5, 0x7ED, "190208")],
        );
        assert_eq!(n, 1, "kein zweiter Versuch");
        assert_eq!(r, [SshError(msg.to_string()), SshError(msg.to_string())]);
    }
    #[test]
    fn session_without_requests_opens_none() {
        let mut n = 0;
        let r = session_with(
            |_: &[String]| {
                n += 1;
                Ok(String::new())
            },
            &[],
        );
        assert!(r.is_empty());
        assert_eq!(n, 0);
    }

    // Stillstandspruefung vor dem Loeschen (Metrik v.p.speed, Format von `metrics list`).
    const M_SPEED_0: &str = "v.p.speed                                0km/h\n";
    const M_SPEED_12: &str = "v.p.speed                                12km/h\n";
    const M_SPEED_EMPTY: &str = "v.p.speed\n";

    #[test]
    fn speed_zero_with_unit_is_standstill() {
        for v in ["0km/h", "0.0km/h", "0mph", "-0km/h"] {
            assert_eq!(speed_standstill(v), Standstill::Stopped, "{v}");
        }
    }
    #[test]
    fn speed_above_zero_is_moving_with_unit_from_output() {
        assert_eq!(
            speed_standstill("12km/h"),
            Standstill::Moving("12km/h".into())
        );
        assert_eq!(
            speed_standstill("0.5km/h"),
            Standstill::Moving("0.5km/h".into())
        );
        assert_eq!(speed_standstill("7mph"), Standstill::Moving("7mph".into()));
        // Rueckwaerts ist auch Fahrt.
        assert_eq!(
            speed_standstill("-3km/h"),
            Standstill::Moving("-3km/h".into())
        );
    }
    #[test]
    fn speed_unreadable_is_neither_stopped_nor_moving() {
        // Leer, ohne Zahl, ohne oder mit falscher Einheit: nicht lesbar, also kein Loeschen.
        for v in ["", "km/h", "abc", "0", "0km", "nan km/h", "0 bar"] {
            assert!(
                matches!(speed_standstill(v), Standstill::Unknown(_)),
                "{v:?} -> {:?}",
                speed_standstill(v)
            );
        }
    }
    #[test]
    fn speed_lines_only_complete_lines_in_order() {
        let echo = "OVMS# metrics list v.p.speed\n";
        let out = format!("{echo}{M_SPEED_0}");
        assert_eq!(speed_lines(&out), [(out.len(), Standstill::Stopped)]);
        assert_eq!(
            speed_lines(&format!("{echo}{M_SPEED_12}"))[0].1,
            Standstill::Moving("12km/h".into())
        );
        assert!(matches!(
            speed_lines(&format!("{echo}{M_SPEED_EMPTY}"))[0].1,
            Standstill::Unknown(_)
        ));
        // Echo allein, oder die Zeile noch unvollstaendig ("1" von "12km/h"): abwarten.
        assert!(speed_lines(echo).is_empty());
        assert!(
            speed_lines(&format!("{echo}v.p.speed                                1")).is_empty()
        );
        // Echte Zeilenenden der Sitzung (CRLF), zwei Messungen: beide, mit ihrem Ende.
        let two = "metrics list v.p.speed\r\r\nv.p.speed         0km/h\r\n\
                   obdii can1 request device 7a2 7a3 1081\r\r\n\
                   metrics list v.p.speed\r\r\nv.p.speed         3km/h\r\n";
        let s = speed_lines(two);
        assert_eq!(s.len(), 2);
        assert_eq!(
            &two[..s[0].0],
            "metrics list v.p.speed\r\r\nv.p.speed         0km/h\r\n"
        );
        assert_eq!(s[1], (two.len(), Standstill::Moving("3km/h".into())));
    }

    /// OVMS-Attrappe fuer die Loeschsitzung: arbeitet jede Eingabe Zeile fuer Zeile ab
    /// (Echo mit Prompt), antwortet auf `metrics list v.p.speed` der Reihe nach mit
    /// `speeds` und auf obdii-Zeilen der Reihe nach mit `answers`, und fragt danach
    /// `next`, was folgt. Wartet `next` noch, endet die Stufe wie in run_staged mit `exit`.
    /// Merkt sich jede Zeile, die ankam.
    fn fake_ovms<'a>(
        speeds: &'a [&'a str],
        answers: &'a [&'a str],
        sent: &'a mut Vec<String>,
    ) -> impl FnOnce(&str, &mut NextStage<'_>) -> Result<String, String> + 'a {
        move |first: &str, next: &mut NextStage<'_>| {
            let mut speeds = speeds.iter();
            let mut answers = answers.iter();
            let mut out = String::new();
            let mut input = first.to_string();
            loop {
                for line in input.lines() {
                    sent.push(line.to_string());
                    out.push_str(&format!("OVMS# {line}\n"));
                    if line == "exit" {
                        return Ok(out);
                    }
                    if line == SPEED_COMMAND {
                        out.push_str(speeds.next().copied().unwrap_or(""));
                    } else if line.starts_with("obdii ") {
                        out.push_str(answers.next().copied().unwrap_or(""));
                    }
                }
                input = match next(&out) {
                    Stage::Wait => "exit\n".to_string(),
                    Stage::More(s, _) => s,
                    // Danach EOF: die Sitzung endet auch ohne exit.
                    Stage::Last(s) => {
                        for line in s.lines() {
                            sent.push(line.to_string());
                            out.push_str(&format!("OVMS# {line}\n"));
                            if line.starts_with("obdii ") {
                                out.push_str(answers.next().copied().unwrap_or(""));
                            }
                        }
                        return Ok(out);
                    }
                };
            }
        }
    }

    // Klima: erst lesen (1081, 1802FF00, ein Fehler B1088), dann loeschen und nachlesen.
    const READ_REQS: [(u16, u16, &str); 2] = [(0x7A2, 0x7A3, "1081"), (0x7A2, 0x7A3, "1802FF00")];
    const READ_ANSWERS: [&str; 2] = [
        "7a2[7a3] 1081: Response:\n-\n",
        "7a2[7a3] 1802ff00: Response:\n01 90 88 20    | ....\n",
    ];
    const CLEAR_ANSWERS: [&str; 4] = [
        "7a2[7a3] 1092: Response:\n-\n",
        "7a2[7a3] 14ff00: Response:\nff 00          | ..\n",
        "7a2[7a3] 1081: Response:\n-\n",
        "7a2[7a3] 1802ff00: Response:\n00             | .\n",
    ];
    fn clear_writes() -> Vec<Request> {
        ["1092", "14FF00", "1081", "1802FF00"]
            .iter()
            .map(|r| (0x7A2, 0x7A3, r.to_string()))
            .collect()
    }
    fn all_answers() -> Vec<&'static str> {
        READ_ANSWERS
            .iter()
            .chain(CLEAR_ANSWERS.iter())
            .copied()
            .collect()
    }

    #[test]
    fn guarded_session_reads_decides_and_clears_in_one_session() {
        let answers = all_answers();
        let mut sent = Vec::new();
        let mut seen = Vec::new();
        let g = guarded_with(
            fake_ovms(&[M_SPEED_0, M_SPEED_0], &answers, &mut sent),
            &READ_REQS,
            |reads: &[OvmsResult]| {
                seen = reads.to_vec();
                clear_writes()
            },
        );
        assert_eq!(
            sent,
            [
                "metrics list v.p.speed",
                "obdii can1 request device 7a2 7a3 1081",
                "obdii can1 request device 7a2 7a3 1802FF00",
                "metrics list v.p.speed",
                "obdii can1 request device 7a2 7a3 1092",
                "obdii can1 request device 7a2 7a3 14FF00",
                "obdii can1 request device 7a2 7a3 1081",
                "obdii can1 request device 7a2 7a3 1802FF00",
                "exit"
            ],
            "Stillstand, Lesen, Stillstand, dann erst Loeschen, alles in einer Sitzung"
        );
        // Die Entscheidung sieht die frische Fehlerliste, nicht die nach dem Loeschen.
        assert_eq!(seen, [data(""), data("01 90 88 20")]);
        assert_eq!(g.standstill, Standstill::Stopped);
        // Ergebnisse nur der Anfragen nach der Entscheidung (1802FF00 kam zweimal vor).
        assert_eq!(g.results, [data(""), data("ff 00"), data(""), data("00")]);
    }
    #[test]
    fn guarded_session_moving_at_the_start_reads_nothing() {
        for (speed, want) in [
            (M_SPEED_12, Standstill::Moving("12km/h".into())),
            (M_SPEED_EMPTY, Standstill::Unknown(String::new())),
        ] {
            let answers = all_answers();
            let mut sent = Vec::new();
            let mut decided = false;
            let g = guarded_with(
                fake_ovms(&[speed, M_SPEED_0], &answers, &mut sent),
                &READ_REQS,
                |_: &[OvmsResult]| {
                    decided = true;
                    clear_writes()
                },
            );
            assert_eq!(sent, ["metrics list v.p.speed", "exit"], "{speed:?}");
            assert!(!decided);
            assert_eq!(g.standstill, want);
            assert!(g.results.is_empty());
        }
    }
    #[test]
    fn guarded_session_moving_after_reading_clears_nothing() {
        // Das Auto rollt an, waehrend die Fehler gelesen werden: kein Loeschen.
        let answers = all_answers();
        let mut sent = Vec::new();
        let mut decided = false;
        let g = guarded_with(
            fake_ovms(&[M_SPEED_0, M_SPEED_12], &answers, &mut sent),
            &READ_REQS,
            |_: &[OvmsResult]| {
                decided = true;
                clear_writes()
            },
        );
        assert!(!decided);
        assert_eq!(sent.last().map(String::as_str), Some("exit"));
        assert!(!sent.iter().any(|l| l.contains("14FF00")), "{sent:?}");
        assert_eq!(g.standstill, Standstill::Moving("12km/h".into()));
        assert!(g.results.is_empty());
    }
    #[test]
    fn guarded_session_decides_to_send_nothing() {
        let answers = all_answers();
        let mut sent = Vec::new();
        let g = guarded_with(
            fake_ovms(&[M_SPEED_0, M_SPEED_0], &answers, &mut sent),
            &READ_REQS,
            |_: &[OvmsResult]| Vec::new(),
        );
        assert_eq!(sent.len(), 5, "{sent:?}");
        assert_eq!(sent[4], "exit");
        assert_eq!(g.standstill, Standstill::Stopped);
        assert!(g.results.is_empty());
    }
    #[test]
    fn guarded_session_without_speed_line_says_why() {
        // Falsches Passwort: keine Metrikzeile, nur die SSH-Meldung. Nichts wird geloescht.
        let answers = all_answers();
        let mut sent = Vec::new();
        let g = guarded_with(
            fake_ovms(&["Permission denied (password).\n"], &answers, &mut sent),
            &READ_REQS,
            |_: &[OvmsResult]| clear_writes(),
        );
        assert_eq!(sent, ["metrics list v.p.speed", "exit"]);
        assert!(g.results.is_empty());
        match g.standstill {
            Standstill::Unknown(why) => assert!(why.contains("Permission denied"), "{why}"),
            other => panic!("erwartet Unknown, war {other:?}"),
        }
        let g = guarded_with(
            |_: &str, _: &mut NextStage<'_>| Err("ssh weg".to_string()),
            &READ_REQS,
            |_: &[OvmsResult]| clear_writes(),
        );
        assert_eq!(g.standstill, Standstill::Unknown("ssh weg".into()));
        assert!(g.results.is_empty());
    }
    #[test]
    fn guarded_session_without_second_speed_line_clears_nothing() {
        // Die zweite Messung kommt nicht (Stufe laeuft ab): keine Entscheidung, kein Loeschen.
        let answers = all_answers();
        let mut sent = Vec::new();
        let mut decided = false;
        let g = guarded_with(
            fake_ovms(&[M_SPEED_0], &answers, &mut sent),
            &READ_REQS,
            |_: &[OvmsResult]| {
                decided = true;
                clear_writes()
            },
        );
        assert!(!decided);
        assert!(
            matches!(g.standstill, Standstill::Unknown(_)),
            "{:?}",
            g.standstill
        );
        assert!(g.results.is_empty());
    }
    #[test]
    fn guarded_session_broken_after_sending_marks_every_request() {
        // Die Befehle gingen raus, dann brach die Sitzung ab: jede Anfrage traegt den
        // Fehler, keine gilt als beantwortet.
        let msg = "Zeitüberschreitung nach 60 s, OVMS antwortet nicht.";
        let g = guarded_with(
            |first: &str, next: &mut NextStage<'_>| {
                let mut out = format!("OVMS# {first}{M_SPEED_0}");
                assert!(matches!(next(&out), Stage::More(..)));
                out.push_str(&format!(
                    "{}{}OVMS# {SPEED_COMMAND}\n{M_SPEED_0}",
                    READ_ANSWERS[0], READ_ANSWERS[1]
                ));
                match next(&out) {
                    Stage::Last(rest) => assert!(rest.contains("14FF00"), "{rest}"),
                    other => panic!("erwartet Last, war {other:?}"),
                }
                Err(msg.to_string())
            },
            &READ_REQS,
            |_: &[OvmsResult]| clear_writes(),
        );
        assert_eq!(g.standstill, Standstill::Stopped);
        assert_eq!(g.results, vec![SshError(msg.to_string()); 4]);
    }
    #[test]
    fn guarded_session_counts_only_what_was_decided_during_the_session() {
        // Kamen die Messungen erst nach der Wartezeit (nichts gesendet), zaehlen sie nicht:
        // die Befehle gingen nie ans Modul.
        let g = guarded_with(
            |_: &str, _: &mut NextStage<'_>| {
                Ok(format!(
                    "OVMS# metrics list v.p.speed\n{M_SPEED_0}{M_SPEED_0}"
                ))
            },
            &READ_REQS,
            |_: &[OvmsResult]| clear_writes(),
        );
        assert!(
            matches!(g.standstill, Standstill::Unknown(_)),
            "{:?}",
            g.standstill
        );
        assert!(g.results.is_empty());
    }

    #[test]
    fn guarded_total_covers_every_stage_wait() {
        // Die harte Grenze darf eine lebende, langsame Sitzung nie abschiessen, nachdem die
        // Loeschbefehle raus sind: sie deckt die Wartezeit jeder Stufe plus die Schreibstufe.
        for (reads, writes) in [(1, 2), (2, 4), (3, 5), (12, 24)] {
            let total = guarded_total(reads, writes);
            let need = SPEED_WAIT + script_timeout(reads + 1) + script_timeout(writes);
            assert!(total >= need, "{reads}/{writes}: {total:?} < {need:?}");
        }
    }

    #[test]
    fn run_staged_sends_each_stage_after_its_answer_in_one_process() {
        let mut c = Command::new("sh");
        c.args(["-c", "while read l; do echo \"cmd $l\"; done"]);
        let mut stages = Vec::new();
        let out = run_staged(
            c,
            "eins\n",
            Duration::from_secs(5),
            Duration::from_secs(10),
            |out: &str| {
                if out.contains("cmd zwei") {
                    stages.push(2);
                    Stage::Last("drei\nexit\n".to_string())
                } else if out.contains("cmd eins") {
                    stages.push(1);
                    Stage::More("zwei\n".to_string(), Duration::from_secs(5))
                } else {
                    Stage::Wait
                }
            },
        )
        .expect("Ausgabe");
        assert_eq!(out, "cmd eins\ncmd zwei\ncmd drei\ncmd exit\n");
        assert_eq!(stages, [1, 2]);
    }
    #[test]
    fn run_staged_ends_the_session_when_a_stage_waits_too_long() {
        let mut c = Command::new("sh");
        c.args(["-c", "while read l; do echo \"cmd $l\"; done"]);
        let t0 = Instant::now();
        let out = run_staged(
            c,
            "eins\n",
            Duration::from_secs(5),
            Duration::from_secs(10),
            |out: &str| {
                if out.contains("cmd eins") && !out.contains("cmd zwei") {
                    Stage::More("zwei\n".to_string(), Duration::from_millis(300))
                } else {
                    Stage::Wait
                }
            },
        )
        .expect("Ausgabe");
        assert_eq!(out, "cmd eins\ncmd zwei\ncmd exit\n");
        assert!(t0.elapsed() < Duration::from_secs(5));
    }
    #[test]
    fn run_staged_without_decision_ends_the_session_after_the_wait() {
        let mut c = Command::new("sh");
        c.args(["-c", "while read l; do echo \"cmd $l\"; done"]);
        let t0 = Instant::now();
        let out = run_staged(
            c,
            "metrics list v.p.speed\n",
            Duration::from_millis(300),
            Duration::from_secs(10),
            |_: &str| Stage::Wait,
        )
        .expect("Ausgabe");
        assert_eq!(out, "cmd metrics list v.p.speed\ncmd exit\n");
        assert!(t0.elapsed() < Duration::from_secs(5));
    }
    #[test]
    fn run_staged_returns_when_the_process_ends_early() {
        // ssh bricht ab (z.B. falsches Passwort): nicht die ganze Wartezeit haengen.
        let mut c = Command::new("sh");
        c.args(["-c", "echo 'Permission denied (password).' >&2"]);
        let t0 = Instant::now();
        let out = run_staged(
            c,
            "metrics list v.p.speed\n",
            Duration::from_secs(20),
            Duration::from_secs(30),
            |_: &str| Stage::Wait,
        )
        .expect("Ausgabe");
        assert!(out.contains("Permission denied"), "{out}");
        assert!(t0.elapsed() < Duration::from_secs(5), "{:?}", t0.elapsed());
    }
    #[test]
    fn run_staged_kills_a_hanging_session() {
        let mut c = Command::new("sleep");
        c.arg("30");
        let t0 = Instant::now();
        let err = run_staged(
            c,
            "metrics list v.p.speed\n",
            Duration::from_millis(100),
            Duration::from_millis(400),
            |_: &str| Stage::Wait,
        )
        .unwrap_err();
        assert!(err.contains("Zeitüberschreitung"), "{err}");
        assert!(t0.elapsed() < Duration::from_secs(5));
    }
}

#[cfg(test)]
mod charge_fetch_tests {
    use super::*;
    use crate::charge::{FetchPlan, LocalFile};

    const LS_REAL: &str = "    564  05-Dec-2026 12:01  20261205-1051.csv\n\
        [DIR]    05-Dec-2026 12:01  usr/\n\
        [P]      05-Dec-2026 12:01  geheim.txt\n\
        712.4k  05-Dec-2026 13:00  20261205-1113.csv\n\
        2.1M  06-Dec-2026 09:00  20261206-0900.csv\n";

    fn s(v: &str) -> String {
        v.to_string()
    }
    /// Lokale Kopie, endgueltig (E-Zeile oder spaeter nicht mehr beschrieben).
    fn lf(name: &str, bytes: u64, closed: bool) -> LocalFile {
        LocalFile {
            name: s(name),
            bytes,
            closed,
            final_copy: true,
            clean: true,
        }
    }
    fn ls(entries: &[(&str, &str)]) -> Vec<(String, String)> {
        entries.iter().map(|(n, z)| (s(n), s(z))).collect()
    }

    #[test]
    fn parse_vfs_ls_reads_real_formatting() {
        assert_eq!(
            parse_vfs_ls(LS_REAL),
            ls(&[
                ("20261205-1051.csv", "564"),
                ("20261205-1113.csv", "712.4k"),
                ("20261206-0900.csv", "2.1M"),
            ])
        );
        assert!(ls_readable(LS_REAL));
    }

    #[test]
    fn parse_vfs_ls_drops_foreign_names_and_paths() {
        let out = "100  05-Dec-2026 12:01  ../20261205-1051.csv\n\
            100  05-Dec-2026 12:01  readme.txt\n\
            100  05-Dec-2026 12:01  20261205-1051.csv.bak\n\
            100  05-Dec-2026 12:01  sub/20261205-1051.csv\n\
            100  05-Dec-2026 12:01  2026120-1051.csv\n\
            100  05-Dec-2026 12:01  20261205-1051.csv\n\
            100  05-Dec-2026 12:01  20261205-1051.csv\n\
            100  05-Dec-2026 12:01  20261205-1100.csv extra\n";
        assert_eq!(parse_vfs_ls(out), ls(&[("20261205-1051.csv", "100")]));
        // Fremde Namen im Layout sind still ignoriert, die Liste bleibt lesbar.
        let without_extra: Vec<&str> = out.lines().filter(|l| !l.ends_with("extra")).collect();
        assert!(ls_readable(&without_extra.join("\n")));
        assert!(!ls_readable(out));
    }

    #[test]
    fn parse_vfs_ls_needs_the_whole_layout() {
        // Ohne Datum und Uhrzeit, mit Fehlertext oder mit Zusatzteilen: kein Eintrag.
        for line in [
            "564 20261205-1051.csv",
            "Error: protected path",
            "564  05-Dec-2026  20261205-1051.csv",
            "564  05-Dec-2026 12:01 x 20261205-1051.csv",
            "564  5-Dec-2026 12:01  20261205-1051.csv",
            "564  05-Dec-2026 1201  20261205-1051.csv",
        ] {
            assert!(parse_vfs_ls(line).is_empty(), "{line}");
            assert!(!ls_readable(line), "{line}");
        }
    }

    #[test]
    fn size_matches_reads_the_display() {
        assert!(size_matches("564", 564));
        assert!(!size_matches("564", 565));
        // 712.4k = 729497.6 Byte, angezeigt gerundet auf 0,1k
        assert!(size_matches("712.4k", 729_498));
        assert!(size_matches("712.4k", 729_498 + 45));
        assert!(!size_matches("712.4k", 729_498 + 60));
        assert!(!size_matches("712.4k", 729_498 - 60));
        assert!(size_matches("2.1M", 2_202_010));
        assert!(!size_matches("2.1M", 2_500_000));
        assert!(!size_matches("kaputt", 5));
        assert!(!size_matches("", 0));
    }

    #[test]
    fn plan_removes_only_saved_files_with_end_line_or_a_younger_one() {
        let listing = ls(&[
            ("20261201-0800.csv", "100"),
            ("20261202-0800.csv", "200"),
            ("20261203-0800.csv", "300"),
        ]);
        let local = [
            lf("20261201-0800.csv", 100, true),
            lf("20261202-0800.csv", 200, false),
            lf("20261203-0800.csv", 300, false),
        ];
        let p = fetch_plan(&listing, &local);
        // Die erste hat E, die zweite eine juengere; die juengste ohne E bleibt, wird neu geholt.
        assert_eq!(p.rm, ["20261201-0800.csv", "20261202-0800.csv"]);
        assert_eq!(p.cat, ["20261203-0800.csv"]);
        assert!(!p.more);
    }

    #[test]
    fn plan_open_copy_removed_only_when_final_copy() {
        let listing = ls(&[("20261201-0800.csv", "100"), ("20261202-0800.csv", "200")]);
        let mut open = lf("20261201-0800.csv", 100, false);
        // Geholt, als noch keine juengere Datei da war: koennte noch gewachsen sein.
        open.final_copy = false;
        let p = fetch_plan(&listing, &[open.clone()]);
        assert!(p.rm.is_empty());
        assert_eq!(p.cat, ["20261201-0800.csv", "20261202-0800.csv"]);
        // Endgueltige Kopie: weg.
        open.final_copy = true;
        let p = fetch_plan(&listing, &[open]);
        assert_eq!(p.rm, ["20261201-0800.csv"]);
        assert_eq!(p.cat, ["20261202-0800.csv"]);
    }

    #[test]
    fn plan_never_removes_the_youngest_file_without_end_line() {
        let listing = ls(&[("20261203-0800.csv", "300")]);
        let p = fetch_plan(&listing, &[lf("20261203-0800.csv", 300, false)]);
        assert!(p.rm.is_empty());
        assert_eq!(p.cat, ["20261203-0800.csv"]);
        // Mit E-Zeile lokal: ja, die ist vollstaendig.
        let p = fetch_plan(&listing, &[lf("20261203-0800.csv", 300, true)]);
        assert_eq!(p.rm, ["20261203-0800.csv"]);
        assert!(p.cat.is_empty());
    }

    #[test]
    fn plan_never_removes_on_wrong_size() {
        let listing = ls(&[("20261201-0800.csv", "100"), ("20261202-0800.csv", "200")]);
        let local = [
            lf("20261201-0800.csv", 99, true),
            lf("20261202-0800.csv", 150, true),
        ];
        let p = fetch_plan(&listing, &local);
        assert!(p.rm.is_empty());
    }

    #[test]
    fn plan_closed_copy_smaller_than_listed_is_fetched_again() {
        let listing = ls(&[
            ("20261201-0800.csv", "100"),
            ("20261202-0800.csv", "712.4k"),
        ]);
        let local = [
            lf("20261201-0800.csv", 60, true),
            lf("20261202-0800.csv", 1000, true),
        ];
        let p = fetch_plan(&listing, &local);
        assert!(p.rm.is_empty());
        assert_eq!(p.cat, ["20261201-0800.csv", "20261202-0800.csv"]);
        assert!(p.mismatch.is_empty());
    }

    #[test]
    fn plan_closed_copy_larger_than_listed_is_kept_and_reported() {
        let listing = ls(&[
            ("20261201-0800.csv", "100"),
            ("20261202-0800.csv", "712.4k"),
        ]);
        let local = [
            lf("20261201-0800.csv", 140, true),
            lf("20261202-0800.csv", 800_000, true),
        ];
        let p = fetch_plan(&listing, &local);
        assert!(p.rm.is_empty() && p.cat.is_empty());
        assert_eq!(p.mismatch, ["20261201-0800.csv", "20261202-0800.csv"]);
    }

    #[test]
    fn plan_never_removes_a_copy_with_parse_problems() {
        let listing = ls(&[
            ("20261201-0800.csv", "100"),
            ("20261202-0800.csv", "200"),
            ("20261203-0800.csv", "300"),
        ]);
        let mut closed = lf("20261201-0800.csv", 100, true);
        closed.clean = false;
        let mut open_final = lf("20261202-0800.csv", 200, false);
        open_final.clean = false;
        let p = fetch_plan(&listing, &[closed, open_final]);
        // Nichts loeschen, aber auch nicht jedes Mal neu holen (sonst belegt sie einen Holplatz).
        assert!(p.rm.is_empty());
        assert!(p.mismatch.is_empty());
        assert_eq!(p.cat, ["20261203-0800.csv"]);
    }

    #[test]
    fn plan_never_removes_unlisted_or_unsaved_files() {
        let listing = ls(&[("20261201-0800.csv", "100")]);
        let p = fetch_plan(&listing, &[lf("20261130-0800.csv", 100, true)]);
        assert!(p.rm.is_empty());
        assert_eq!(p.cat, ["20261201-0800.csv"]);
        let p = fetch_plan(&[], &[lf("20261130-0800.csv", 100, true)]);
        assert_eq!(
            p,
            FetchPlan {
                rm: vec![],
                cat: vec![],
                mismatch: vec![],
                more: false
            }
        );
    }

    #[test]
    fn plan_rejects_invalid_names_even_from_a_caller() {
        let listing = ls(&[
            ("../20261201-0800.csv", "100"),
            ("x.csv", "100"),
            ("20261201-0800.csv\nvfs rm /sd/x", "100"),
            ("20261202-0800.csv", "200"),
        ]);
        let local = [
            lf("../20261201-0800.csv", 100, true),
            lf("x.csv", 100, true),
            lf("20261202-0800.csv", 200, true),
        ];
        let p = fetch_plan(&listing, &local);
        assert_eq!(p.rm, ["20261202-0800.csv"]);
        assert!(p.cat.is_empty());
    }

    #[test]
    fn plan_never_puts_a_file_in_rm_and_cat() {
        let listing = ls(&[
            ("20261201-0800.csv", "100"),
            ("20261202-0800.csv", "200"),
            ("20261203-0800.csv", "300"),
            ("20261204-0800.csv", "400"),
        ]);
        let local = [
            lf("20261201-0800.csv", 100, false),
            lf("20261202-0800.csv", 5, false),
            lf("20261203-0800.csv", 300, true),
            lf("20261204-0800.csv", 400, false),
        ];
        let p = fetch_plan(&listing, &local);
        for r in &p.rm {
            assert!(!p.cat.contains(r), "{r} in rm und cat");
        }
        assert_eq!(p.rm, ["20261201-0800.csv", "20261203-0800.csv"]);
        assert_eq!(p.cat, ["20261202-0800.csv", "20261204-0800.csv"]);
    }

    #[test]
    fn plan_fetches_at_most_five_oldest_first_and_sets_more() {
        let names: Vec<String> = (1..=8)
            .rev()
            .map(|d| format!("2026120{d}-0800.csv"))
            .collect();
        let listing: Vec<(String, String)> = names.iter().map(|n| (n.clone(), s("10"))).collect();
        let p = fetch_plan(&listing, &[]);
        assert_eq!(
            p.cat,
            [
                "20261201-0800.csv",
                "20261202-0800.csv",
                "20261203-0800.csv",
                "20261204-0800.csv",
                "20261205-0800.csv"
            ]
        );
        assert!(p.more);
        let p = fetch_plan(&listing[3..], &[]);
        assert_eq!(p.cat.len(), 5);
        assert!(!p.more);
    }

    fn cat_out(files: &[(&str, &str)]) -> String {
        let mut out = String::new();
        for (n, body) in files {
            out.push_str(&format!(
                "OVMS# vfs cat {CHARGE_DIR}{n}\r\r\n{}",
                body.replace('\n', "\r\n")
            ));
        }
        out.push_str("OVMS# exit\r\r\n");
        out
    }

    #[test]
    fn split_cat_separates_two_files_and_marks_errors() {
        let out = cat_out(&[
            (
                "20261201-0800.csv",
                "K,1,1.1,type2,standard,12\nE,5,stopped,pilot_off\n",
            ),
            ("20261202-0800.csv", "K,1,1.1,type2,standard,12\nM,1,2\n"),
            ("20261203-0800.csv", "Error: VFS file cannot be opened\n"),
        ]);
        let files = [
            s("20261201-0800.csv"),
            s("20261202-0800.csv"),
            s("20261203-0800.csv"),
        ];
        let got = split_cat(&out, &files);
        assert_eq!(
            got[0].1.as_deref(),
            Some("K,1,1.1,type2,standard,12\nE,5,stopped,pilot_off\n")
        );
        assert_eq!(
            got[1].1.as_deref(),
            Some("K,1,1.1,type2,standard,12\nM,1,2\n")
        );
        assert_eq!(got[2], (files[2].clone(), None));
    }

    #[test]
    fn split_cat_file_without_final_newline_does_not_swallow_the_next() {
        // Die Konsole haengt Prompt und Echo an die letzte Zeile der ersten Datei.
        let out = cat_out(&[
            ("20261201-0800.csv", "K,1,1.1,type2,standard,12\nM,1,40"),
            ("20261202-0800.csv", "K,1,1.1,type2,standard,12\nM,2,41\n"),
        ]);
        assert!(out.contains("M,1,40OVMS# vfs cat"));
        let files = [s("20261201-0800.csv"), s("20261202-0800.csv")];
        let got = split_cat(&out, &files);
        let a = got[0].1.as_deref().unwrap();
        assert_eq!(a, "K,1,1.1,type2,standard,12\nM,1,40");
        assert!(!a.ends_with('\n') && !a.contains("vfs cat") && !a.contains("M,2"));
        assert_eq!(
            got[1].1.as_deref(),
            Some("K,1,1.1,type2,standard,12\nM,2,41\n")
        );
    }

    #[test]
    fn split_cat_without_closing_prompt_is_incomplete() {
        let out =
            format!("OVMS# vfs cat {CHARGE_DIR}20261201-0800.csv\nK,1,1.1,type2,standard,12\nM,1");
        let got = split_cat(&out, &[s("20261201-0800.csv")]);
        assert_eq!(got, [(s("20261201-0800.csv"), None)]);
    }

    /// Ein Modul mit SD-Karte nach dem Verhalten der Firmware 3.3.006: `vfs ls` auf einen
    /// fehlenden Ordner oder ohne Karte schweigt, `vfs rm` meldet "VFS File deleted".
    struct Card {
        files: Vec<(&'static str, &'static str, &'static str)>,
        /// Ausgabe von `vfs ls /sd/` (leer = keine Karte).
        sd: &'static str,
        /// Ausgabe von `vfs ls <CHARGE_DIR>`: None aus `files` erzeugen.
        charge: Option<&'static str>,
        rm_fails: bool,
    }

    impl Card {
        fn new(files: Vec<(&'static str, &'static str, &'static str)>) -> Card {
            Card {
                files,
                sd: "[DIR]    05-Dec-2026 12:01  usr/\r\n",
                charge: None,
                rm_fails: false,
            }
        }
    }

    fn fake_card<'a>(
        card: &'a Card,
        sent: &'a mut Vec<String>,
    ) -> impl FnOnce(&str, &mut NextStage<'_>) -> Result<String, String> + 'a {
        move |first: &str, next: &mut NextStage<'_>| {
            let mut out = String::new();
            let mut input = first.to_string();
            let mut last = false;
            loop {
                for line in input.lines() {
                    sent.push(line.to_string());
                    // Der Prompt steht schon da, wenn die Konsole auf Eingabe wartet.
                    if !out.ends_with("OVMS# ") {
                        out.push_str("OVMS# ");
                    }
                    out.push_str(&format!("{line}\r\r\n"));
                    if line == "exit" {
                        return Ok(out);
                    }
                    if line == format!("vfs ls {SD_DIR}") {
                        out.push_str(card.sd);
                    } else if line == format!("vfs ls {CHARGE_DIR}") {
                        match card.charge {
                            Some(c) => out.push_str(c),
                            None => {
                                for (n, z, _) in &card.files {
                                    out.push_str(&format!("{z:>8}  05-Dec-2026 12:01  {n}\r\n"));
                                }
                            }
                        }
                    } else if let Some(p) = line.strip_prefix("vfs cat ") {
                        match card
                            .files
                            .iter()
                            .find(|(n, _, _)| p == format!("{CHARGE_DIR}{n}"))
                        {
                            Some((_, _, body)) => out.push_str(&body.replace('\n', "\r\n")),
                            None => out.push_str("Error: VFS file cannot be opened\r\n"),
                        }
                    } else if line.starts_with("vfs rm ") {
                        out.push_str(if card.rm_fails {
                            "Error: Could not delete VFS file\r\n"
                        } else {
                            "VFS File deleted\r\n"
                        });
                    }
                }
                if !out.ends_with("OVMS# ") {
                    out.push_str("OVMS# ");
                }
                if last {
                    return Ok(out);
                }
                input = match next(&out) {
                    Stage::Wait => "exit\n".to_string(),
                    Stage::More(x, _) => x,
                    Stage::Last(x) => {
                        last = true;
                        x
                    }
                };
            }
        }
    }

    const BODY_A: &str = "K,1,1.1,type2,standard,12\nM,1,40\nE,9,stopped,pilot_off\n";
    const BODY_B: &str = "K,1,1.1,type2,standard,12\nM,2,41\n";

    fn run(card: &Card, local: &[LocalFile]) -> (FetchReport, Vec<String>) {
        let mut sent = Vec::new();
        let r = charge_fetch_with(fake_card(card, &mut sent), local);
        (r, sent)
    }
    fn ff(name: &str, text: &str, final_copy: bool) -> FetchedFile {
        FetchedFile {
            name: s(name),
            text: s(text),
            final_copy,
        }
    }

    #[test]
    fn fetch_lists_then_removes_and_fetches_in_one_session() {
        let card = Card::new(vec![
            ("20261201-0800.csv", "55", BODY_A),
            ("20261202-0800.csv", "33", BODY_B),
        ]);
        let (r, sent) = run(&card, &[lf("20261201-0800.csv", 55, true)]);
        assert_eq!(
            sent,
            [
                format!("vfs ls {SD_DIR}"),
                format!("vfs ls {CHARGE_DIR}"),
                format!("vfs rm {CHARGE_DIR}20261201-0800.csv"),
                format!("vfs cat {CHARGE_DIR}20261202-0800.csv"),
                "exit".to_string()
            ]
        );
        assert!(r.available);
        assert_eq!(r.listed, 2);
        assert_eq!(r.removed, ["20261201-0800.csv"]);
        // Die juengste Datei ohne E-Zeile und ohne juengere: noch nicht endgueltig.
        assert_eq!(r.fetched, [ff("20261202-0800.csv", BODY_B, false)]);
        assert!(r.failed.is_empty());
        assert!(!r.more);
        assert_eq!(r.note, None);
    }

    #[test]
    fn fetched_copy_is_final_with_end_line_or_a_younger_file() {
        let card = Card::new(vec![
            ("20261201-0800.csv", "55", BODY_A),
            ("20261202-0800.csv", "33", BODY_B),
            ("20261203-0800.csv", "33", BODY_B),
        ]);
        let (r, _) = run(&card, &[]);
        assert_eq!(
            r.fetched,
            [
                ff("20261201-0800.csv", BODY_A, true),
                ff("20261202-0800.csv", BODY_B, true),
                ff("20261203-0800.csv", BODY_B, false),
            ]
        );
    }

    #[test]
    fn fetch_file_without_final_newline_keeps_its_text() {
        let card = Card::new(vec![
            (
                "20261201-0800.csv",
                "30",
                "K,1,1.1,type2,standard,12\nM,1,40",
            ),
            ("20261202-0800.csv", "33", BODY_B),
        ]);
        let (r, _) = run(&card, &[]);
        assert_eq!(r.fetched.len(), 2);
        assert_eq!(r.fetched[0].text, "K,1,1.1,type2,standard,12\nM,1,40");
        assert_eq!(r.fetched[1].text, BODY_B);
    }

    #[test]
    fn fetch_second_stage_only_touches_paths_under_charge_dir() {
        let card = Card::new(vec![
            ("20261201-0800.csv", "55", BODY_A),
            ("20261202-0800.csv", "33", BODY_B),
        ]);
        let (_, sent) = run(&card, &[lf("20261201-0800.csv", 55, true)]);
        let mut n = 0;
        for l in sent.iter().skip(2) {
            if l == "exit" {
                continue;
            }
            let path = l
                .strip_prefix("vfs rm ")
                .or_else(|| l.strip_prefix("vfs cat "))
                .unwrap_or_else(|| panic!("fremder Befehl {l}"));
            let name = path.strip_prefix(CHARGE_DIR).expect("ausserhalb");
            assert!(valid_name(name));
            n += 1;
        }
        assert_eq!(n, 2);
    }

    #[test]
    fn fetch_removes_nothing_on_wrong_size() {
        let card = Card::new(vec![("20261201-0800.csv", "55", BODY_A)]);
        let (r, sent) = run(&card, &[lf("20261201-0800.csv", 50, true)]);
        assert!(sent.iter().all(|l| !l.starts_with("vfs rm")));
        assert!(r.removed.is_empty());
    }

    #[test]
    fn fetch_rm_counts_only_with_the_modules_confirmation() {
        let mut card = Card::new(vec![("20261201-0800.csv", "55", BODY_A)]);
        card.rm_fails = true;
        let (r, sent) = run(&card, &[lf("20261201-0800.csv", 55, true)]);
        assert!(sent.iter().any(|l| l.starts_with("vfs rm")));
        assert!(r.removed.is_empty());
        assert_eq!(r.failed, ["20261201-0800.csv"]);
    }

    #[test]
    fn fetch_limits_to_five_cats_and_reports_more() {
        let files: Vec<_> = [
            "20261201-0800.csv",
            "20261202-0800.csv",
            "20261203-0800.csv",
            "20261204-0800.csv",
            "20261205-0800.csv",
            "20261206-0800.csv",
            "20261207-0800.csv",
        ]
        .iter()
        .map(|n| (*n, "33", BODY_B))
        .collect();
        let (r, sent) = run(&Card::new(files), &[]);
        assert_eq!(sent.iter().filter(|l| l.starts_with("vfs cat")).count(), 5);
        assert_eq!(r.fetched.len(), 5);
        assert!(r.more);
        assert_eq!(r.listed, 7);
    }

    #[test]
    fn fetch_no_sd_card_says_so_and_sends_only_exit_afterwards() {
        let mut card = Card::new(vec![]);
        card.sd = "";
        card.charge = Some("");
        let (r, sent) = run(&card, &[lf("20261201-0800.csv", 55, true)]);
        assert_eq!(
            sent,
            [
                format!("vfs ls {SD_DIR}"),
                format!("vfs ls {CHARGE_DIR}"),
                "exit".to_string()
            ]
        );
        assert!(r.available);
        assert_eq!(r.listed, 0);
        assert!(r.removed.is_empty() && r.fetched.is_empty() && r.failed.is_empty());
        assert_eq!(
            r.note.as_deref(),
            Some(
                "Das OVMS zeigt keine SD-Karte. Ohne SD-Karte kann das Plugin nichts aufzeichnen."
            )
        );
    }

    #[test]
    fn fetch_empty_charge_directory_with_sd_card_says_no_charges() {
        let mut card = Card::new(vec![]);
        card.charge = Some("");
        let (r, sent) = run(&card, &[lf("20261201-0800.csv", 55, true)]);
        assert_eq!(sent.len(), 3);
        assert_eq!(sent[2], "exit");
        assert!(r.available);
        assert_eq!(
            r.note.as_deref(),
            Some("Auf der SD-Karte liegen keine Ladevorgänge.")
        );
    }

    #[test]
    fn fetch_error_or_foreign_lines_are_unreadable_and_send_only_exit() {
        for charge in [
            "Error: protected path\r\n",
            "irgendwas Unerwartetes\r\n",
            "    57  05-Dec-2026 12:01  20261201-0800.csv\r\nError: x\r\n",
        ] {
            let mut card = Card::new(vec![("20261201-0800.csv", "55", BODY_A)]);
            card.charge = Some(charge);
            let (r, sent) = run(&card, &[lf("20261201-0800.csv", 55, true)]);
            assert_eq!(sent.len(), 3, "{charge}");
            assert_eq!(sent[2], "exit");
            assert!(!r.available);
            assert_eq!(
                r.note.as_deref(),
                Some("Die Dateiliste des OVMS war nicht lesbar.")
            );
            assert!(r.removed.is_empty() && r.fetched.is_empty());
        }
    }

    #[test]
    fn fetch_foreign_names_in_layout_are_ignored_silently() {
        let mut card = Card::new(vec![("20261201-0800.csv", "33", BODY_B)]);
        card.charge = Some(
            "[DIR]    05-Dec-2026 12:01  alt/\r\n[P]      05-Dec-2026 12:01  x.txt\r\n    57  05-Dec-2026 12:01  readme.txt\r\n    33  05-Dec-2026 12:01  20261201-0800.csv\r\n",
        );
        let (r, _) = run(&card, &[]);
        assert!(r.available);
        assert_eq!(r.listed, 1);
        assert_eq!(r.fetched.len(), 1);
    }

    #[test]
    fn fetch_unreadable_cat_counts_as_failed() {
        let card = Card::new(vec![("20261201-0800.csv", "57", "Error: read failed\n")]);
        let (r, _) = run(&card, &[]);
        assert!(r.fetched.is_empty());
        assert_eq!(r.failed, ["20261201-0800.csv"]);
    }

    #[test]
    fn fetch_session_error_is_unavailable() {
        let r = charge_fetch_with(
            |_: &str, _: &mut NextStage<'_>| Err("ssh: Verbindung abgelehnt".to_string()),
            &[],
        );
        assert!(!r.available);
        assert!(r.note.as_deref().unwrap().contains("Verbindung abgelehnt"));
        assert!(r.removed.is_empty() && r.fetched.is_empty());
    }

    #[test]
    fn partial_listing_echo_waits() {
        let sd = format!("vfs ls {SD_DIR}");
        let ch = format!("vfs ls {CHARGE_DIR}");
        let r = charge_fetch_with(
            |_: &str, next: &mut NextStage<'_>| {
                // Zweites Echo noch nicht vollstaendig, dann ohne Abschlussprompt.
                let partial = format!(
                    "OVMS# {sd}\r\r\n[DIR]    05-Dec-2026 12:01  usr/\r\nOVMS# {}",
                    &ch[..8]
                );
                assert!(matches!(next(&partial), Stage::Wait));
                let no_close = format!(
                    "OVMS# {sd}\r\r\n[DIR]    05-Dec-2026 12:01  usr/\r\nOVMS# {ch}\r\r\n    57  05-Dec-2026 12:01  20261201-0800.csv\r\n"
                );
                assert!(matches!(next(&no_close), Stage::Wait));
                Ok(no_close)
            },
            &[],
        );
        assert!(!r.available);
    }

    #[test]
    fn fetch_without_listing_ends_with_exit_and_is_unavailable() {
        let mut sent = Vec::new();
        let r = charge_fetch_with(
            |first: &str, next: &mut NextStage<'_>| {
                for l in first.lines() {
                    sent.push(l.to_string());
                }
                let mut out = format!("OVMS# vfs ls {SD_DIR}\r\r\n");
                // Ohne vollstaendige Liste bleibt nur Warten; danach endet die Sitzung mit exit.
                assert!(matches!(next(&out), Stage::Wait));
                sent.push("exit".to_string());
                out.push_str("OVMS# exit\r\r\n");
                Ok(out)
            },
            &[lf("20261201-0800.csv", 55, true)],
        );
        assert!(!r.available);
        assert_eq!(
            sent,
            [
                format!("vfs ls {SD_DIR}"),
                format!("vfs ls {CHARGE_DIR}"),
                "exit".to_string()
            ]
        );
        assert!(r.removed.is_empty());
    }

    #[test]
    fn abort_after_stage_two_was_sent_reports_nothing_done() {
        let card = Card::new(vec![
            ("20261201-0800.csv", "55", BODY_A),
            ("20261202-0800.csv", "33", BODY_B),
        ]);
        let mut sent = Vec::new();
        let inner = fake_card(&card, &mut sent);
        let r = charge_fetch_with(
            |first: &str, next: &mut NextStage<'_>| {
                // Die Sitzung laeuft bis zur Entscheidung, die Befehle gehen raus, dann reisst sie.
                let mut staged = false;
                let _ = inner(first, &mut |out: &str| {
                    let st = next(out);
                    staged |= matches!(st, Stage::More(..));
                    st
                });
                assert!(staged);
                Err("Verbindung verloren".to_string())
            },
            &[lf("20261201-0800.csv", 55, true)],
        );
        assert!(sent.iter().any(|l| l.starts_with("vfs rm")));
        assert!(!r.available);
        assert_eq!(r.note.as_deref(), Some("Verbindung verloren"));
        assert!(r.removed.is_empty() && r.fetched.is_empty() && r.failed.is_empty());
    }

    #[test]
    fn fetch_sends_nothing_with_metrics_or_xse() {
        let card = Card::new(vec![
            ("20261201-0800.csv", "55", BODY_A),
            ("20261202-0800.csv", "33", BODY_B),
        ]);
        let (_, sent) = run(&card, &[lf("20261201-0800.csv", 55, true)]);
        let all = sent.join("\n");
        assert!(!all.contains("metrics"));
        assert!(!all.contains("xse"));
        assert!(!all.contains("obdii"));
    }

    #[test]
    fn second_stage_wait_follows_the_plan() {
        assert_eq!(charge_second_wait(0, 0), Duration::from_secs(20));
        assert_eq!(charge_second_wait(5, 0), Duration::from_secs(95));
        assert_eq!(charge_second_wait(2, 3), Duration::from_secs(56));
        assert_eq!(charge_total(2, 3), SPEED_WAIT + Duration::from_secs(56));
    }

    #[test]
    fn stage_two_is_announced_with_the_planned_wait() {
        let card = Card::new(vec![
            ("20261201-0800.csv", "55", BODY_A),
            ("20261202-0800.csv", "33", BODY_B),
        ]);
        let mut sent = Vec::new();
        let inner = fake_card(&card, &mut sent);
        let mut waits = Vec::new();
        let _ = charge_fetch_with(
            |first: &str, next: &mut NextStage<'_>| {
                inner(first, &mut |out: &str| {
                    let st = next(out);
                    if let Stage::More(_, w) = &st {
                        waits.push(*w);
                    }
                    st
                })
            },
            &[lf("20261201-0800.csv", 55, true)],
        );
        // Ein rm und ein cat: 20 + 15 + 2 s.
        assert_eq!(waits, [Duration::from_secs(37)]);
    }

    #[test]
    fn report_names_copies_that_do_not_match_the_listed_size() {
        let card = Card::new(vec![("20261201-0800.csv", "40", BODY_A)]);
        let (r, sent) = run(&card, &[lf("20261201-0800.csv", 55, true)]);
        assert_eq!(r.mismatch, ["20261201-0800.csv"]);
        assert!(r.removed.is_empty() && r.fetched.is_empty() && r.failed.is_empty());
        assert!(sent
            .iter()
            .all(|l| !l.starts_with("vfs rm") && !l.starts_with("vfs cat")));
    }

    const FULL: &str = include_str!("../testdata/charge_complete.csv");
    const OPEN: &str = include_str!("../testdata/charge_nocells.csv");

    /// Anzeige der Groesse wie `vfs ls`: Byte, ab 1 KB mit einer Nachkommastelle in k.
    fn shown(len: usize) -> &'static str {
        let t = if len < 1024 {
            len.to_string()
        } else {
            format!("{:.1}k", len as f64 / 1024.0)
        };
        Box::leak(t.into_boxed_str())
    }

    /// Die lokale Ablage der App, wie ladung.rs sie aus dem Gespeicherten aufbaut.
    fn stored(f: &FetchedFile) -> LocalFile {
        let sess = crate::charge::parse_session(&f.name, &f.text);
        let closed = sess.closed.is_some();
        LocalFile {
            name: f.name.clone(),
            bytes: f.text.len() as u64,
            closed,
            final_copy: closed || f.final_copy,
            clean: sess.format == 1 && sess.problems.is_empty(),
        }
    }

    #[test]
    fn round_trip_fetch_store_then_remove_on_the_second_run() {
        let card = Card::new(vec![
            ("20261205-1000.csv", shown(FULL.len()), FULL),
            ("20261206-0900.csv", shown(OPEN.len()), OPEN),
        ]);
        let (first, sent) = run(&card, &[]);
        assert!(sent.iter().all(|l| !l.starts_with("vfs rm")));
        assert_eq!(first.fetched.len(), 2);
        assert_eq!(first.fetched[0].text, FULL);
        assert_eq!(first.fetched[1].text, OPEN);
        let local: Vec<LocalFile> = first.fetched.iter().map(stored).collect();
        assert!(local[0].closed && local[0].clean);
        let (second, sent) = run(&card, &local);
        assert_eq!(second.removed, ["20261205-1000.csv"]);
        assert!(sent.contains(&format!("vfs rm {CHARGE_DIR}20261205-1000.csv")));
        assert!(!sent.contains(&format!("vfs rm {CHARGE_DIR}20261206-0900.csv")));
        assert!(second.mismatch.is_empty() && second.failed.is_empty());
    }

    #[test]
    fn round_trip_with_wrong_size_never_removes() {
        // Die Karte listet mehr Byte, als der Inhalt hat (abgeschnitten uebertragen).
        let longer = shown(FULL.len() + 400);
        let card = Card::new(vec![("20261205-1000.csv", longer, FULL)]);
        let (first, _) = run(&card, &[]);
        let local: Vec<LocalFile> = first.fetched.iter().map(stored).collect();
        let (second, sent) = run(&card, &local);
        assert!(second.removed.is_empty());
        assert!(sent.iter().all(|l| !l.starts_with("vfs rm")));
        // Gelistet groesser: neu geholt statt still uebergangen.
        assert_eq!(second.fetched.len(), 1);
        // Gelistet kleiner als die lokale Kopie: nicht loeschen, melden.
        let card = Card::new(vec![("20261205-1000.csv", shown(FULL.len() - 400), FULL)]);
        let (third, sent) = run(&card, &local);
        assert_eq!(third.mismatch, ["20261205-1000.csv"]);
        assert!(sent.iter().all(|l| !l.starts_with("vfs rm")));
    }

    #[test]
    fn split_cat_accepts_a_file_that_starts_with_a_lost_line() {
        let body = "L,1796520660,2\nK,1,1.1,type2,standard,12\nM,1,40\n";
        let out = cat_out(&[("20261201-0800.csv", body)]);
        let got = split_cat(&out, &[s("20261201-0800.csv")]);
        assert_eq!(got[0].1.as_deref(), Some(body));
        let bad = cat_out(&[("20261201-0800.csv", "Error: VFS file cannot be opened\n")]);
        assert_eq!(split_cat(&bad, &[s("20261201-0800.csv")])[0].1, None);
    }
}
