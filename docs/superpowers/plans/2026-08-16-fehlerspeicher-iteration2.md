# Fehlerspeicher-Tool Iteration 2 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Alle 8 direkt erreichbaren Steuergeraete auslesen (inkl. KWP2000-Karosseriemodule) und die Reifendruecke anzeigen.

**Architecture:** Der webkit-freie Core-Crate (`app/core`) bekommt Protokoll-Kennzeichnung, einen KWP-DTC-Parser und einen `tpms status`-Parser (alles unit-getestet ohne WebKit). Die Tauri-Crate (`app/src-tauri`) verzweigt den Lesepfad nach Protokoll und bekommt ein neues Command. Das SvelteKit-Frontend zeigt KWP-Fehler mit Rohstatus und eine neue Reifendruck-Karte.

**Tech Stack:** Rust (core + Tauri 2), SvelteKit 2 / Svelte 5, serde. OVMS ueber System-SSH (sshpass).

## Global Constraints

- KEINE Geviertstriche oder Halbgeviertstriche als Satz- oder Gedankentrenner in sichtbaren Texten, Code oder Kommentaren; nur Punkt/Komma/Doppelpunkt/Klammern. Echte Zahlenbereiche (etwa 8 bis 12) ausgenommen.
- Sichtbare Oberflaechentexte mit ECHTEN Umlauten (ä/ö/ü/ß).
- Rohdaten immer anzeigen (graceful degradation): ein fehlender/falscher Klartext darf die Anzeige nie verschlechtern.
- Farbvariablen (CSS-Tokens) nie doppelt belegen; neue Zustaende nutzen bestehende Tokens (--ok, --danger, --warn, --muted).
- Core-Crate baut/testet OHNE WebKit; Tauri-Crate braucht webkit2gtk-4.1 (auf dem Entwicklungsrechner vorhanden).

**Verifikations-Kommandos (je nach Ebene):**
- Core: `cd ~/tpms/sternwarte-451/app/core && cargo test` und `cargo clippy -- -D warnings`
- Tauri: `cd ~/tpms/sternwarte-451/app/src-tauri && cargo build`
- Frontend: `cd ~/tpms/sternwarte-451/app && npm run build` (svelte-check + Bundle)

---

## File Structure

- `app/core/data/ecus.json` : ECU-Liste, neues Feld `protocol`, 5 neue Eintraege (Task 1)
- `app/core/src/data.rs` : `Protocol`-Enum, `Ecu.protocol`, Test auf 8 (Task 1)
- `app/core/src/dtc.rs` : `DtcStatus: Default`, `DecodedKwpDtc`, `parse_kwp_dtc_response` (Task 2)
- `app/core/src/ovms.rs` : TPMS-Typen + `parse_tpms_status` + `run_ovms`-Refactor + `tpms_status` (Task 3)
- `app/src-tauri/src/commands.rs` : `FaultOut` erweitern, KWP-Lesezweig in `read_all` (Task 4); `tyre_pressures`-Command (Task 5)
- `app/src-tauri/src/main.rs` : `tyre_pressures` registrieren (Task 5)
- `app/src/lib/types.ts`, `app/src/lib/api.ts` : TS-Typen + API (Task 6)
- `app/src/lib/components/FaultRow.svelte` : KWP-Zweig (Task 6)
- `app/src/lib/components/TyreCard.svelte` : neu (Task 6)
- `app/src/lib/components/EcuCard.svelte` : neue Icons (Task 6)
- `app/src/routes/+page.svelte` : Reifendruck-Knopf + Karte (Task 6)

---

### Task 1: ECU-Liste auf 8 Module mit Protokoll-Feld

**Files:**
- Modify: `app/core/data/ecus.json`
- Modify: `app/core/src/data.rs`
- Test: `app/core/src/data.rs` (inline `#[cfg(test)]`)

**Interfaces:**
- Produces: `data::Protocol` (Enum `Uds`|`Kwp`), `data::Ecu.protocol: Protocol`. `ecus()` liefert 8 Eintraege.

- [ ] **Step 1: Test anpassen (schlaegt fehl)** in `app/core/src/data.rs`, ersetze den Body von `ecus_loaded`:

```rust
    #[test]
    fn ecus_loaded() {
        let e = ecus();
        assert_eq!(e.len(), 8);
        for (needle, tx, rx, proto) in [
            ("BMS", 0x7E7u16, 0x7EFu16, Protocol::Uds),
            ("CEPC", 0x7E5, 0x7ED, Protocol::Uds),
            ("Inverter", 0x7E6, 0x7EE, Protocol::Uds),
            ("NLG6", 0x61A, 0x483, Protocol::Uds),
            ("Telematik", 0x75A, 0x4AB, Protocol::Uds),
            ("Kombiinstrument", 0x782, 0x783, Protocol::Kwp),
            ("Schalthebel", 0x788, 0x789, Protocol::Kwp),
            ("Klima", 0x7A2, 0x7A3, Protocol::Kwp),
        ] {
            let ecu = e
                .iter()
                .find(|x| x.name.contains(needle))
                .unwrap_or_else(|| panic!("{needle} fehlt"));
            assert_eq!((ecu.tx, ecu.rx), (tx, rx), "Adresse fuer {needle} falsch");
            assert_eq!(ecu.protocol, proto, "Protokoll fuer {needle} falsch");
        }
    }
```

- [ ] **Step 2: Test laufen lassen, muss fehlschlagen**

Run: `cd ~/tpms/sternwarte-451/app/core && cargo test data::tests::ecus_loaded`
Expected: FAIL (Protocol unbekannt, len != 8)

- [ ] **Step 3: `Protocol`-Enum + Feld in `data.rs`.** Ersetze den `EcuRaw`/`Ecu`-Block und `hex16`-Mapping:

```rust
#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Protocol {
    Uds,
    Kwp,
}

#[derive(Deserialize)]
struct EcuRaw {
    name: String,
    icon: String,
    tx: String,
    rx: String,
    note: String,
    protocol: Protocol,
}

pub struct Ecu {
    pub name: String,
    pub icon: String,
    pub tx: u16,
    pub rx: u16,
    pub note: String,
    pub protocol: Protocol,
}
```

Und in `ecus()` das Mapping um `protocol: r.protocol` ergaenzen:

```rust
        .map(|r| Ecu {
            name: r.name,
            icon: r.icon,
            tx: hex16(&r.tx),
            rx: hex16(&r.rx),
            note: r.note,
            protocol: r.protocol,
        })
```

- [ ] **Step 4: `ecus.json` ersetzen** (`app/core/data/ecus.json`):

```json
[
  { "name": "Batterie (BMS)",     "icon": "battery",  "tx": "0x7E7", "rx": "0x7EF", "note": "Hochvolt-Batterie",     "protocol": "uds" },
  { "name": "Antrieb (CEPC)",     "icon": "gear",     "tx": "0x7E5", "rx": "0x7ED", "note": "Antriebssteuerung",     "protocol": "uds" },
  { "name": "Drive Inverter",     "icon": "gear",     "tx": "0x7E6", "rx": "0x7EE", "note": "Leistungselektronik",   "protocol": "uds" },
  { "name": "Ladegeraet (NLG6)",  "icon": "plug",     "tx": "0x61A", "rx": "0x483", "note": "Onboard-Lader",         "protocol": "uds" },
  { "name": "Telematik (KOM)",    "icon": "radio",    "tx": "0x75A", "rx": "0x4AB", "note": "Kommunikationsmodul",   "protocol": "uds" },
  { "name": "Kombiinstrument",    "icon": "gauge",    "tx": "0x782", "rx": "0x783", "note": "Anzeigeinstrument",     "protocol": "kwp" },
  { "name": "Schalthebel",        "icon": "shift",    "tx": "0x788", "rx": "0x789", "note": "Waehlhebel",            "protocol": "kwp" },
  { "name": "Klimaregelung",      "icon": "climate",  "tx": "0x7A2", "rx": "0x7A3", "note": "Klimasteuerung",        "protocol": "kwp" }
]
```

- [ ] **Step 5: Tests + clippy gruen**

Run: `cd ~/tpms/sternwarte-451/app/core && cargo test && cargo clippy -- -D warnings`
Expected: PASS (alle Tests, kein clippy-Warning)

- [ ] **Step 6: Commit**

```bash
cd ~/tpms/sternwarte-451
git add app/core/data/ecus.json app/core/src/data.rs
git commit -m "feat(core): ECU-Liste auf 8 Module mit Protokoll-Feld (UDS/KWP)"
```

---

### Task 2: KWP2000-DTC-Parser

**Files:**
- Modify: `app/core/src/dtc.rs`
- Test: `app/core/src/dtc.rs` (inline `#[cfg(test)]`)

**Interfaces:**
- Consumes: `dtc::decode_dtc_code(u8, u8) -> String` (vorhanden).
- Produces: `dtc::DecodedKwpDtc { display: String, status_raw: u8 }`, `dtc::parse_kwp_dtc_response(&[u8]) -> Vec<DecodedKwpDtc>`. `DtcStatus` bekommt `Default`.

- [ ] **Step 1: Failing tests** ans Ende des `#[cfg(test)] mod tests` in `app/core/src/dtc.rs` (vor der schliessenden `}`):

```rust
    #[test]
    fn kwp_parse_two() {
        // numberOfDTC=2, dann 2x [DTC-Hi, DTC-Lo, statusOfDTC] (ISO 14230-3).
        let bytes = [0x02, 0x01, 0x43, 0x20, 0x84, 0x15, 0x40];
        let d = parse_kwp_dtc_response(&bytes);
        assert_eq!(d.len(), 2);
        assert_eq!(d[0].display, "P0143");
        assert_eq!(d[0].status_raw, 0x20);
        assert_eq!(d[1].display, "B0415");
        assert_eq!(d[1].status_raw, 0x40);
    }
    #[test]
    fn kwp_parse_empty() {
        // numberOfDTC=0 -> keine Records; und ganz leer -> kein Panic.
        assert_eq!(parse_kwp_dtc_response(&[0x00]).len(), 0);
        assert_eq!(parse_kwp_dtc_response(&[]).len(), 0);
    }
    #[test]
    fn dtc_status_default_all_false() {
        let s = DtcStatus::default();
        assert!(!s.confirmed && !s.pending && !s.warning_indicator);
    }
```

- [ ] **Step 2: Tests laufen lassen, muessen fehlschlagen**

Run: `cd ~/tpms/sternwarte-451/app/core && cargo test dtc::tests::kwp`
Expected: FAIL (parse_kwp_dtc_response/DecodedKwpDtc unbekannt)

- [ ] **Step 3: `Default` auf `DtcStatus`.** In der Derive-Zeile von `DtcStatus` `Default` ergaenzen:

```rust
#[derive(serde::Serialize, Clone, Debug, PartialEq, Default)]
pub struct DtcStatus {
```

- [ ] **Step 4: KWP-Typ + Parser.** Direkt hinter `parse_dtc_response` einfuegen:

```rust
#[derive(serde::Serialize, Clone, Debug)]
pub struct DecodedKwpDtc {
    pub display: String,
    pub status_raw: u8,
}

/// KWP2000 (ISO 14230-3) Antwort von readDTCByStatus, wie vom OVMS geliefert
/// (Response-SID 0x58 abgestreift): bytes[0] = numberOfDTC, danach je Fehler
/// 3 Byte (DTC-High, DTC-Low, statusOfDTC). Der 2-Byte-DTC wird nach SAE J2012
/// dekodiert (ohne Failure-Type-Byte, also ohne -XX). Das statusOfDTC-Byte ist
/// herstellerspezifisch und wird ROH uebernommen.
pub fn parse_kwp_dtc_response(bytes: &[u8]) -> Vec<DecodedKwpDtc> {
    if bytes.is_empty() {
        return Vec::new();
    }
    bytes[1..]
        .chunks_exact(3)
        .map(|c| DecodedKwpDtc {
            display: decode_dtc_code(c[0], c[1]),
            status_raw: c[2],
        })
        .collect()
}
```

- [ ] **Step 5: Tests + clippy gruen**

Run: `cd ~/tpms/sternwarte-451/app/core && cargo test && cargo clippy -- -D warnings`
Expected: PASS

- [ ] **Step 6: Commit**

```bash
cd ~/tpms/sternwarte-451
git add app/core/src/dtc.rs
git commit -m "feat(core): KWP2000-DTC-Parser (2-Byte SAE J2012, Rohstatus)"
```

---

### Task 3: TPMS-Status im Core (Typen, Parser, Transport)

**Files:**
- Modify: `app/core/src/ovms.rs`
- Test: `app/core/src/ovms.rs` (inline `#[cfg(test)]`)

**Interfaces:**
- Produces: `ovms::TyreAlert` (`Ok`|`Warn`), `ovms::Wheel { label: String, bar: Option<f32>, alert: TyreAlert }`, `ovms::TpmsReport { available: bool, wheels: Vec<Wheel> }`, `ovms::parse_tpms_status(&str) -> TpmsReport`, `ovms::tpms_status(&OvmsConfig) -> TpmsReport`.
- Interne Umstellung: privater Helper `run_ovms(&OvmsConfig, &str) -> Result<String, String>`, `request` nutzt ihn (Verhalten unveraendert).

- [ ] **Step 1: Failing tests** ans Ende des `#[cfg(test)] mod tests` in `app/core/src/ovms.rs`:

```rust
    #[test]
    fn tpms_parse_real() {
        // Reale `tpms status`-Ausgabe (14.08.).
        let out = "TPMS status              FL       FR       RL       RR\n\
                   Alert level.....:        OK    ALERT    ALERT    ALERT\n\
                   Pressure...[bar]:       2.4      2.4      2.4      2.4\n";
        let r = parse_tpms_status(out);
        assert!(r.available);
        assert_eq!(r.wheels.len(), 4);
        assert_eq!(r.wheels[0].label, "FL");
        assert_eq!(r.wheels[0].alert, TyreAlert::Ok);
        assert_eq!(r.wheels[1].alert, TyreAlert::Warn);
        assert_eq!(r.wheels[0].bar, Some(2.4));
    }
    #[test]
    fn tpms_parse_nodata() {
        let out = "TPMS status: no data available, try switching the vehicle on\n";
        let r = parse_tpms_status(out);
        assert!(!r.available);
        assert_eq!(r.wheels.len(), 4);
        assert!(r.wheels[0].bar.is_none());
    }
```

- [ ] **Step 2: Tests laufen lassen, muessen fehlschlagen**

Run: `cd ~/tpms/sternwarte-451/app/core && cargo test ovms::tests::tpms`
Expected: FAIL (parse_tpms_status/TyreAlert unbekannt)

- [ ] **Step 3: TPMS-Typen + Parser.** Am Ende von `app/core/src/ovms.rs` (vor `#[cfg(test)]`) einfuegen:

```rust
#[derive(serde::Serialize, Clone, Debug, PartialEq)]
pub enum TyreAlert {
    Ok,
    Warn,
}

#[derive(serde::Serialize, Clone, Debug)]
pub struct Wheel {
    pub label: String,
    pub bar: Option<f32>,
    pub alert: TyreAlert,
}

#[derive(serde::Serialize, Clone, Debug)]
pub struct TpmsReport {
    pub available: bool,
    pub wheels: Vec<Wheel>,
}

/// Parst die Ausgabe von `tpms status` (Zeilen "Alert level..." und "Pressure...").
/// Reihenfolge FL, FR, RL, RR. Ohne Druckdaten (Auto schlaeft) -> available=false.
pub fn parse_tpms_status(out: &str) -> TpmsReport {
    let labels = ["FL", "FR", "RL", "RR"];
    let mut alerts: Vec<TyreAlert> = Vec::new();
    let mut bars: Vec<Option<f32>> = Vec::new();
    for line in out.lines() {
        let l = line.to_lowercase();
        if l.contains("alert") {
            alerts = line
                .split_whitespace()
                .filter(|t| *t == "OK" || *t == "ALERT")
                .map(|t| if t == "ALERT" { TyreAlert::Warn } else { TyreAlert::Ok })
                .collect();
        } else if l.contains("pressure") {
            bars = line
                .split_whitespace()
                .filter_map(|t| t.parse::<f32>().ok())
                .map(Some)
                .collect();
        }
    }
    let available = bars.len() == 4;
    let wheels = (0..4)
        .map(|i| Wheel {
            label: labels[i].to_string(),
            bar: bars.get(i).copied().flatten(),
            alert: alerts.get(i).cloned().unwrap_or(TyreAlert::Ok),
        })
        .collect();
    TpmsReport { available, wheels }
}
```

- [ ] **Step 4: Transport-Refactor + `tpms_status`.** Ersetze die vorhandene `request`-Funktion durch den Helper + `request` + `tpms_status`:

```rust
fn run_ovms(cfg: &OvmsConfig, command: &str) -> Result<String, String> {
    let out = Command::new("sshpass")
        .args(["-p", &cfg.password, "ssh"])
        .args(LEGACY)
        .arg(format!("ovms@{}", cfg.host))
        .arg(command)
        .output()
        .map_err(|e| format!("ssh nicht ausfuehrbar: {e}"))?;
    Ok(format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    ))
}

pub fn request(cfg: &OvmsConfig, tx: u16, rx: u16, req_hex: &str) -> OvmsResult {
    let cmd = format!("obdii can1 request device {:X} {:X} {}", tx, rx, req_hex);
    match run_ovms(cfg, &cmd) {
        Ok(s) => parse_ovms_output(&s),
        Err(e) => OvmsResult::SshError(e),
    }
}

pub fn tpms_status(cfg: &OvmsConfig) -> TpmsReport {
    match run_ovms(cfg, "tpms status") {
        Ok(s) => parse_tpms_status(&s),
        Err(_) => parse_tpms_status(""),
    }
}
```

- [ ] **Step 5: Tests + clippy gruen** (auch die bestehenden ovms-Tests muessen weiter gruen sein)

Run: `cd ~/tpms/sternwarte-451/app/core && cargo test && cargo clippy -- -D warnings`
Expected: PASS

- [ ] **Step 6: Commit**

```bash
cd ~/tpms/sternwarte-451
git add app/core/src/ovms.rs
git commit -m "feat(core): tpms-status-Parser + Transport-Refactor (run_ovms)"
```

---

### Task 4: KWP-Lesezweig + FaultOut-Erweiterung (Tauri)

**Files:**
- Modify: `app/src-tauri/src/commands.rs`

**Interfaces:**
- Consumes: `data::Protocol`, `dtc::parse_kwp_dtc_response`, `dtc::DecodedKwpDtc`, `dtc::DtcStatus::default()`.
- Produces: `FaultOut` mit zusaetzlich `is_kwp: bool`, `status_raw: u8`.

- [ ] **Step 1: `FaultOut` erweitern.** Ersetze die `FaultOut`-Struct in `app/src-tauri/src/commands.rs`:

```rust
#[derive(Serialize)]
pub struct FaultOut {
    pub display: String,
    pub failure_type: u8,
    pub status: dtc::DtcStatus,
    pub description: Option<String>,
    pub is_generic: bool,
    pub is_kwp: bool,
    pub status_raw: u8,
}
```

- [ ] **Step 2: `to_fault` (UDS) um die neuen Felder ergaenzen** und einen KWP-Mapper hinzufuegen. Ersetze `to_fault`:

```rust
fn to_fault(d: dtc::DecodedDtc) -> FaultOut {
    let code = d.display.split('-').next().unwrap_or("").to_string();
    let description = data::generic_desc(&code);
    let is_generic = description.is_some();
    FaultOut {
        display: d.display,
        failure_type: d.failure_type,
        status: d.status,
        description,
        is_generic,
        is_kwp: false,
        status_raw: 0,
    }
}

fn to_fault_kwp(d: dtc::DecodedKwpDtc) -> FaultOut {
    let description = data::generic_desc(&d.display);
    let is_generic = description.is_some();
    FaultOut {
        display: d.display,
        failure_type: 0,
        status: dtc::DtcStatus::default(),
        description,
        is_generic,
        is_kwp: true,
        status_raw: d.status_raw,
    }
}
```

- [ ] **Step 3: `read_all` nach Protokoll verzweigen.** Ersetze in `read_all` den `.map(|e| { ... })`-Body ab der `let (state, faults) = ...`-Zeile bis zum Ende des `EcuReport`-Blocks:

```rust
        .map(|e| {
            // Beide Protokolle lesen die GESPEICHERTEN Fehler:
            // UDS -> 190208 (Statusmaske 0x08 = bestaetigt).
            // KWP -> 1081 (Session) dann 1802FF00 (stored DTCs, ISO 14230-3).
            let (state, faults) = match e.protocol {
                data::Protocol::Uds => match ovms::request(&cfg, e.tx, e.rx, "190208") {
                    ovms::OvmsResult::Data(b) => {
                        let dtcs = dtc::parse_dtc_response(&b);
                        if dtcs.is_empty() {
                            (EcuState::Ok, vec![])
                        } else {
                            (EcuState::Faults, dtcs.into_iter().map(to_fault).collect())
                        }
                    }
                    ovms::OvmsResult::BusAsleep => (EcuState::Asleep, vec![]),
                    ovms::OvmsResult::NoResponse => (EcuState::NoResponse, vec![]),
                    ovms::OvmsResult::Nrc(n) => (EcuState::Nrc(n), vec![]),
                    ovms::OvmsResult::SshError(m) => (EcuState::Error(m), vec![]),
                },
                data::Protocol::Kwp => {
                    // Session wecken (Antwort dient nur zum Aufwecken, Ergebnis egal).
                    let _ = ovms::request(&cfg, e.tx, e.rx, "1081");
                    match ovms::request(&cfg, e.tx, e.rx, "1802FF00") {
                        ovms::OvmsResult::Data(b) => {
                            let dtcs = dtc::parse_kwp_dtc_response(&b);
                            if dtcs.is_empty() {
                                (EcuState::Ok, vec![])
                            } else {
                                (EcuState::Faults, dtcs.into_iter().map(to_fault_kwp).collect())
                            }
                        }
                        ovms::OvmsResult::BusAsleep => (EcuState::Asleep, vec![]),
                        ovms::OvmsResult::NoResponse => (EcuState::NoResponse, vec![]),
                        ovms::OvmsResult::Nrc(n) => (EcuState::Nrc(n), vec![]),
                        ovms::OvmsResult::SshError(m) => (EcuState::Error(m), vec![]),
                    }
                }
            };
            EcuReport {
                name: e.name,
                icon: e.icon,
                address: format!("0x{:X} / 0x{:X}", e.tx, e.rx),
                state,
                faults,
            }
        })
```

- [ ] **Step 4: Tauri-Crate baut**

Run: `cd ~/tpms/sternwarte-451/app/src-tauri && cargo build 2>&1 | tail -5`
Expected: `Finished` ohne Fehler

- [ ] **Step 5: Commit**

```bash
cd ~/tpms/sternwarte-451
git add app/src-tauri/src/commands.rs
git commit -m "feat(tauri): KWP-Lesezweig in read_all + FaultOut Rohstatus/is_kwp"
```

---

### Task 5: Reifendruck-Command (Tauri)

**Files:**
- Modify: `app/src-tauri/src/commands.rs`
- Modify: `app/src-tauri/src/main.rs`

**Interfaces:**
- Consumes: `ovms::tpms_status(&OvmsConfig) -> TpmsReport`.
- Produces: Tauri-Command `tyre_pressures(host, password) -> ovms::TpmsReport`.

- [ ] **Step 1: Command hinzufuegen.** In `app/src-tauri/src/commands.rs` unter `test_connection` anhaengen:

```rust
#[tauri::command]
pub fn tyre_pressures(host: String, password: String) -> ovms::TpmsReport {
    let cfg = ovms::OvmsConfig { host, password };
    ovms::tpms_status(&cfg)
}
```

- [ ] **Step 2: Command registrieren.** In `app/src-tauri/src/main.rs` die `generate_handler!`-Liste um `commands::tyre_pressures` erweitern:

```rust
        .invoke_handler(tauri::generate_handler![
            commands::read_all,
            commands::test_connection,
            commands::tyre_pressures,
            config::load_config,
            config::save_config
        ])
```

- [ ] **Step 3: Tauri-Crate baut**

Run: `cd ~/tpms/sternwarte-451/app/src-tauri && cargo build 2>&1 | tail -5`
Expected: `Finished` ohne Fehler

- [ ] **Step 4: Commit**

```bash
cd ~/tpms/sternwarte-451
git add app/src-tauri/src/commands.rs app/src-tauri/src/main.rs
git commit -m "feat(tauri): tyre_pressures-Command (tpms status)"
```

---

### Task 6: Frontend (KWP-Anzeige + Reifendruck-Karte)

**Files:**
- Modify: `app/src/lib/types.ts`
- Modify: `app/src/lib/api.ts`
- Modify: `app/src/lib/components/FaultRow.svelte`
- Create: `app/src/lib/components/TyreCard.svelte`
- Modify: `app/src/lib/components/EcuCard.svelte`
- Modify: `app/src/routes/+page.svelte`

**Interfaces:**
- Consumes: Backend-Typen `Fault` (+ `is_kwp`, `status_raw`), `TyreReport`; Command `tyre_pressures`.

- [ ] **Step 1: TS-Typen.** Ersetze in `app/src/lib/types.ts` das `Fault`-Interface und ergaenze die TPMS-Typen am Dateiende:

```ts
export interface Fault {
  display: string; failure_type: number; status: DtcStatus;
  description: string | null; is_generic: boolean;
  is_kwp: boolean; status_raw: number;
}
```

```ts
export type TyreAlert = 'Ok' | 'Warn';
export interface Wheel { label: string; bar: number | null; alert: TyreAlert; }
export interface TyreReport { available: boolean; wheels: Wheel[]; }
```

- [ ] **Step 2: API.** Ersetze `app/src/lib/api.ts`:

```ts
import { invoke } from '@tauri-apps/api/core';
import type { EcuReport, TyreReport } from './types';
export const api = {
  readAll: (host: string, password: string) => invoke<EcuReport[]>('read_all', { host, password }),
  testConnection: (host: string, password: string) => invoke<boolean>('test_connection', { host, password }),
  tyrePressures: (host: string, password: string) => invoke<TyreReport>('tyre_pressures', { host, password }),
};
```

- [ ] **Step 3: FaultRow KWP-Zweig.** Ersetze in `app/src/lib/components/FaultRow.svelte` den `<div class="chips">`-Block:

```svelte
  <div class="chips">
    {#if fault.is_kwp}
      <span class="chip kwp" title="KWP2000, Statusbits am Auto noch zu verifizieren">KWP</span>
      <span class="chip">Status {fault.status_raw.toString(16).toUpperCase().padStart(2, '0')}</span>
    {:else}
      {#if fault.status.confirmed}<span class="chip conf">bestätigt</span>{/if}
      {#if fault.status.pending}<span class="chip">sporadisch</span>{/if}
      {#if fault.status.warning_indicator}<span class="chip warn">Warnlampe an</span>{/if}
      <span class="chip">Fehlerart {fault.failure_type.toString(16).toUpperCase().padStart(2, '0')}</span>
    {/if}
  </div>
```

Und im `<style>` eine Regel fuer `.chip.kwp` ergaenzen (bestehendes Token wiederverwenden):

```css
  .chip.kwp { background: #eef7f5; color: var(--muted); }
```

- [ ] **Step 4: TyreCard-Komponente.** Neue Datei `app/src/lib/components/TyreCard.svelte`:

```svelte
<script lang="ts">
  import type { TyreReport } from '../types';
  let { report }: { report: TyreReport } = $props();
</script>
<div class="tyre">
  <div class="head">
    <span class="ic">🛞</span>
    <div class="nm">Reifendruck</div>
    {#if !report.available}<span class="pill sleep">keine aktuellen Daten (Auto wach?)</span>{/if}
  </div>
  <div class="grid">
    {#each report.wheels as w}
      <div class="wheel {w.alert === 'Warn' ? 'warn' : 'ok'}">
        <div class="lbl">{w.label}</div>
        <div class="val">{w.bar !== null ? w.bar.toFixed(1) + ' bar' : 'n.v.'}</div>
      </div>
    {/each}
  </div>
</div>
<style>
  .tyre { background: var(--card); border: 1px solid var(--border); border-radius: var(--radius); padding: 12px 14px; box-shadow: var(--shadow); }
  .head { display: flex; align-items: center; gap: 10px; }
  .ic { width: 30px; height: 30px; border-radius: 9px; background: #f1f5fb; display: flex; align-items: center; justify-content: center; font-size: 16px; }
  .nm { font-weight: 700; font-size: 14px; }
  .pill { margin-left: auto; font-size: 11px; font-weight: 700; padding: 3px 10px; border-radius: 20px; background: #eef1f6; color: var(--muted); }
  .grid { display: grid; grid-template-columns: 1fr 1fr; gap: 8px; margin-top: 10px; }
  .wheel { border: 1px solid var(--border); border-radius: 10px; padding: 8px 10px; display: flex; justify-content: space-between; align-items: baseline; }
  .wheel .lbl { font-size: 12px; color: var(--muted); font-weight: 700; }
  .wheel .val { font-family: var(--mono); font-weight: 800; font-size: 15px; }
  .wheel.warn { background: #fdeef0; border-color: #f6cfd6; }
  .wheel.warn .val { color: var(--danger); }
  .wheel.ok .val { color: var(--ok); }
</style>
```

- [ ] **Step 5: EcuCard-Icons.** In `app/src/lib/components/EcuCard.svelte` die `icons`-Map ergaenzen:

```ts
  const icons: Record<string,string> = { battery: '🔋', gear: '⚙️', plug: '🔌', tyre: '🛞', radio: '📻', gauge: '🎛️', shift: '🕹️', climate: '❄️' };
```

- [ ] **Step 6: +page mit Reifendruck-Knopf + Karte.** In `app/src/routes/+page.svelte`:

Import ergaenzen (bei den anderen Component-Imports):

```svelte
  import TyreCard from '../lib/components/TyreCard.svelte';
  import type { EcuReport, TyreReport } from '../lib/types';
```

State + Funktion (bei den anderen `$state`/`async function`):

```svelte
  let tyre = $state<TyreReport | null>(null);
  async function readTyres() {
    if (!c.password) { settingsOpen = true; return; }
    tyre = await api.tyrePressures(c.host, c.password);
  }
```

Knopf in die `.actions`-Zeile (nach "Fehler auslesen"):

```svelte
  <button class="btn s" onclick={readTyres}>Reifendruck</button>
```

Karte oberhalb der ECU-Liste rendern (vor `<div class="list">`):

```svelte
{#if tyre}<div class="list"><TyreCard report={tyre} /></div>{/if}
```

- [ ] **Step 7: Frontend baut + svelte-check gruen**

Run: `cd ~/tpms/sternwarte-451/app && npm run build 2>&1 | tail -5`
Expected: `Wrote site to "build"`, svelte-check 0 Fehler

- [ ] **Step 8: Commit**

```bash
cd ~/tpms/sternwarte-451
git add app/src/lib/types.ts app/src/lib/api.ts app/src/lib/components/FaultRow.svelte app/src/lib/components/TyreCard.svelte app/src/lib/components/EcuCard.svelte app/src/routes/+page.svelte
git commit -m "feat(ui): KWP-Fehleranzeige (Rohstatus) + Reifendruck-Karte"
```

---

### Task 7: Integration bauen, pruefen, pushen

**Files:** keine Aenderung, nur Verifikation.

- [ ] **Step 1: Gesamter Core-Test + clippy**

Run: `cd ~/tpms/sternwarte-451/app/core && cargo test && cargo clippy -- -D warnings`
Expected: PASS

- [ ] **Step 2: Frontend-Build**

Run: `cd ~/tpms/sternwarte-451/app && npm run build 2>&1 | tail -3`
Expected: `Wrote site to "build"`

- [ ] **Step 3: Ganze App bauen (Linux, der Entwicklungsrechner hat webkit)**

Run: `cd ~/tpms/sternwarte-451/app/src-tauri && cargo build 2>&1 | tail -3`
Expected: `Finished` ohne Fehler

- [ ] **Step 4: Gedankenstrich-Kontrolle in geaenderten Dateien**

Run: `cd ~/tpms/sternwarte-451 && grep -rnP '[\x{2013}\x{2014}]' app/core/src app/src-tauri/src app/src/lib app/src/routes docs/superpowers || echo "keine Gedankenstriche"`
Expected: `keine Gedankenstriche`

- [ ] **Step 5: Push**

```bash
cd ~/tpms/sternwarte-451
git push origin feat/fehlerspeicher-app
```

- [ ] **Step 6: Ledger/Memory-Notiz** (nur lokal): in `.superpowers/sdd/...` bzw. Projekt-Memory vermerken, dass Iteration 2 (8 Module + KWP + Reifendruck) umgesetzt ist und die drei Live-zu-verifizierenden Punkte offen bleiben (KWP-Statusbits, Service/Maske, OEM-Klartext).

## Offene Punkte (nach Umsetzung, am wachen Auto)

- KWP-Statusbyte-Bits real deuten (gestern 0 KWP-Fehler).
- `1802FF00` vs `1800FF00` pro Modul gegenpruefen.
- 8 Module + Reifendruck live gegen das Auto testen.
