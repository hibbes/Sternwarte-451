# Fehlerspeicher-Tool MVP Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Eine Tauri-Desktop-App, die per SSH mit dem OVMS am smart 451 ED redet, den Fehlerspeicher der bekannten Steuergeraete ausliest (`19 02 FF`), die rohen Daimler-DTCs in lesbare `Pxxxx-yy`-Codes plus Status dekodiert und im "C-mit-Comic-Herz"-Look anzeigt.

**Architecture:** Rust-Backend (Tauri commands) macht SSH -> `obdii`-Kommando -> Antwort-Parsing -> DTC-Dekodierung und liefert strukturierte `EcuReport`s. Svelte-Frontend rendert nur. Geteilte JSON-Tabellen (`ecus.json`, `obd_codes.json`) im Backend gebundelt.

**Tech Stack:** Tauri 2, SvelteKit 2 (adapter-static), Svelte 5, Vite 6, Rust (serde, serde_json). Transport ueber System-`ssh` + `sshpass`.

## Global Constraints

- Tauri 2, SvelteKit 2 mit `@sveltejs/adapter-static`, Svelte 5, Vite 6 (gleicher Stack wie ein anderes Projekt des Autors).
- Projektwurzel: `app/` im Repo `sternwarte-451`.
- Tauri-Fenster-Default 1600x1000.
- KEINE nativen Dialoge (kein `window.confirm`, keine Tauri-Dialog-Plugins fuer Bestaetigungen); eigene Svelte-Dialoge.
- Jede CSS-Farbvariable hat nur EINE Rolle.
- In allen sichtbaren Texten keine Geviert-/Halbgeviertstriche als Trenner (Punkt/Komma/Doppelpunkt/Klammern), Ausnahme echte Zahlenbereiche.
- Transport: `sshpass -p <pw> ssh <LEGACY> ovms@<host> "<cmd>"` mit `LEGACY = -o ConnectTimeout=8 -o StrictHostKeyChecking=no -o HostKeyAlgorithms=+ssh-rsa -o PubkeyAcceptedAlgorithms=+ssh-rsa -o KexAlgorithms=+diffie-hellman-group14-sha1`.
- OVMS-Kommando: `obdii can1 request device <TX_HEX> <RX_HEX> <REQUEST_HEX>` (11-bit ISO-TP-Standard). Response fuer `1902FF` beginnt beim StatusAvailabilityMask (OVMS streift `59 02` ab), danach je DTC 4 Byte (3 DTC + 1 Status).
- Fehlercodes: `0xFFFFFFFE` = TX-Failure (Bus schlaeft/falscher Bus), `0xFFFFFFFF` = Timeout (keine ECU an der Adresse), `>0` = UDS-NRC, sonst Daten.
- DTC-Dekodierung (3 Byte B1 B2 B3): Buchstabe = `["P","C","B","U"][(B1>>6)&3]`; Ziffer1 = `(B1>>4)&3`; Ziffer2 = `B1&0x0F` (hex); Ziffer3 = `(B2>>4)&0x0F` (hex); Ziffer4 = `B2&0x0F` (hex); FailureType = B3, angehaengt als `-yy` (Hex, gross, 2-stellig).
- Status-Bits: 0 testFailed, 1 testFailedThisCycle, 2 pending, 3 confirmed, 4 testNotCompletedSinceClear, 5 testFailedSinceClear, 6 testNotCompletedThisCycle, 7 warningIndicator. Anzeige mit der SAM UND-verknuepfen.
- Modul-Passwort und Host nur lokal speichern (Tauri-App-Config-Dir), nie ins Repo, nie loggen.
- Design-Tokens (aus dem freigegebenen Mockup): bg `#f6f8fb`, Karten `#fff`, Text `#1b2a4a`, Akzent `#16b5a6`, Code `#4b3bbd`, Erfolg `#2fb344`, Warnung `#c47f00`, Fehler/Danger `#e5484d`, Rahmen `#e8ecf3`.

---

## File Structure

```
app/
  package.json, svelte.config.js, vite.config.ts, tsconfig.json   # SvelteKit + adapter-static
  src/
    routes/+layout.svelte           # global styles import, window chrome
    routes/+page.svelte             # Hauptbildschirm (state machine, wiring)
    lib/theme.css                   # Design-Tokens (C mit Comic-Herz)
    lib/types.ts                    # EcuReport, Fault, ConnState (mirror der Rust-Typen)
    lib/api.ts                      # typed invoke()-Wrapper
    lib/stores.ts                   # connection config store (persist via Tauri)
    lib/components/ConnectionBar.svelte
    lib/components/SpeechBubble.svelte
    lib/components/EcuCard.svelte
    lib/components/FaultRow.svelte
    lib/components/SettingsDialog.svelte
  src-tauri/
    Cargo.toml, build.rs, tauri.conf.json
    data/ecus.json                  # bekannte Steuergeraete
    data/obd_codes.json             # genormte P0/U0-Beschreibungen
    src/main.rs                     # Tauri entry, register commands
    src/dtc.rs                      # DTC-Decode + Response-Parsing (unit-tested)
    src/ovms.rs                     # SSH-Transport + Output-Parsing (parse unit-tested)
    src/data.rs                     # JSON-Tabellen laden + Lookup (unit-tested)
    src/commands.rs                 # Tauri commands: test_connection, read_all, read_dtcs
```

---

### Task 1: Tauri-2 + SvelteKit-Projekt scaffolden

**Files:**
- Create: `app/package.json`, `app/svelte.config.js`, `app/vite.config.ts`, `app/tsconfig.json`, `app/src/routes/+layout.svelte`, `app/src/routes/+page.svelte`, `app/src-tauri/Cargo.toml`, `app/src-tauri/build.rs`, `app/src-tauri/tauri.conf.json`, `app/src-tauri/src/main.rs`

**Interfaces:**
- Produces: ein lauffaehiges Tauri-Grundgeruest (`cargo tauri dev` oeffnet ein Fenster mit "Sternwarte 451").

- [ ] **Step 1: SvelteKit-Grundgeruest kopieren und anpassen**

Orientiere dich an einem funktionierenden Tauri-2-Projekt fuer die exakten Versionen. `app/package.json`:

```json
{
  "name": "sternwarte-451-fehlerspeicher",
  "private": true,
  "type": "module",
  "scripts": {
    "dev": "vite dev",
    "build": "vite build",
    "tauri": "tauri"
  },
  "devDependencies": {
    "@sveltejs/adapter-static": "^3.0.6",
    "@sveltejs/kit": "^2.9.0",
    "@sveltejs/vite-plugin-svelte": "^5.0.0",
    "@tauri-apps/cli": "^2",
    "svelte": "^5.0.0",
    "svelte-check": "^4.0.0",
    "typescript": "^5",
    "vite": "^6.0.3"
  },
  "dependencies": {
    "@tauri-apps/api": "^2"
  }
}
```

`app/svelte.config.js` (adapter-static, SPA fallback):

```js
import adapter from '@sveltejs/adapter-static';
import { vitePreprocess } from '@sveltejs/vite-plugin-svelte';
export default {
  preprocess: vitePreprocess(),
  kit: { adapter: adapter({ fallback: 'index.html' }) }
};
```

`app/vite.config.ts`:

```ts
import { sveltekit } from '@sveltejs/kit/vite';
import { defineConfig } from 'vite';
export default defineConfig({
  plugins: [sveltekit()],
  clearScreen: false,
  server: { port: 1420, strictPort: true }
});
```

- [ ] **Step 2: Tauri-Backend-Geruest anlegen**

`app/src-tauri/Cargo.toml`:

```toml
[package]
name = "sternwarte-451-fehlerspeicher"
version = "0.1.0"
edition = "2021"

[build-dependencies]
tauri-build = { version = "2", features = [] }

[dependencies]
tauri = { version = "2", features = [] }
serde = { version = "1", features = ["derive"] }
serde_json = "1"

[lib]
name = "app_lib"
crate-type = ["staticlib", "cdylib", "rlib"]
```

`app/src-tauri/build.rs`: `fn main() { tauri_build::build() }`

`app/src-tauri/src/main.rs`:

```rust
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
fn main() {
    tauri::Builder::default()
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
```

`app/src-tauri/tauri.conf.json` (Fenster 1600x1000, Titel):

```json
{
  "productName": "Sternwarte 451 Fehlerspeicher",
  "identifier": "de.sternwarte451.fehlerspeicher",
  "build": { "frontendDist": "../build", "devUrl": "http://localhost:1420", "beforeDevCommand": "npm run dev", "beforeBuildCommand": "npm run build" },
  "app": { "windows": [{ "title": "Sternwarte 451 Fehlerspeicher", "width": 1600, "height": 1000 }] }
}
```

- [ ] **Step 3: Minimales Frontend**

`app/src/routes/+layout.svelte`: `<script>import '../lib/theme.css';</script><slot />` (theme.css kommt in Task 7, hier leer anlegen mit `/* tokens folgen */`).
`app/src/routes/+page.svelte`: `<h1>Sternwarte 451</h1>`

- [ ] **Step 4: Bauen und Fenster oeffnen**

Run: `cd app && npm install && npm run tauri dev`
Expected: Ein Fenster 1600x1000 mit Titel "Sternwarte 451 Fehlerspeicher" und der Ueberschrift.

- [ ] **Step 5: Commit**

```bash
cd ~/tpms/sternwarte-451
git add app/
git commit -m "feat(app): Tauri 2 + SvelteKit Grundgeruest"
```

---

### Task 2: DTC-Code-Dekodierung (Rust, unit-tested)

**Files:**
- Create: `app/src-tauri/src/dtc.rs`
- Modify: `app/src-tauri/src/main.rs` (mod dtc;)

**Interfaces:**
- Produces: `pub fn decode_dtc_code(b1: u8, b2: u8) -> String` (z.B. "P0123"); `pub fn format_dtc(b1: u8, b2: u8, b3: u8) -> String` (z.B. "P0123-00").

- [ ] **Step 1: Failing test**

In `app/src-tauri/src/dtc.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dtc_code_p0123() {
        assert_eq!(decode_dtc_code(0x01, 0x23), "P0123");
    }
    #[test]
    fn dtc_code_categories() {
        assert_eq!(decode_dtc_code(0x00, 0x00), "P0000");
        assert_eq!(decode_dtc_code(0x41, 0x24), "C0124"); // 0x41 = 0b01000001 -> C, 0,1 ; B2=0x24 -> 2,4
        assert_eq!(decode_dtc_code(0x80, 0x10), "B0010"); // 0b10... -> B
        assert_eq!(decode_dtc_code(0xC0, 0x51), "U0051"); // 0b11... -> U
    }
    #[test]
    fn format_with_failure_type() {
        assert_eq!(format_dtc(0x01, 0x23, 0x00), "P0123-00");
        assert_eq!(format_dtc(0xC1, 0x52, 0x64), "U0152-64");
    }
}
```

- [ ] **Step 2: Test faellt**

Run: `cd app/src-tauri && cargo test dtc::tests`
Expected: FAIL (decode_dtc_code nicht gefunden)

- [ ] **Step 3: Implementierung**

```rust
pub fn decode_dtc_code(b1: u8, b2: u8) -> String {
    let letter = ['P', 'C', 'B', 'U'][((b1 >> 6) & 0x03) as usize];
    let d1 = (b1 >> 4) & 0x03;
    let d2 = b1 & 0x0F;
    let d3 = (b2 >> 4) & 0x0F;
    let d4 = b2 & 0x0F;
    format!("{}{}{:X}{:X}{:X}", letter, d1, d2, d3, d4)
}

pub fn format_dtc(b1: u8, b2: u8, b3: u8) -> String {
    format!("{}-{:02X}", decode_dtc_code(b1, b2), b3)
}
```

- [ ] **Step 4: Test gruen**

Run: `cd app/src-tauri && cargo test dtc::tests`
Expected: PASS

- [ ] **Step 5: Commit**

```bash
git add app/src-tauri/src/dtc.rs app/src-tauri/src/main.rs
git commit -m "feat(dtc): 3-Byte-DTC zu Pxxxx-yy dekodieren"
```

---

### Task 3: Status-Byte + vollstaendiges Response-Parsing (Rust, unit-tested)

**Files:**
- Modify: `app/src-tauri/src/dtc.rs`

**Interfaces:**
- Consumes: `decode_dtc_code`, `format_dtc` aus Task 2.
- Produces:
  - `pub struct DtcStatus { pub test_failed: bool, pub test_failed_this_cycle: bool, pub pending: bool, pub confirmed: bool, pub test_not_completed_since_clear: bool, pub test_failed_since_clear: bool, pub test_not_completed_this_cycle: bool, pub warning_indicator: bool }`
  - `pub struct DecodedDtc { pub display: String, pub failure_type: u8, pub status: DtcStatus, pub raw: String }`
  - `pub fn decode_status(status: u8, sam: u8) -> DtcStatus`
  - `pub fn parse_dtc_response(bytes: &[u8]) -> Vec<DecodedDtc>` (bytes = SAM gefolgt von 4-Byte-Records)

- [ ] **Step 1: Failing test**

```rust
#[test]
fn status_confirmed_and_warning() {
    // status 0x88 = bit3 confirmed + bit7 warning; sam 0xFF laesst alle Bits zu
    let s = decode_status(0x88, 0xFF);
    assert!(s.confirmed && s.warning_indicator);
    assert!(!s.pending && !s.test_failed);
}
#[test]
fn status_masked_by_sam() {
    // status behauptet confirmed (bit3), aber sam maskiert bit3 weg -> nicht anzeigen
    let s = decode_status(0x08, 0x04);
    assert!(!s.confirmed);
}
#[test]
fn parse_two_dtcs() {
    // SAM=0xFF, dann P0123-00 status 0x08, dann U0152-64 status 0x88
    let bytes = [0xFF, 0x01, 0x23, 0x00, 0x08, 0xC1, 0x52, 0x64, 0x88];
    let dtcs = parse_dtc_response(&bytes);
    assert_eq!(dtcs.len(), 2);
    assert_eq!(dtcs[0].display, "P0123-00");
    assert!(dtcs[0].status.confirmed);
    assert_eq!(dtcs[1].display, "U0152-64");
    assert!(dtcs[1].status.warning_indicator);
    assert_eq!(dtcs[1].raw, "C1 52 64 88");
}
#[test]
fn parse_empty_no_faults() {
    // nur SAM, keine Records
    assert_eq!(parse_dtc_response(&[0xFF]).len(), 0);
}
```

- [ ] **Step 2: Test faellt**

Run: `cd app/src-tauri && cargo test dtc::tests`
Expected: FAIL

- [ ] **Step 3: Implementierung**

```rust
#[derive(serde::Serialize, Clone, Debug, PartialEq)]
pub struct DtcStatus {
    pub test_failed: bool,
    pub test_failed_this_cycle: bool,
    pub pending: bool,
    pub confirmed: bool,
    pub test_not_completed_since_clear: bool,
    pub test_failed_since_clear: bool,
    pub test_not_completed_this_cycle: bool,
    pub warning_indicator: bool,
}

pub fn decode_status(status: u8, sam: u8) -> DtcStatus {
    let b = status & sam;
    DtcStatus {
        test_failed: b & 0x01 != 0,
        test_failed_this_cycle: b & 0x02 != 0,
        pending: b & 0x04 != 0,
        confirmed: b & 0x08 != 0,
        test_not_completed_since_clear: b & 0x10 != 0,
        test_failed_since_clear: b & 0x20 != 0,
        test_not_completed_this_cycle: b & 0x40 != 0,
        warning_indicator: b & 0x80 != 0,
    }
}

#[derive(serde::Serialize, Clone, Debug)]
pub struct DecodedDtc {
    pub display: String,
    pub failure_type: u8,
    pub status: DtcStatus,
    pub raw: String,
}

pub fn parse_dtc_response(bytes: &[u8]) -> Vec<DecodedDtc> {
    if bytes.is_empty() { return Vec::new(); }
    let sam = bytes[0];
    bytes[1..]
        .chunks_exact(4)
        .map(|c| DecodedDtc {
            display: format_dtc(c[0], c[1], c[2]),
            failure_type: c[2],
            status: decode_status(c[3], sam),
            raw: format!("{:02X} {:02X} {:02X} {:02X}", c[0], c[1], c[2], c[3]),
        })
        .collect()
}
```

- [ ] **Step 4: Test gruen**

Run: `cd app/src-tauri && cargo test dtc::tests`
Expected: PASS (alle 7 Tests aus Task 2 + 3)

- [ ] **Step 5: Commit**

```bash
git add app/src-tauri/src/dtc.rs
git commit -m "feat(dtc): Status-Bits + Response-Parsing (SAM-maskiert)"
```

---

### Task 4: OVMS-Transport + Output-Parsing (Rust)

**Files:**
- Create: `app/src-tauri/src/ovms.rs`
- Modify: `app/src-tauri/src/main.rs` (mod ovms;)

**Interfaces:**
- Produces:
  - `pub struct OvmsConfig { pub host: String, pub password: String }`
  - `pub enum OvmsResult { Data(Vec<u8>), BusAsleep, NoResponse, Nrc(u8), SshError(String) }`
  - `pub fn parse_ovms_output(out: &str) -> OvmsResult` (reines Parsen, unit-tested)
  - `pub fn request(cfg: &OvmsConfig, tx: u16, rx: u16, req_hex: &str) -> OvmsResult` (fuehrt ssh aus)

- [ ] **Step 1: Failing test fuers Parsen**

Hinweis: Reale OVMS-Ausgaben. Erfolg = Hex-Bytes-Zeile; Fehler = "ERROR"-Zeile mit Code oder Klartext. Belege: leere Antwort bei Erfolg (nur `54` bei clear), Timeout-Code `FFFFFFFE` (real gesehen: "ERROR: request failed with response error code FFFFFFFE"), TX-Failure-Klartext ("transmission failure").

```rust
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parse_data_hex() {
        match parse_ovms_output("FF 01 23 00 08\n") {
            OvmsResult::Data(v) => assert_eq!(v, vec![0xFF,0x01,0x23,0x00,0x08]),
            _ => panic!("expected Data"),
        }
    }
    #[test]
    fn parse_bus_asleep_code() {
        assert!(matches!(parse_ovms_output("ERROR: request failed with response error code FFFFFFFE"), OvmsResult::BusAsleep));
    }
    #[test]
    fn parse_timeout_code() {
        assert!(matches!(parse_ovms_output("ERROR: request failed with response error code FFFFFFFF"), OvmsResult::NoResponse));
    }
    #[test]
    fn parse_txfailure_text() {
        assert!(matches!(parse_ovms_output("ERROR: transmission failure (CAN bus error)"), OvmsResult::BusAsleep));
    }
    #[test]
    fn parse_empty_ok() {
        // clear liefert leere Antwort -> Data(leer)
        assert!(matches!(parse_ovms_output("\n"), OvmsResult::Data(_)));
    }
}
```

- [ ] **Step 2: Test faellt**

Run: `cd app/src-tauri && cargo test ovms::tests`
Expected: FAIL

- [ ] **Step 3: Implementierung**

```rust
use std::process::Command;

pub struct OvmsConfig { pub host: String, pub password: String }

#[derive(Debug)]
pub enum OvmsResult { Data(Vec<u8>), BusAsleep, NoResponse, Nrc(u8), SshError(String) }

const LEGACY: &[&str] = &[
    "-o","ConnectTimeout=8","-o","StrictHostKeyChecking=no",
    "-o","HostKeyAlgorithms=+ssh-rsa","-o","PubkeyAcceptedAlgorithms=+ssh-rsa",
    "-o","KexAlgorithms=+diffie-hellman-group14-sha1",
];

pub fn parse_ovms_output(out: &str) -> OvmsResult {
    let t = out.trim();
    let lower = t.to_lowercase();
    if lower.contains("error") || lower.contains("failed") {
        // Code hinter "code" suchen
        if let Some(idx) = lower.find("code") {
            let code = t[idx+4..].split_whitespace().next().unwrap_or("");
            if let Ok(v) = u32::from_str_radix(code.trim_start_matches("0x"), 16) {
                return match v {
                    0xFFFF_FFFE => OvmsResult::BusAsleep,
                    0xFFFF_FFFF => OvmsResult::NoResponse,
                    n if n > 0 && n < 0x100 => OvmsResult::Nrc(n as u8),
                    _ => OvmsResult::SshError(t.to_string()),
                };
            }
        }
        if lower.contains("transmission failure") { return OvmsResult::BusAsleep; }
        if lower.contains("timeout") { return OvmsResult::NoResponse; }
        return OvmsResult::SshError(t.to_string());
    }
    // Erfolg: die letzte nicht-leere Zeile als Hex-Bytes lesen (leer erlaubt)
    let hexline = t.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("");
    let bytes: Result<Vec<u8>, _> = hexline
        .split_whitespace()
        .map(|b| u8::from_str_radix(b, 16))
        .collect();
    match bytes {
        Ok(v) => OvmsResult::Data(v),
        Err(_) => OvmsResult::SshError(format!("unparsbare Antwort: {t}")),
    }
}

pub fn request(cfg: &OvmsConfig, tx: u16, rx: u16, req_hex: &str) -> OvmsResult {
    let cmd = format!("obdii can1 request device {:X} {:X} {}", tx, rx, req_hex);
    let out = Command::new("sshpass")
        .args(["-p", &cfg.password, "ssh"])
        .args(LEGACY)
        .arg(format!("ovms@{}", cfg.host))
        .arg(&cmd)
        .output();
    match out {
        Ok(o) => {
            let s = format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
            parse_ovms_output(&s)
        }
        Err(e) => OvmsResult::SshError(format!("ssh nicht ausfuehrbar: {e}")),
    }
}
```

- [ ] **Step 4: Test gruen**

Run: `cd app/src-tauri && cargo test ovms::tests`
Expected: PASS

- [ ] **Step 5: Commit**

```bash
git add app/src-tauri/src/ovms.rs app/src-tauri/src/main.rs
git commit -m "feat(ovms): SSH-Transport + Output-Parsing (Fehlercodes)"
```

---

### Task 5: Steuergeraete- und Code-Tabellen (Rust + JSON)

**Files:**
- Create: `app/src-tauri/data/ecus.json`, `app/src-tauri/data/obd_codes.json`, `app/src-tauri/src/data.rs`
- Modify: `app/src-tauri/src/main.rs` (mod data;)

**Interfaces:**
- Produces:
  - `pub struct Ecu { pub name: String, pub icon: String, pub tx: u16, pub rx: u16, pub note: String }`
  - `pub fn ecus() -> Vec<Ecu>`
  - `pub fn generic_desc(code: &str) -> Option<String>`

- [ ] **Step 1: Datentabellen anlegen**

`app/src-tauri/data/ecus.json`:

```json
[
  { "name": "Batterie (BMS)",    "icon": "battery",  "tx": "0x7E7", "rx": "0x7EF", "note": "Hochvolt-Batterie" },
  { "name": "Antrieb (CEPC)",    "icon": "gear",     "tx": "0x7E5", "rx": "0x7ED", "note": "Antriebssteuerung" },
  { "name": "Ladegeraet (NLG6)", "icon": "plug",     "tx": "0x61A", "rx": "0x483", "note": "Onboard-Lader" }
]
```

`app/src-tauri/data/obd_codes.json` (Start, erweiterbar; genormte Codes, eigener kurzer Text):

```json
{
  "U0100": "Verbindung zum Motorsteuergeraet verloren",
  "U0101": "Verbindung zum Getriebesteuergeraet verloren",
  "P0AA6": "Isolationsfehler Hochvolt-System",
  "P0A80": "HV-Batterie tauschen (Zelldrift zu gross)"
}
```

- [ ] **Step 2: Failing test**

`app/src-tauri/src/data.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ecus_loaded() {
        let e = ecus();
        assert!(e.iter().any(|x| x.tx == 0x7E7 && x.rx == 0x7EF && x.name.contains("BMS")));
        assert_eq!(e.len(), 3);
    }
    #[test]
    fn generic_lookup() {
        assert!(generic_desc("U0100").is_some());
        assert!(generic_desc("P1234").is_none());
    }
}
```

- [ ] **Step 3: Test faellt**

Run: `cd app/src-tauri && cargo test data::tests`
Expected: FAIL

- [ ] **Step 4: Implementierung**

```rust
use serde::Deserialize;
use std::collections::HashMap;

#[derive(Deserialize)]
struct EcuRaw { name: String, icon: String, tx: String, rx: String, note: String }

pub struct Ecu { pub name: String, pub icon: String, pub tx: u16, pub rx: u16, pub note: String }

const ECUS_JSON: &str = include_str!("../data/ecus.json");
const CODES_JSON: &str = include_str!("../data/obd_codes.json");

fn hex16(s: &str) -> u16 { u16::from_str_radix(s.trim_start_matches("0x"), 16).unwrap_or(0) }

pub fn ecus() -> Vec<Ecu> {
    let raw: Vec<EcuRaw> = serde_json::from_str(ECUS_JSON).expect("ecus.json");
    raw.into_iter().map(|r| Ecu {
        name: r.name, icon: r.icon, tx: hex16(&r.tx), rx: hex16(&r.rx), note: r.note,
    }).collect()
}

pub fn generic_desc(code: &str) -> Option<String> {
    let map: HashMap<String, String> = serde_json::from_str(CODES_JSON).expect("obd_codes.json");
    map.get(code).cloned()
}
```

- [ ] **Step 5: Test gruen**

Run: `cd app/src-tauri && cargo test data::tests`
Expected: PASS

- [ ] **Step 6: Commit**

```bash
git add app/src-tauri/data/ app/src-tauri/src/data.rs app/src-tauri/src/main.rs
git commit -m "feat(data): ECU-Tabelle + genormte Code-Beschreibungen"
```

---

### Task 6: Tauri-Kommandos (test_connection, read_all)

**Files:**
- Create: `app/src-tauri/src/commands.rs`
- Modify: `app/src-tauri/src/main.rs` (mod commands; + invoke_handler registrieren)

**Interfaces:**
- Consumes: `ovms::{OvmsConfig, OvmsResult, request}`, `dtc::{parse_dtc_response, DecodedDtc}`, `data::{ecus, generic_desc}`.
- Produces (an das Frontend, serde_json):
  - `EcuState` = `"Ok" | "Faults" | "Asleep" | "NoResponse" | { "Nrc": u8 } | { "Error": String }`
  - `struct FaultOut { display: String, failure_type: u8, status: DtcStatus, description: Option<String>, is_generic: bool }`
  - `struct EcuReport { name: String, icon: String, address: String, state: EcuState, faults: Vec<FaultOut> }`
  - command `read_all(host: String, password: String) -> Vec<EcuReport>`
  - command `test_connection(host: String, password: String) -> bool` (true, wenn ein bekanntes ECU antwortet oder Bus schlaeft, also SSH selbst geht)

- [ ] **Step 1: Implementierung (command + Mapping)**

`app/src-tauri/src/commands.rs`:

```rust
use crate::{data, dtc, ovms};
use serde::Serialize;

#[derive(Serialize)]
#[serde(tag = "kind", content = "value")]
pub enum EcuState { Ok, Faults, Asleep, NoResponse, Nrc(u8), Error(String) }

#[derive(Serialize)]
pub struct FaultOut {
    pub display: String,
    pub failure_type: u8,
    pub status: dtc::DtcStatus,
    pub description: Option<String>,
    pub is_generic: bool,
}

#[derive(Serialize)]
pub struct EcuReport {
    pub name: String,
    pub icon: String,
    pub address: String,
    pub state: EcuState,
    pub faults: Vec<FaultOut>,
}

fn to_fault(d: dtc::DecodedDtc) -> FaultOut {
    let code = d.display.split('-').next().unwrap_or("").to_string();
    let description = data::generic_desc(&code);
    let is_generic = description.is_some();
    FaultOut { display: d.display, failure_type: d.failure_type, status: d.status, description, is_generic }
}

#[tauri::command]
pub fn read_all(host: String, password: String) -> Vec<EcuReport> {
    let cfg = ovms::OvmsConfig { host, password };
    data::ecus().into_iter().map(|e| {
        let (state, faults) = match ovms::request(&cfg, e.tx, e.rx, "1902FF") {
            ovms::OvmsResult::Data(b) => {
                let dtcs = dtc::parse_dtc_response(&b);
                if dtcs.is_empty() { (EcuState::Ok, vec![]) }
                else { (EcuState::Faults, dtcs.into_iter().map(to_fault).collect()) }
            }
            ovms::OvmsResult::BusAsleep => (EcuState::Asleep, vec![]),
            ovms::OvmsResult::NoResponse => (EcuState::NoResponse, vec![]),
            ovms::OvmsResult::Nrc(n) => (EcuState::Nrc(n), vec![]),
            ovms::OvmsResult::SshError(m) => (EcuState::Error(m), vec![]),
        };
        EcuReport { name: e.name, icon: e.icon, address: format!("0x{:X} / 0x{:X}", e.tx, e.rx), state, faults }
    }).collect()
}

#[tauri::command]
pub fn test_connection(host: String, password: String) -> bool {
    let cfg = ovms::OvmsConfig { host, password };
    // erstes ECU anfragen; alles ausser SshError heisst: SSH steht
    !matches!(ovms::request(&cfg, 0x7E7, 0x7EF, "3E00"), ovms::OvmsResult::SshError(_))
}
```

- [ ] **Step 2: Kommandos registrieren**

In `main.rs`:

```rust
mod dtc; mod ovms; mod data; mod commands;
fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![commands::read_all, commands::test_connection])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
```

- [ ] **Step 3: Kompiliert**

Run: `cd app/src-tauri && cargo build`
Expected: baut ohne Fehler (Warnungen ok)

- [ ] **Step 4: Commit**

```bash
git add app/src-tauri/src/commands.rs app/src-tauri/src/main.rs
git commit -m "feat(commands): read_all + test_connection, EcuReport-Mapping"
```

---

### Task 7: Frontend-Theme + Typen + API-Wrapper

**Files:**
- Create: `app/src/lib/theme.css`, `app/src/lib/types.ts`, `app/src/lib/api.ts`
- Modify: `app/src/routes/+layout.svelte` (theme.css import)

**Interfaces:**
- Produces: TS-Spiegel der Rust-Typen (`EcuReport`, `Fault`, `EcuState`, `DtcStatus`) und `api.readAll()`, `api.testConnection()`.

- [ ] **Step 1: Theme (C mit Comic-Herz), Tokens genau eine Rolle**

`app/src/lib/theme.css`:

```css
:root {
  --bg: #f6f8fb; --card: #ffffff; --text: #1b2a4a; --muted: #66738c;
  --accent: #16b5a6; --code: #4b3bbd; --ok: #2fb344; --warn: #c47f00; --danger: #e5484d;
  --border: #e8ecf3; --shadow: 0 2px 8px #1b2a4a0d;
  --radius: 12px; --font: system-ui, sans-serif; --mono: "DejaVu Sans Mono", monospace;
}
* { box-sizing: border-box; }
body { margin: 0; background: var(--bg); color: var(--text); font-family: var(--font); }
```

- [ ] **Step 2: Typen (mirror)**

`app/src/lib/types.ts`:

```ts
export interface DtcStatus {
  test_failed: boolean; test_failed_this_cycle: boolean; pending: boolean; confirmed: boolean;
  test_not_completed_since_clear: boolean; test_failed_since_clear: boolean;
  test_not_completed_this_cycle: boolean; warning_indicator: boolean;
}
export interface Fault {
  display: string; failure_type: number; status: DtcStatus;
  description: string | null; is_generic: boolean;
}
export type EcuState =
  | { kind: 'Ok' } | { kind: 'Faults' } | { kind: 'Asleep' }
  | { kind: 'NoResponse' } | { kind: 'Nrc'; value: number } | { kind: 'Error'; value: string };
export interface EcuReport { name: string; icon: string; address: string; state: EcuState; faults: Fault[]; }
```

- [ ] **Step 3: API-Wrapper**

`app/src/lib/api.ts`:

```ts
import { invoke } from '@tauri-apps/api/core';
import type { EcuReport } from './types';
export const api = {
  readAll: (host: string, password: string) => invoke<EcuReport[]>('read_all', { host, password }),
  testConnection: (host: string, password: string) => invoke<boolean>('test_connection', { host, password }),
};
```

- [ ] **Step 4: Kompiliert (svelte-check)**

Run: `cd app && npm run build`
Expected: baut ohne Typfehler

- [ ] **Step 5: Commit**

```bash
git add app/src/lib/theme.css app/src/lib/types.ts app/src/lib/api.ts app/src/routes/+layout.svelte
git commit -m "feat(ui): Theme-Tokens, Typen, API-Wrapper"
```

---

### Task 8: Verbindungs-Store + Einstellungs-Dialog

**Files:**
- Create: `app/src-tauri/src/config.rs`, `app/src/lib/stores.ts`, `app/src/lib/components/SettingsDialog.svelte`
- Modify: `app/src-tauri/src/main.rs` (mod config; Kommandos registrieren)

**Interfaces:**
- Consumes: `api.testConnection`.
- Produces: `conn` store `{ host: string; password: string; ok: boolean }`, persistiert im App-Config-Dir; `<SettingsDialog>` (kein nativer Dialog).

- [ ] **Step 1: Rust-Konfig-Kommandos + Store (Persistenz im App-Config-Dir)**

`app/src-tauri/src/config.rs` (Rust macht die IO, kein Frontend-fs-Plugin noetig):

```rust
use serde::{Serialize, Deserialize};
use tauri::Manager;

#[derive(Serialize, Deserialize, Clone)]
pub struct ConnCfg { pub host: String, pub password: String }

fn cfg_path(app: &tauri::AppHandle) -> std::path::PathBuf {
    app.path().app_config_dir().expect("config dir").join("conn.json")
}

#[tauri::command]
pub fn load_config(app: tauri::AppHandle) -> Option<ConnCfg> {
    std::fs::read_to_string(cfg_path(&app)).ok().and_then(|s| serde_json::from_str(&s).ok())
}

#[tauri::command]
pub fn save_config(app: tauri::AppHandle, host: String, password: String) -> Result<(), String> {
    let p = cfg_path(&app);
    if let Some(dir) = p.parent() { std::fs::create_dir_all(dir).map_err(|e| e.to_string())?; }
    let json = serde_json::to_string(&ConnCfg { host, password }).map_err(|e| e.to_string())?;
    std::fs::write(&p, json).map_err(|e| e.to_string())
}
```

In `main.rs`: `mod config;` und den Handler erweitern auf
`tauri::generate_handler![commands::read_all, commands::test_connection, config::load_config, config::save_config]`.

`app/src/lib/stores.ts` (ruft die Rust-Kommandos):

```ts
import { writable } from 'svelte/store';
import { invoke } from '@tauri-apps/api/core';
export interface Conn { host: string; password: string; ok: boolean; }
export const conn = writable<Conn>({ host: 'ovms.local', password: '', ok: false });
export async function loadConn() {
  const c = await invoke<{ host: string; password: string } | null>('load_config');
  if (c) conn.set({ ...c, ok: false });
}
export async function saveConn(host: string, password: string) {
  await invoke('save_config', { host, password });
  conn.set({ host, password, ok: false });
}
```

- [ ] **Step 2: SettingsDialog (eigener Dialog, kein window.confirm)**

`app/src/lib/components/SettingsDialog.svelte`:

```svelte
<script lang="ts">
  import { saveConn } from '../stores';
  import { api } from '../api';
  let { open = $bindable(), host = 'ovms.local' } = $props();
  let pw = $state(''); let testing = $state(false); let msg = $state('');
  async function save() {
    testing = true;
    try {
      const ok = await api.testConnection(host, pw);
      msg = ok ? 'Verbindung steht.' : 'Keine Verbindung (Host/Passwort pruefen).';
      if (ok) { await saveConn(host, pw); open = false; }
    } finally {
      testing = false;
    }
  }
</script>
{#if open}
<div class="backdrop">
  <div class="dialog">
    <h3>OVMS verbinden</h3>
    <label>Host<input bind:value={host} /></label>
    <label>Modul-Passwort<input type="password" bind:value={pw} /></label>
    {#if msg}<p class="msg">{msg}</p>{/if}
    <div class="row">
      <button class="btn s" onclick={() => open = false}>Abbrechen</button>
      <button class="btn p" onclick={save} disabled={testing}>{testing ? 'Teste...' : 'Verbinden'}</button>
    </div>
  </div>
</div>
{/if}
<style>
  .backdrop { position: fixed; inset: 0; background: #1b2a4a55; display: flex; align-items: center; justify-content: center; }
  .dialog { background: var(--card); border-radius: var(--radius); padding: 20px; width: 360px; box-shadow: var(--shadow); }
  label { display: block; font-size: 13px; margin: 10px 0 4px; }
  input { width: 100%; padding: 8px; border: 1px solid var(--border); border-radius: 8px; }
  .row { display: flex; gap: 10px; justify-content: flex-end; margin-top: 16px; }
  .btn { border: none; border-radius: 10px; padding: 9px 14px; font-weight: 700; cursor: pointer; }
  .btn.p { background: var(--accent); color: #fff; } .btn.s { background: #eaf0f8; color: #38455c; }
  .msg { font-size: 13px; color: var(--muted); }
</style>
```

- [ ] **Step 3: Kompiliert**

Run: `cd app && npm run build`
Expected: baut ohne Fehler

- [ ] **Step 4: Commit**

```bash
git add app/src/lib/stores.ts app/src/lib/components/SettingsDialog.svelte app/src-tauri/
git commit -m "feat(ui): Verbindungs-Store + Einstellungs-Dialog"
```

---

### Task 9: Hauptbildschirm (ConnectionBar, SpeechBubble, EcuCard, FaultRow, Wiring)

**Files:**
- Create: `app/src/lib/components/ConnectionBar.svelte`, `SpeechBubble.svelte`, `EcuCard.svelte`, `FaultRow.svelte`
- Modify: `app/src/routes/+page.svelte`

**Interfaces:**
- Consumes: `EcuReport`, `Fault`, `EcuState` (types.ts); `api.readAll`; `conn` store.
- Produces: der komplette Hauptbildschirm laut Mockup.

- [ ] **Step 1: FaultRow (Code + Status-Chips + Beschreibung)**

`FaultRow.svelte`:

```svelte
<script lang="ts">
  import type { Fault } from '../types';
  let { fault }: { fault: Fault } = $props();
</script>
<div class="fault">
  <div class="code">{fault.display}</div>
  <div class="desc">{fault.description ?? 'Herstellerspezifisch, Klartext nur in Xentry.'}</div>
  <div class="chips">
    {#if fault.status.confirmed}<span class="chip conf">bestaetigt</span>{/if}
    {#if fault.status.pending}<span class="chip">sporadisch</span>{/if}
    {#if fault.status.warning_indicator}<span class="chip warn">Warnlampe an</span>{/if}
    <span class="chip">Fehlerart {fault.failure_type.toString(16).padStart(2,'0')}</span>
  </div>
</div>
<style>
  .fault { border-top: 1px dashed var(--border); padding-top: 10px; margin-top: 10px; }
  .code { font-family: var(--mono); font-weight: 800; color: var(--code); font-size: 16px; }
  .desc { font-size: 12.5px; color: var(--muted); margin-top: 2px; }
  .chips { margin-top: 5px; display: flex; gap: 6px; flex-wrap: wrap; }
  .chip { font-size: 10.5px; font-weight: 700; padding: 2px 8px; border-radius: 8px; background: #f1f5fb; color: #5a6b86; }
  .chip.warn { background: #fff5e6; color: var(--warn); } .chip.conf { background: #fdeef0; color: var(--danger); }
</style>
```

- [ ] **Step 2: EcuCard (Kopf + Statuspille + Fehlerliste)**

`EcuCard.svelte`:

```svelte
<script lang="ts">
  import type { EcuReport } from '../types';
  import FaultRow from './FaultRow.svelte';
  let { ecu }: { ecu: EcuReport } = $props();
  const icons: Record<string,string> = { battery: '🔋', gear: '⚙️', plug: '🔌', tyre: '🛞' };
  function pill(s: EcuReport['state']) {
    switch (s.kind) {
      case 'Ok': return { cls: 'ok', txt: '✓ kein Fehler' };
      case 'Faults': return { cls: 'bad', txt: `${ecu.faults.length} Fehler` };
      case 'Asleep': return { cls: 'sleep', txt: 'schlaeft' };
      case 'NoResponse': return { cls: 'sleep', txt: 'keine Antwort' };
      case 'Nrc': return { cls: 'sleep', txt: `abgelehnt (${s.value})` };
      case 'Error': return { cls: 'sleep', txt: 'Fehler' };
    }
  }
  const p = $derived(pill(ecu.state));
</script>
<div class="ecu">
  <div class="head">
    <span class="ic">{icons[ecu.icon] ?? '❓'}</span>
    <div><div class="nm">{ecu.name}</div><div class="addr">{ecu.address}</div></div>
    <span class="pill {p.cls}">{p.txt}</span>
  </div>
  {#each ecu.faults as f}<FaultRow fault={f} />{/each}
</div>
<style>
  .ecu { background: var(--card); border: 1px solid var(--border); border-radius: var(--radius); padding: 12px 14px; box-shadow: var(--shadow); }
  .head { display: flex; align-items: center; gap: 10px; }
  .ic { width: 30px; height: 30px; border-radius: 9px; background: #f1f5fb; display: flex; align-items: center; justify-content: center; font-size: 16px; }
  .nm { font-weight: 700; font-size: 14px; } .addr { font-size: 11px; color: #9aa6ba; font-family: var(--mono); }
  .pill { margin-left: auto; font-size: 11px; font-weight: 700; padding: 3px 10px; border-radius: 20px; }
  .pill.ok { background: #e9f7ee; color: var(--ok); } .pill.bad { background: #fdeef0; color: var(--danger); }
  .pill.sleep { background: #eef1f6; color: #8a96ab; }
</style>
```

- [ ] **Step 3: ConnectionBar + SpeechBubble**

`ConnectionBar.svelte`:

```svelte
<script lang="ts">
  let { connected, host }: { connected: boolean; host: string } = $props();
</script>
<div class="bar">
  <div class="logo">✶</div>
  <div><span class="title">Sternwarte 451</span> <span class="tag">Fehlerdolmetscher</span></div>
  <div class="conn {connected ? 'on' : 'off'}"><span class="led"></span> {connected ? `OVMS verbunden (${host})` : 'nicht verbunden'}</div>
</div>
<style>
  .bar { display:flex; align-items:center; gap:12px; padding:14px 18px; background:var(--card); border-bottom:1px solid var(--border); }
  .logo { width:34px;height:34px;border-radius:10px;background:var(--accent);display:flex;align-items:center;justify-content:center;color:#fff;font-size:18px; }
  .title { font-weight:800; font-size:15px; } .tag { font-size:11px; color:var(--muted); background:#eef7f5; border-radius:12px; padding:2px 8px; }
  .conn { margin-left:auto; font-size:12px; font-weight:700; display:flex; align-items:center; gap:6px; }
  .conn.on { color:var(--ok); } .conn.off { color:var(--muted); }
  .led { width:9px;height:9px;border-radius:50%;background:currentColor; }
</style>
```

`SpeechBubble.svelte`:

```svelte
<script lang="ts">let { text }: { text: string } = $props();</script>
<div class="speech">🛰️ <b>Dein smart sagt:</b> {text}</div>
<style>
  .speech { margin:14px 18px 0; background:var(--card); border:1px solid var(--border); border-radius:14px; border-bottom-left-radius:4px; padding:10px 14px; font-size:13px; color:#38455c; box-shadow:var(--shadow); display:inline-block; }
  b { color: var(--accent); }
</style>
```

- [ ] **Step 4: Hauptseite verdrahten**

`app/src/routes/+page.svelte`:

```svelte
<script lang="ts">
  import { onMount } from 'svelte';
  import { conn, loadConn } from '../lib/stores';
  import { api } from '../lib/api';
  import type { EcuReport } from '../lib/types';
  import ConnectionBar from '../lib/components/ConnectionBar.svelte';
  import SpeechBubble from '../lib/components/SpeechBubble.svelte';
  import EcuCard from '../lib/components/EcuCard.svelte';
  import SettingsDialog from '../lib/components/SettingsDialog.svelte';

  let reports = $state<EcuReport[]>([]);
  let loading = $state(false);
  let settingsOpen = $state(false);
  let c = $state({ host: 'ovms.local', password: '', ok: false });
  conn.subscribe(v => c = v);
  onMount(loadConn);

  const faultCount = $derived(reports.reduce((n, r) => n + r.faults.length, 0));
  const bubble = $derived(
    reports.length === 0 ? 'Drueck auf Auslesen, dann schaue ich nach.'
    : faultCount === 0 ? 'Alles sauber, kein Eintrag.'
    : `Ich hab ${faultCount} Sachen auf dem Herzen.`);

  async function readAll() {
    if (!c.password) { settingsOpen = true; return; }
    loading = true;
    reports = await api.readAll(c.host, c.password);
    loading = false;
  }
</script>

<ConnectionBar connected={c.ok || reports.length > 0} host={c.host} />
<SpeechBubble text={bubble} />
<div class="actions">
  <button class="btn p" onclick={readAll} disabled={loading}>{loading ? 'Lese...' : 'Fehler auslesen'}</button>
  <button class="btn s" onclick={() => settingsOpen = true}>Einstellungen</button>
</div>
<div class="list">
  {#each reports as r}<EcuCard ecu={r} />{/each}
</div>
<SettingsDialog bind:open={settingsOpen} host={c.host} />

<style>
  .actions { display:flex; gap:10px; padding:14px 18px; }
  .btn { border:none; border-radius:10px; padding:9px 14px; font-weight:700; font-size:13px; cursor:pointer; }
  .btn.p { background:var(--accent); color:#fff; } .btn.s { background:#eaf0f8; color:#38455c; }
  .list { padding:4px 18px 18px; display:flex; flex-direction:column; gap:10px; }
</style>
```

- [ ] **Step 5: Bauen und manuell rendern**

Run: `cd app && npm run tauri dev`
Expected: Hauptbildschirm laut Mockup, "Fehler auslesen" oeffnet ohne Passwort den Einstellungs-Dialog.

- [ ] **Step 6: Commit**

```bash
git add app/src/
git commit -m "feat(ui): Hauptbildschirm mit ECU-Liste und Aktionen"
```

---

### Task 10: End-to-End-Test am Fahrzeug + Dokumentation

**Files:**
- Create: `app/README.md`

**Interfaces:**
- Consumes: alles.

- [ ] **Step 1: Live-Test (Auto wach: laden oder Zuendung)**

Voraussetzung: Auto am Ladekabel (Bus wach). App starten, Einstellungen: Host (Name oder Adresse des OVMS im lokalen Netz), Modul-Passwort. "Verbinden" muss gruen melden. Dann "Fehler auslesen".
Erwartet: Batterie/CEPC/Lader werden gelesen; bei schlafendem Bus erscheint der "schlaeft"-Zustand (nicht "kein Fehler"). Rohcodes werden als `Pxxxx-yy` mit Status-Chips angezeigt.

- [ ] **Step 2: README schreiben**

`app/README.md`: Zweck, Voraussetzungen (`sshpass`, `ssh`; Auto wach), Bau (`npm install`, `npm run tauri dev`), Verbindung (Host + Modul-Passwort), Hinweis "nur lesen, Loeschen kommt in Iteration 2", Sicherheits-Hinweis (Passwort nur lokal).

- [ ] **Step 3: Commit**

```bash
git add app/README.md
git commit -m "docs(app): README + Live-Test dokumentiert"
```

---

## Naechste Iteration (eigener Plan)

Nach dem MVP: (1) Scan/Discovery unbekannter Steuergeraete (`3E00` an Adressbereich, echte Antwort-ID per CAN-Log), inkl. RDKS N88/1; (2) Loeschen-mit-Bestaetigung (`14FFFFFF`, eigener Dialog); (3) Community-Klartext-Schicht fuer OEM-Codes; (4) natives Rust-SSH (russh) + Packaging fuer die Weitergabe. Danach: OVMS-Geraete-Plugin (eigenes Spec).
