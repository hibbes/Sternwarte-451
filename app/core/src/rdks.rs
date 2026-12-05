//! Reifendruckkontrolle (RDKS, N88): eingelernte Sensor-IDs (2101) und das Sensorfeld
//! in den Zeitangaben der sensorbezogenen Fehler U1162 bis U1165.

use crate::times::Times;

/// Sensor 1 bis 4 nach Werkstatt-Nummerierung (A69/1 bis A69/4).
const WHEELS: [&str; 4] = [
    "vorne links",
    "vorne rechts",
    "hinten links",
    "hinten rechts",
];

/// Rad zu U1162 bis U1165 (Rohbytes D1 62 bis D1 65), sonst None.
fn wheel_for(hi: u8, lo: u8) -> Option<&'static str> {
    match (hi, lo) {
        (0xD1, 0x62..=0x65) => Some(WHEELS[(lo - 0x62) as usize]),
        _ => None,
    }
}

fn sensor_hex(b: [u8; 4]) -> String {
    format!("{:07X}", u32::from_be_bytes(b))
}

/// Eingelernte Sensor-IDs aus der Antwort auf `2101` (je 4 Byte big endian).
/// Die Reihenfolge ist die Einlernliste, NICHT die Radposition.
pub fn parse_sensor_ids(bytes: &[u8]) -> Vec<String> {
    bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|c| sensor_hex(*c))
        .collect()
}

/// RDKS: deutet die fehlerspezifischen Bytes der sensorbezogenen Codes U1162 bis U1165
/// als Sensor-ID und setzt das Rad.
/// Zusatzbytes, die nur FF sind, liefert die generische Deutung schon leer: dann bleibt
/// das Rad gesetzt, aber ohne Sensor-ID. Alles andere als 4 Byte bleibt roh.
pub fn with_sensor(hi: u8, lo: u8, t: Times) -> Times {
    match (t, wheel_for(hi, lo)) {
        (Times::Stored(mut info), Some(wheel)) => {
            info.wheel = Some(wheel.to_string());
            if info.extra_raw.len() == 8 {
                if let Ok(id) = u32::from_str_radix(&info.extra_raw, 16) {
                    info.sensor_id = Some(sensor_hex(id.to_be_bytes()));
                    info.extra_raw.clear();
                }
            }
            Times::Stored(info)
        }
        (t, _) => t,
    }
}

/// Anfrage fuer die eingelernten Sensor-IDs (KWP readDataByLocalIdentifier 0x01).
pub const SENSOR_ID_REQUEST: &str = "2101";

/// Inhalt der RDKS-Botschaft TPM_A1 (CAN 0x2FF), Belegung siehe doc/rdks_451.md.
#[derive(Debug, Clone, PartialEq)]
pub struct TpmA1 {
    /// Byte 0 oben: Meldungsanforderung (0 keine, 5 Fehler, 6 voruebergehend nicht
    /// verfuegbar, 15 ungueltig).
    pub message: u8,
    /// Byte 0 unten: Zustand (6 aktiv, 5 Stoerung, 15 Hochlauf).
    pub state: u8,
    /// Byte 1 Bit 5: Stoerungslampe angefordert.
    pub malfunction_lamp: bool,
    /// Byte 1 Bit 3: Druckverlustlampe angefordert.
    pub pressure_lamp: bool,
    /// Druck je Rad (vorne links, vorne rechts, hinten links, hinten rechts) in kPa,
    /// None ohne Signal.
    pub kpa: [Option<f32>; 4],
}

/// Zustand 15: Hochlauf-Frame, die Druckbytes gelten nicht.
const STATE_STARTUP: u8 = 15;

/// Dekodiert einen TPM_A1-Frame; None, wenn er zu kurz ist (unter 7 Byte). Druckbytes
/// 3 bis 6 zaehlen 2,5 kPa je Schritt; 0xFF heisst kein Signal, 0xFE gilt wie im Plugin
/// ebenfalls nicht als Messwert (635 kPa waeren unplausibel).
pub fn decode_tpm_a1(frame: &[u8]) -> Option<TpmA1> {
    let &[b0, b1, _, vl, vr, hl, hr, ..] = frame else {
        return None;
    };
    let kpa = [vl, vr, hl, hr].map(|raw| (raw < 0xFE).then(|| f32::from(raw) * 2.5));
    Some(TpmA1 {
        message: b0 >> 4,
        state: b0 & 0x0F,
        malfunction_lamp: b1 & 0x20 != 0,
        pressure_lamp: b1 & 0x08 != 0,
        kpa,
    })
}

/// Zustand und Meldung "Stoerung" nach doc/rdks_451.md.
const FAULT: u8 = 5;
/// Meldung "voruebergehend nicht verfuegbar" (beobachtet nach langer Standzeit).
const MESSAGE_UNAVAILABLE: u8 = 6;
/// Beobachteter Normalfall: keine Meldung, Zustand aktiv.
const MESSAGE_NONE: u8 = 0;
const STATE_ACTIVE: u8 = 6;

/// Normal nur fuer die beobachtete Kombination (Meldung 0, Zustand 6). Alles, was weder
/// Stoerung noch Hochlauf noch "nicht verfuegbar" ist, bleibt nicht deutbar statt normal.
fn state_of(t: &TpmA1) -> RdksState {
    if t.state == STATE_STARTUP {
        RdksState::Startup
    } else if t.pressure_lamp {
        RdksState::PressureLoss
    } else if t.malfunction_lamp {
        RdksState::Fault
    } else if t.state == FAULT || t.message == FAULT {
        RdksState::FaultNoLamp
    } else if t.message == MESSAGE_UNAVAILABLE {
        RdksState::Unavailable
    } else if t.message == MESSAGE_NONE && t.state == STATE_ACTIVE {
        RdksState::Normal
    } else {
        RdksState::Unknown
    }
}

/// RDKS-Zustand fuer die Zeile ueber den Raedern.
#[derive(serde::Serialize, Clone, Copy, Debug, PartialEq)]
pub enum RdksState {
    Normal,
    /// Stoerungslampe angefordert.
    Fault,
    /// Zustand oder Meldung "Stoerung", aber keine Lampe angefordert.
    FaultNoLamp,
    /// Druckverlustlampe angefordert.
    PressureLoss,
    /// Hochlauf-Frame (Zustand 15).
    Startup,
    /// Zuendung aus (v.e.on = no): die Werte sind der letzte bekannte Stand.
    IgnitionOff,
    /// Metrik v.e.on fehlt oder ist leer: Zuendung unbekannt, der Frame gilt nicht als
    /// aktuell.
    IgnitionUnknown,
    /// Kein (lesbarer) 0x2FF-Frame im OVMS.
    NoFrame,
    /// Meldung 6: das RDKS ist voruebergehend nicht verfuegbar (nach langer Standzeit).
    Unavailable,
    /// Weder Stoerung noch der beobachtete Normalfall (Meldung 0, Zustand 6), zum Beispiel
    /// Meldung 15 (ungueltig): nicht deutbar, der Rohframe steht im Tooltip.
    Unknown,
}

/// Herkunft des Drucks eines Rades.
#[derive(serde::Serialize, Clone, Copy, Debug, PartialEq)]
pub enum TyreSource {
    /// Gueltig im letzten 0x2FF-Frame bei eingeschalteter Zuendung.
    Current,
    /// Letzter echter Wert aus der Metrik v.t.pressure (vom Plugin tpms451.js).
    LastKnown,
    /// Der aktuelle Frame meldet das Rad ohne Signal, und es gibt keinen letzten Wert.
    NoSignal,
    /// Kein aktueller Frame und kein letzter Wert: keine Aussage ueber den Sensor.
    NoValue,
}

/// Ein Rad der Reifendruck-Karte.
#[derive(serde::Serialize, Clone, Debug, PartialEq)]
pub struct Wheel {
    pub label: String,
    /// Druck in kPa (die Oberflaeche zeigt bar), None ohne Wert.
    pub kpa: Option<f32>,
    pub source: TyreSource,
    /// Das RDKS fordert fuer dieses Rad eine Warnlampe an.
    pub warn: bool,
}

/// Reifendruck-Karte: RDKS-Zustand und je Rad Druck und Herkunft.
#[derive(serde::Serialize, Clone, Debug, PartialEq)]
pub struct TyreReport {
    /// Das OVMS hat geantwortet; sonst sind die Raeder leer.
    pub available: bool,
    pub state: RdksState,
    /// Vorne links, vorne rechts, hinten links, hinten rechts.
    pub wheels: Vec<Wheel>,
    /// Letzter 0x2FF-Frame wie im OVMS ("06 c0 04 5a 57 59 59 fe"), sonst None.
    pub frame: Option<String>,
}

impl TyreReport {
    /// Keine Antwort vom OVMS.
    pub fn unavailable() -> Self {
        TyreReport {
            available: false,
            state: RdksState::NoFrame,
            wheels: Vec::new(),
            frame: None,
        }
    }
}

/// Reifendruck-Karte aus dem letzten 0x2FF-Frame, dem Zuendungszustand (Metrik v.e.on)
/// und dem letzten bekannten Stand des Plugins (Metriken v.t.pressure, v.t.alert).
///
/// `ignition` ist die Metrik v.e.on (None, wenn sie fehlt oder leer ist). Aktuell ist ein
/// Rad nur, wenn es im letzten Frame gueltig ist UND die Zuendung sicher an ist: Das OVMS
/// behaelt den letzten Frame auch nach Zuendung aus. Sonst gilt der letzte bekannte Wert
/// aus der Metrik, sonst gibt es keinen Wert. "Kein Signal" steht nur, wenn ein aktueller
/// Frame das Rad als fehlend meldet; ohne aktuellen Frame waere das eine Behauptung ueber
/// den Sensor ohne Beleg. Die Warnung je Rad kommt bei aktuellem Frame aus dessen
/// Lampenbits (wie im Plugin: Druckverlust alle Raeder, Stoerung die Raeder ohne Signal),
/// sonst aus der Metrik v.t.alert.
pub fn tyre_report(
    frame: Option<&[u8]>,
    ignition: Option<bool>,
    last_kpa: [Option<f32>; 4],
    last_warn: [bool; 4],
) -> TyreReport {
    let decoded = frame.and_then(decode_tpm_a1);
    let live = decoded
        .as_ref()
        .filter(|t| ignition == Some(true) && t.state != STATE_STARTUP);
    let state = match (&decoded, ignition) {
        (_, None) => RdksState::IgnitionUnknown,
        (_, Some(false)) => RdksState::IgnitionOff,
        (None, Some(true)) => RdksState::NoFrame,
        (Some(t), Some(true)) => state_of(t),
    };
    let wheels = (0..4)
        .map(|i| {
            let current = live.and_then(|t| t.kpa[i]);
            let (kpa, source) = match (current, last_kpa[i]) {
                (Some(v), _) => (Some(v), TyreSource::Current),
                (None, Some(v)) => (Some(v), TyreSource::LastKnown),
                (None, None) if live.is_some() => (None, TyreSource::NoSignal),
                (None, None) => (None, TyreSource::NoValue),
            };
            let warn = match live {
                Some(t) => t.pressure_lamp || (t.malfunction_lamp && current.is_none()),
                None => last_warn[i],
            };
            Wheel {
                label: WHEELS[i].to_string(),
                kpa,
                source,
                warn,
            }
        })
        .collect();
    TyreReport {
        available: true,
        state,
        wheels,
        frame: frame.map(|b| {
            b.iter()
                .map(|x| format!("{x:02x}"))
                .collect::<Vec<_>>()
                .join(" ")
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testdata::*;
    use crate::times::{parse_kwp_env, TimeInfo, Times};

    /// Frame aus Hex wie in `re list` ("06 c0 04 ...").
    fn frame(hex: &str) -> Vec<u8> {
        hex.split_whitespace()
            .map(|t| u8::from_str_radix(t, 16).expect("Hex"))
            .collect()
    }
    // Echte 0x2FF-Frames (doc/rdks_451.md).
    const NORMAL: &str = "06 c0 04 5a 57 59 59 fe";
    const ONLY_HR: &str = "06 c0 04 ff ff ff 81 fe";
    const FAULT_0808: &str = "55 e0 04 66 64 ff ff fe";
    const STARTUP: &str = "0f c0 04 ff ff ff ff ff";
    const AFTER_STANDSTILL: &str = "66 c0 04 ff ff ff ff fe";
    /// Metrik v.t.pressure "2.725,2.775,3.05,3.225bar" in kPa.
    const METRIC_KPA: [Option<f32>; 4] = [Some(272.5), Some(277.5), Some(305.0), Some(322.5)];
    const NO_KPA: [Option<f32>; 4] = [None; 4];
    const NO_WARN: [bool; 4] = [false; 4];

    #[test]
    fn tpm_a1_normal_frame() {
        let t = decode_tpm_a1(&frame(NORMAL)).expect("Frame");
        assert_eq!((t.message, t.state), (0, 6));
        assert!(!t.malfunction_lamp && !t.pressure_lamp);
        // 2,5 kPa je Schritt: 0x5a = 90 -> 225 kPa.
        assert_eq!(t.kpa, [Some(225.0), Some(217.5), Some(222.5), Some(222.5)]);
    }
    #[test]
    fn tpm_a1_only_rear_right_has_signal() {
        let t = decode_tpm_a1(&frame(ONLY_HR)).expect("Frame");
        assert_eq!(t.kpa, [None, None, None, Some(322.5)]);
    }
    #[test]
    fn tpm_a1_fault_with_lamp_0808() {
        // Stoerung mit Lampe (08.08.2026): beide Hinterraeder ohne Signal.
        let t = decode_tpm_a1(&frame(FAULT_0808)).expect("Frame");
        assert_eq!((t.message, t.state), (5, 5));
        assert!(t.malfunction_lamp, "b1 Bit 5 (0x20)");
        assert!(!t.pressure_lamp);
        assert_eq!(t.kpa, [Some(255.0), Some(250.0), None, None]);
    }
    #[test]
    fn tpm_a1_startup_and_after_standstill() {
        let t = decode_tpm_a1(&frame(STARTUP)).expect("Frame");
        assert_eq!((t.message, t.state), (0, 15));
        assert_eq!(t.kpa, NO_KPA);
        let t = decode_tpm_a1(&frame(AFTER_STANDSTILL)).expect("Frame");
        assert_eq!((t.message, t.state), (6, 6));
        assert!(!t.malfunction_lamp && !t.pressure_lamp);
        assert_eq!(t.kpa, NO_KPA);
    }
    #[test]
    fn tpm_a1_pressure_lamp_and_reserved_fe() {
        // b1 Bit 3 (0x08) = Druckverlustlampe. 0xFE ist wie im Plugin kein Messwert.
        let t = decode_tpm_a1(&frame("06 c8 04 fe 57 59 59 fe")).expect("Frame");
        assert!(t.pressure_lamp && !t.malfunction_lamp);
        assert_eq!(t.kpa[0], None);
        assert_eq!(t.kpa[1], Some(217.5));
    }
    #[test]
    fn tpm_a1_too_short_is_none() {
        assert_eq!(decode_tpm_a1(&frame("06 c0 04 5a 57 59")), None);
        assert_eq!(decode_tpm_a1(&[]), None);
    }

    fn sources(r: &TyreReport) -> Vec<TyreSource> {
        r.wheels.iter().map(|w| w.source).collect()
    }
    fn kpas(r: &TyreReport) -> Vec<Option<f32>> {
        r.wheels.iter().map(|w| w.kpa).collect()
    }
    fn warns(r: &TyreReport) -> Vec<bool> {
        r.wheels.iter().map(|w| w.warn).collect()
    }
    use TyreSource::{Current, LastKnown, NoSignal, NoValue};

    #[test]
    fn report_normal_with_ignition_is_current() {
        let r = tyre_report(Some(&frame(NORMAL)), Some(true), METRIC_KPA, NO_WARN);
        assert!(r.available);
        assert_eq!(r.state, RdksState::Normal);
        assert_eq!(sources(&r), [Current; 4]);
        // Aktuelle Werte kommen aus dem Frame, nicht aus der Metrik.
        assert_eq!(
            kpas(&r),
            [Some(225.0), Some(217.5), Some(222.5), Some(222.5)]
        );
        assert_eq!(warns(&r), [false; 4]);
        let labels: Vec<&str> = r.wheels.iter().map(|w| w.label.as_str()).collect();
        assert_eq!(
            labels,
            [
                "vorne links",
                "vorne rechts",
                "hinten links",
                "hinten rechts"
            ]
        );
        assert_eq!(r.frame.as_deref(), Some(NORMAL));
    }
    #[test]
    fn report_missing_wheels_fall_back_to_last_known_then_no_signal() {
        let r = tyre_report(Some(&frame(ONLY_HR)), Some(true), METRIC_KPA, NO_WARN);
        assert_eq!(r.state, RdksState::Normal);
        assert_eq!(sources(&r), [LastKnown, LastKnown, LastKnown, Current]);
        assert_eq!(
            kpas(&r),
            [Some(272.5), Some(277.5), Some(305.0), Some(322.5)]
        );
        // Ohne Metrik (Plugin hat die Raeder nie gesehen): kein Signal, kein Wert.
        let r = tyre_report(Some(&frame(ONLY_HR)), Some(true), NO_KPA, NO_WARN);
        assert_eq!(sources(&r), [NoSignal, NoSignal, NoSignal, Current]);
        assert_eq!(kpas(&r), [None, None, None, Some(322.5)]);
    }
    #[test]
    fn report_fault_lamp_warns_wheels_without_signal() {
        let r = tyre_report(Some(&frame(FAULT_0808)), Some(true), METRIC_KPA, NO_WARN);
        assert_eq!(r.state, RdksState::Fault);
        assert_eq!(sources(&r), [Current, Current, LastKnown, LastKnown]);
        assert_eq!(
            kpas(&r),
            [Some(255.0), Some(250.0), Some(305.0), Some(322.5)]
        );
        assert_eq!(warns(&r), [false, false, true, true]);
    }
    #[test]
    fn report_pressure_lamp_warns_all_wheels() {
        let r = tyre_report(
            Some(&frame("06 c8 04 5a 57 59 59 fe")),
            Some(true),
            NO_KPA,
            NO_WARN,
        );
        assert_eq!(r.state, RdksState::PressureLoss);
        assert_eq!(warns(&r), [true; 4]);
        // Beide Lampen: der Druckverlust geht vor.
        let r = tyre_report(
            Some(&frame("55 e8 04 5a 57 59 59 fe")),
            Some(true),
            NO_KPA,
            NO_WARN,
        );
        assert_eq!(r.state, RdksState::PressureLoss);
    }
    #[test]
    fn report_fault_state_without_lamp() {
        // Zustand 5 (Stoerung) ohne Lampenbit: keine Lampe behaupten, aber auch nicht "normal".
        let r = tyre_report(
            Some(&frame("55 c0 04 5a 57 59 59 fe")),
            Some(true),
            NO_KPA,
            NO_WARN,
        );
        assert_eq!(r.state, RdksState::FaultNoLamp);
        assert_eq!(warns(&r), [false; 4]);
    }
    #[test]
    fn report_startup_frame_uses_last_known_state() {
        let r = tyre_report(
            Some(&frame(STARTUP)),
            Some(true),
            METRIC_KPA,
            [false, false, true, true],
        );
        assert_eq!(r.state, RdksState::Startup);
        assert_eq!(sources(&r), [LastKnown; 4]);
        assert_eq!(warns(&r), [false, false, true, true]);
    }
    #[test]
    fn report_after_standstill_without_metric_has_no_signal() {
        // Meldung 6 (vorübergehend nicht verfügbar): das RDKS meldet selbst, dass es noch
        // nichts weiß. Das ist kein Normalbetrieb.
        let r = tyre_report(Some(&frame(AFTER_STANDSTILL)), Some(true), NO_KPA, NO_WARN);
        assert_eq!(r.state, RdksState::Unavailable);
        assert_eq!(sources(&r), [NoSignal; 4]);
        assert_eq!(kpas(&r), [None; 4]);
    }
    #[test]
    fn report_normal_only_for_the_observed_normal_frame() {
        // Normal heißt: keine Meldung (0) und Zustand aktiv (6), wie im echten Frame.
        // Meldung 15 (ungültig) und nie beobachtete Werte sind nicht deutbar, nicht normal.
        for hex in [
            "f6 c0 04 5a 57 59 59 fe",
            "16 c0 04 5a 57 59 59 fe",
            "00 c0 04 5a 57 59 59 fe",
            "03 c0 04 5a 57 59 59 fe",
        ] {
            let r = tyre_report(Some(&frame(hex)), Some(true), NO_KPA, NO_WARN);
            assert_eq!(r.state, RdksState::Unknown, "{hex}");
        }
        // Lampen und Störung gehen weiterhin vor.
        let r = tyre_report(
            Some(&frame("f6 e0 04 5a 57 59 59 fe")),
            Some(true),
            NO_KPA,
            NO_WARN,
        );
        assert_eq!(r.state, RdksState::Fault);
        let r = tyre_report(
            Some(&frame("65 c0 04 5a 57 59 59 fe")),
            Some(true),
            NO_KPA,
            NO_WARN,
        );
        assert_eq!(r.state, RdksState::FaultNoLamp);
    }
    #[test]
    fn report_ignition_off_never_calls_frame_values_current() {
        // Der gespeicherte Frame ist alt: ohne Zuendung zaehlt nur der letzte bekannte Stand.
        let r = tyre_report(
            Some(&frame(NORMAL)),
            Some(false),
            METRIC_KPA,
            [false, false, false, true],
        );
        assert_eq!(r.state, RdksState::IgnitionOff);
        assert_eq!(sources(&r), [LastKnown; 4]);
        assert_eq!(
            kpas(&r),
            [Some(272.5), Some(277.5), Some(305.0), Some(322.5)]
        );
        assert_eq!(warns(&r), [false, false, false, true]);
        assert_eq!(r.frame.as_deref(), Some(NORMAL));
        // Ohne Metrik: kein Wert, und keine Aussage ueber die Sensoren (das RDKS laeuft nicht).
        let r = tyre_report(Some(&frame(NORMAL)), Some(false), NO_KPA, NO_WARN);
        assert_eq!(sources(&r), [NoValue; 4]);
        assert_eq!(kpas(&r), [None; 4]);
    }
    #[test]
    fn report_unknown_ignition_is_its_own_state() {
        // v.e.on fehlt oder ist leer: weder "Zuendung aus" behaupten noch den alten Frame
        // als aktuell ausgeben.
        let r = tyre_report(Some(&frame(NORMAL)), None, METRIC_KPA, NO_WARN);
        assert_eq!(r.state, RdksState::IgnitionUnknown);
        assert_eq!(sources(&r), [LastKnown; 4]);
        let r = tyre_report(None, None, NO_KPA, NO_WARN);
        assert_eq!(r.state, RdksState::IgnitionUnknown);
        assert_eq!(sources(&r), [NoValue; 4]);
    }
    #[test]
    fn no_signal_only_while_the_rdks_reports_the_wheel_missing() {
        // "kein Signal" ist eine Aussage ueber den Sensor und gilt nur, wenn ein aktueller
        // Frame das Rad als fehlend meldet. Ohne aktuellen Frame gibt es nur "kein Wert".
        let r = tyre_report(Some(&frame(ONLY_HR)), Some(true), NO_KPA, NO_WARN);
        assert_eq!(sources(&r), [NoSignal, NoSignal, NoSignal, Current]);
        for (f, on) in [
            (None, Some(true)),
            (Some(frame(STARTUP)), Some(true)),
            (Some(frame(ONLY_HR)), Some(false)),
            (Some(frame(ONLY_HR)), None),
        ] {
            let r = tyre_report(f.as_deref(), on, NO_KPA, NO_WARN);
            assert_eq!(sources(&r), [NoValue; 4], "{f:?} {on:?}");
        }
    }
    #[test]
    fn report_without_frame() {
        let r = tyre_report(None, Some(true), METRIC_KPA, NO_WARN);
        assert_eq!(r.state, RdksState::NoFrame);
        assert_eq!(sources(&r), [LastKnown; 4]);
        assert_eq!(r.frame, None);
        // Zu kurzer Frame: nicht deutbar, aber als Rohtext sichtbar.
        let r = tyre_report(Some(&frame("06 c0 04")), Some(true), NO_KPA, NO_WARN);
        assert_eq!(r.state, RdksState::NoFrame);
        assert_eq!(sources(&r), [NoValue; 4]);
        assert_eq!(r.frame.as_deref(), Some("06 c0 04"));
        // Zuendung aus geht vor.
        let r = tyre_report(None, Some(false), NO_KPA, NO_WARN);
        assert_eq!(r.state, RdksState::IgnitionOff);
    }
    #[test]
    fn unavailable_report_is_empty() {
        let r = TyreReport::unavailable();
        assert!(!r.available);
        assert!(r.wheels.is_empty());
        assert_eq!(r.frame, None);
    }
    #[test]
    fn tyre_report_json_matches_frontend_contract() {
        // Feldnamen und Werte, die src/lib/types.ts erwartet.
        let r = tyre_report(Some(&frame(FAULT_0808)), Some(true), METRIC_KPA, NO_WARN);
        let v = serde_json::to_value(&r).expect("serialisierbar");
        assert_eq!(v["available"], true);
        assert_eq!(v["state"], "Fault");
        assert_eq!(v["frame"], FAULT_0808);
        assert_eq!(v["wheels"][0]["label"], "vorne links");
        assert_eq!(v["wheels"][0]["kpa"], 255.0);
        assert_eq!(v["wheels"][0]["source"], "Current");
        assert_eq!(v["wheels"][0]["warn"], false);
        assert_eq!(v["wheels"][3]["source"], "LastKnown");
        assert_eq!(v["wheels"][3]["warn"], true);
        let v = serde_json::to_value(tyre_report(None, Some(false), NO_KPA, NO_WARN)).unwrap();
        assert_eq!(v["state"], "IgnitionOff");
        assert!(v["frame"].is_null());
        assert!(v["wheels"][0]["kpa"].is_null());
        assert_eq!(v["wheels"][0]["source"], "NoValue");
        let v = serde_json::to_value(tyre_report(
            Some(&frame(ONLY_HR)),
            Some(true),
            NO_KPA,
            NO_WARN,
        ))
        .unwrap();
        assert_eq!(v["wheels"][0]["source"], "NoSignal");
        let v = serde_json::to_value(tyre_report(None, None, NO_KPA, NO_WARN)).unwrap();
        assert_eq!(v["state"], "IgnitionUnknown");
        let states = [
            RdksState::Normal,
            RdksState::Fault,
            RdksState::FaultNoLamp,
            RdksState::PressureLoss,
            RdksState::Startup,
            RdksState::IgnitionOff,
            RdksState::NoFrame,
            RdksState::Unavailable,
            RdksState::Unknown,
            RdksState::IgnitionUnknown,
        ];
        let names: Vec<serde_json::Value> = states
            .iter()
            .map(|s| serde_json::to_value(s).unwrap())
            .collect();
        assert_eq!(
            names,
            [
                "Normal",
                "Fault",
                "FaultNoLamp",
                "PressureLoss",
                "Startup",
                "IgnitionOff",
                "NoFrame",
                "Unavailable",
                "Unknown",
                "IgnitionUnknown"
            ]
        );
    }

    #[test]
    fn sensor_ids_real_2101() {
        // Antwort auf 2101 (26.09.): vier eingelernte IDs, je 4 Byte big endian.
        let b = [
            0x00, 0x5c, 0xb3, 0x8e, 0x00, 0x5c, 0xc7, 0x91, 0x00, 0x5c, 0xd2, 0xa4, 0x00, 0x5c,
            0xe8, 0x9b,
        ];
        assert_eq!(
            parse_sensor_ids(&b),
            ["05CB38E", "05CC791", "05CD2A4", "05CE89B"]
        );
    }
    #[test]
    fn sensor_ids_drop_partial_tail() {
        // Unvollstaendige 4er-Gruppe am Ende ist kein Sensor.
        assert_eq!(
            parse_sensor_ids(&[0x00, 0x5c, 0xb3, 0x8e, 0x01, 0x02]),
            ["05CB38E"]
        );
        assert!(parse_sensor_ids(&[]).is_empty());
    }

    /// Kette wie im Betrieb: generische KWP-Deutung, dann RDKS-Sensorfeld.
    fn rdks_times(msg: &[u8]) -> (u8, u8, u8, Times) {
        let (hi, lo, st, t) = parse_kwp_env(msg).expect("57-Antwort");
        (hi, lo, st, with_sensor(hi, lo, t))
    }
    fn stored(t: Times) -> TimeInfo {
        match t {
            Times::Stored(i) => i,
            other => panic!("erwartet Stored, war {other:?}"),
        }
    }
    fn info(first_km: u32, last_km: u32, count: u8, cycles: u8, lead_raw: u8) -> TimeInfo {
        TimeInfo {
            first_km,
            last_km,
            count,
            cycles_since_last: cycles,
            cycles_saturated: cycles == 0xFF,
            lead_raw,
            sensor_id: None,
            wheel: None,
            extra_raw: String::new(),
            more_raw: String::new(),
        }
    }

    #[test]
    fn env_real_a279() {
        let (hi, lo, st, t) = rdks_times(&MSG_A279);
        assert_eq!((hi, lo, st), (0xA2, 0x79, 0x20));
        assert_eq!(stored(t), info(79152, 80416, 16, 13, 0x01));
    }
    #[test]
    fn env_real_d131() {
        // Kein Sensor-Code: die Zusatzbytes bleiben roh.
        let (hi, lo, st, t) = rdks_times(&MSG_D131);
        assert_eq!((hi, lo, st), (0xD1, 0x31, 0x20));
        assert_eq!(
            stored(t),
            TimeInfo {
                extra_raw: "00000001".to_string(),
                ..info(79152, 79152, 1, 255, 0x00)
            }
        );
    }
    #[test]
    fn env_real_d164() {
        let (hi, lo, st, t) = rdks_times(&MSG_D164);
        assert_eq!((hi, lo, st), (0xD1, 0x64, 0x20));
        assert_eq!(
            stored(t),
            TimeInfo {
                sensor_id: Some("05CE89B".to_string()),
                wheel: Some("hinten links".to_string()),
                ..info(79328, 80432, 19, 10, 0x00)
            }
        );
    }
    #[test]
    fn env_real_d165() {
        let (hi, lo, st, t) = rdks_times(&MSG_D165);
        assert_eq!((hi, lo, st), (0xD1, 0x65, 0x20));
        assert_eq!(
            stored(t),
            TimeInfo {
                sensor_id: Some("05CD2A4".to_string()),
                wheel: Some("hinten rechts".to_string()),
                ..info(79312, 80208, 17, 77, 0x00)
            }
        );
    }
    #[test]
    fn env_sensor_code_without_sensor() {
        // U1162 mit FF FF FF FF: Rad bekannt, aber keine Sensor-ID und kein Zusatz.
        let mut m = MSG_D164;
        m[3] = 0x62;
        m[12..16].copy_from_slice(&[0xFF; 4]);
        let e = stored(rdks_times(&m).3);
        assert_eq!(e.wheel.as_deref(), Some("vorne links"));
        assert_eq!(e.sensor_id, None);
        assert_eq!(e.extra_raw, "");
        // U1163 = vorne rechts.
        m[3] = 0x63;
        assert_eq!(
            stored(rdks_times(&m).3).wheel.as_deref(),
            Some("vorne rechts")
        );
    }
    #[test]
    fn with_sensor_leaves_other_results_alone() {
        // Nur gelesene Zeitangaben bekommen ein Rad; alles andere bleibt, wie es ist.
        for t in [
            Times::NotStored,
            Times::Missing,
            Times::Unreadable("01 13".into()),
        ] {
            assert_eq!(with_sensor(0xD1, 0x64, t.clone()), t);
        }
        // Sensor-Code mit ungewoehnlich langem Zusatz: Rad ja, Zusatz bleibt roh.
        let odd = TimeInfo {
            extra_raw: "005CE89BAA".into(),
            ..info(1, 2, 3, 4, 0)
        };
        let e = stored(with_sensor(0xD1, 0x64, Times::Stored(odd)));
        assert_eq!(e.wheel.as_deref(), Some("hinten links"));
        assert_eq!(e.sensor_id, None);
        assert_eq!(e.extra_raw, "005CE89BAA");
    }
}
