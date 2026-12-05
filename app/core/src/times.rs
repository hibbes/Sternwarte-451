//! Zeitangaben je Fehler: wie oft und bei welchem Kilometerstand ein Fehler auftrat.
//!
//! Die Steuergeraete speichern kein Datum und keine Uhrzeit, nur Kilometerstaende (16 km
//! je Schritt), die Haeufigkeit und die Fahrzyklen seit dem letzten Auftreten. Derselbe
//! 7-Byte-Block steckt in beiden Protokollen:
//! - UDS: ReadDTCInformation `19 06 <DTC 3 Byte> FF`, Extended Data Record 01. Geht ueber
//!   den normalen OVMS-Poller (Service 0x19 mit 8-Bit-PID 0x06, Antwort `59 06 ...`).
//! - KWP2000: readStatusOfDTC `17 <hi> <lo>`, Antwort `57 01 <hi> <lo> <status> <Block>`.
//!   Die verwirft der OVMS-Poller, deshalb nur ueber den experimentellen Mitschnitt.

/// Kilometer je LSB (einziger Faktor, der zu allen Kilometerstaenden der Live-Daten vom
/// 26.09. passt, UDS wie KWP).
pub const KM_PER_LSB: u32 = 16;

/// Laenge des gemeinsamen Blocks: Vorbyte, km erstes (2), km letztes (2), Haeufigkeit,
/// Fahrzyklen seit dem letzten Auftreten.
const BLOCK_LEN: usize = 7;

/// Zeitangaben eines Fehlers.
#[derive(serde::Serialize, Clone, Debug, PartialEq)]
pub struct TimeInfo {
    /// Kilometerstand beim ersten Auftreten.
    pub first_km: u32,
    /// Kilometerstand beim letzten Auftreten.
    pub last_km: u32,
    /// Haeufigkeit.
    pub count: u8,
    /// Fahrzyklen seit dem letzten Auftreten (255 = gesaettigt, "255 oder mehr").
    pub cycles_since_last: u8,
    pub cycles_saturated: bool,
    /// Erstes Byte des Blocks, Bedeutung unbekannt, roh durchgereicht.
    pub lead_raw: u8,
    /// RDKS: Sensor-ID (7 Hex-Stellen) bei den sensorbezogenen Codes U1162 bis U1165.
    pub sensor_id: Option<String>,
    /// RDKS: Rad zum sensorbezogenen Code ("vorne links" ...).
    pub wheel: Option<String>,
    /// KWP: fehlerspezifische Bytes hinter dem Block, roh ohne Leerzeichen; leer, wenn
    /// keine da sind, sie nur FF sind oder als Sensor-ID gedeutet wurden.
    pub extra_raw: String,
    /// UDS: weitere Datensaetze hinter Record 01 (herstellerspezifisch), roh mit
    /// Leerzeichen; sonst leer.
    pub more_raw: String,
}

/// Ergebnis der Zeitabfrage fuer EINEN Fehler.
#[derive(serde::Serialize, Clone, Debug, PartialEq)]
#[serde(tag = "kind", content = "value")]
pub enum Times {
    /// Zeitangaben gelesen.
    Stored(TimeInfo),
    /// Das Steuergeraet hat geantwortet, aber keine Zeitangaben gespeichert.
    NotStored,
    /// Antwort da, aber nicht deutbar: die Rohbytes.
    Unreadable(String),
    /// Das Steuergeraet lehnt die Anfrage ab (Negativantwort, NRC).
    Rejected(u8),
    /// Keine Antwort auf die Anfrage.
    Missing,
}

/// Bytes als Hex mit Leerzeichen ("0D 28 FB").
pub fn hex_spaced(b: &[u8]) -> String {
    b.iter()
        .map(|x| format!("{x:02X}"))
        .collect::<Vec<_>>()
        .join(" ")
}

fn all_ff(b: &[u8]) -> bool {
    b.iter().all(|x| *x == 0xFF)
}

/// Kilometerwert "nicht gespeichert".
const KM_UNSET: u16 = 0xFFFF;

/// Der gemeinsame 7-Byte-Block; None, wenn er zu kurz ist, nur aus FF besteht oder nicht
/// plausibel ist: ein Kilometerwert FFFF (nicht gespeichert) oder ein erstes Auftreten
/// nach dem letzten. Dann ist der Block kuerzer als gedacht (beim CSHV hat Record 01 nur
/// 4 Byte) oder anders aufgebaut, und die Bytes blieben besser roh, statt erfundene
/// Kilometerstaende zu zeigen.
fn parse_block(e: &[u8]) -> Option<TimeInfo> {
    let e: &[u8; BLOCK_LEN] = e.get(..BLOCK_LEN)?.try_into().ok()?;
    if all_ff(e) {
        return None;
    }
    let (first, last) = (
        u16::from_be_bytes([e[1], e[2]]),
        u16::from_be_bytes([e[3], e[4]]),
    );
    if first == KM_UNSET || last == KM_UNSET || first > last {
        return None;
    }
    let km = |raw: u16| u32::from(raw) * KM_PER_LSB;
    Some(TimeInfo {
        first_km: km(first),
        last_km: km(last),
        count: e[5],
        cycles_since_last: e[6],
        cycles_saturated: e[6] == 0xFF,
        lead_raw: e[0],
        sensor_id: None,
        wheel: None,
        extra_raw: String::new(),
        more_raw: String::new(),
    })
}

/// Record-Nummer des Standard-Blocks in der UDS-Antwort.
const UDS_RECORD: u8 = 0x01;

/// UDS: deutet die OVMS-Antwort auf `19 06 <DTC> FF` (SID und PID abgestreift):
/// DTC (3 Byte), Status, Record-Nummer 01, 7 Byte Block, danach evtl. weitere Records.
/// None, wenn Record 01 fehlt, zu kurz ist, nur aus FF besteht (nicht gespeichert) oder
/// nicht plausibel ist (siehe parse_block).
pub fn parse_extended_record(bytes: &[u8]) -> Option<TimeInfo> {
    if bytes.get(4) != Some(&UDS_RECORD) {
        return None;
    }
    let mut t = parse_block(&bytes[5..])?;
    t.more_raw = hex_spaced(bytes.get(5 + BLOCK_LEN..).unwrap_or_default());
    Some(t)
}

/// UDS: Ergebnis fuer den angefragten Fehler `dtc` aus der OVMS-Antwort auf `19 06`.
/// Nur DTC und Status (kein Record) oder ein Record 01 aus lauter FF heisst: nichts
/// gespeichert. Alles, was nicht zum angefragten Fehler passt oder nicht plausibel ist,
/// bleibt roh.
pub fn uds_times(dtc: [u8; 3], bytes: &[u8]) -> Times {
    let raw = || Times::Unreadable(hex_spaced(bytes));
    if bytes.len() < 4 || bytes[..3] != dtc {
        return raw();
    }
    if bytes.len() == 4 {
        return Times::NotStored;
    }
    if bytes[4] != UDS_RECORD {
        return raw();
    }
    let block = &bytes[5..bytes.len().min(5 + BLOCK_LEN)];
    if all_ff(block) {
        return Times::NotStored;
    }
    parse_extended_record(bytes).map_or_else(raw, Times::Stored)
}

/// KWP: deutet eine reassemblierte Antwort auf `17 <hi> <lo>`:
/// `57 01 <hi> <lo> <status> <Block> [fehlerspezifische Bytes]`. Die Laenge kommt aus
/// dem ISO-TP-Rahmen (Klima 12 Byte, RDKS 16 Byte). Liefert (DTC-High, DTC-Low,
/// Status, Ergebnis) oder None, wenn die Nachricht nicht diese Form hat.
pub fn parse_kwp_env(msg: &[u8]) -> Option<(u8, u8, u8, Times)> {
    if msg.len() < 5 || msg[0] != 0x57 || msg[1] != 0x01 {
        return None;
    }
    let (hi, lo, status) = (msg[2], msg[3], msg[4]);
    let e = &msg[5..];
    let times = if all_ff(e) {
        Times::NotStored
    } else {
        match parse_block(e) {
            Some(mut t) => {
                let tail = &e[BLOCK_LEN..];
                if !all_ff(tail) {
                    t.extra_raw = tail.iter().map(|b| format!("{b:02X}")).collect();
                }
                Times::Stored(t)
            }
            None => Times::Unreadable(hex_spaced(e)),
        }
    };
    Some((hi, lo, status, times))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ovms::{parse_ovms_output, OvmsResult};

    fn data(out: &str) -> Vec<u8> {
        match parse_ovms_output(out) {
            OvmsResult::Data(b) => b,
            other => panic!("erwartet Data, war {other:?}"),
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

    // Echte OVMS-Antworten auf 1906<DTC>FF vom 26.09.2026 (Zuendung an).
    const NLG6: &str = "61a[483] 19060d28fbff: Response:\n0d 28 fb 28 01 01 13 a3 13 a3 09 28 02 02 04 6b | .(.(.......(...k\n01 03 03 ff 70 4a 00 00 00 00 00 00 00 00 0f 4f | ....pJ.........O\n09 7c 0a 08 09 6d ff 03 03 04 6b 01 03 03 ff 6f | .|...m....k....o\n4a 00 00 00 00 00 00 00 00 0f 4e 09 86 0a 00 09 | J.........N.....\n63 ff 00 01 1f 01 80 00 00 00 00 01 86 3b b9 d4 | c............;..\nb9 27 54 26 19 10 33 00 00 c0                   | .'T&..3...      \n";
    const KOM: &str = "75a[4ab] 1906c10000ff: Response:\nc1 00 00 28 01 00 13 a7 13 a7 01 09             | ...(........    \n";
    const CSHV: &str = "62d[62f] 19069f6716ff: Response:\n9f 67 16 08 01 ff ff ff ff                      | .g.......       \n";

    #[test]
    fn uds_nlg6_record_01_and_raw_rest() {
        let b = data(NLG6);
        let t = parse_extended_record(&b).expect("Record 01");
        // 0x13A3 * 16 = 80432 km, 9x, vor 0x28 = 40 Fahrzyklen, Vorbyte 01.
        assert_eq!(
            TimeInfo {
                more_raw: String::new(),
                ..t.clone()
            },
            info(80432, 80432, 9, 40, 0x01)
        );
        // Weitere Records (02 ...) roh durchgereicht: alles hinter Byte 12.
        assert!(
            t.more_raw.starts_with("02 02 04 6B 01 03"),
            "{}",
            t.more_raw
        );
        assert!(t.more_raw.ends_with("33 00 00 C0"), "{}", t.more_raw);
        assert_eq!(t.more_raw.split(' ').count(), b.len() - 12);
        assert_eq!(uds_times([0x0D, 0x28, 0xFB], &b), Times::Stored(t));
    }
    #[test]
    fn uds_kom_record_01_only() {
        let b = data(KOM);
        let t = info(80496, 80496, 1, 9, 0x00);
        assert_eq!(parse_extended_record(&b), Some(t.clone()));
        assert_eq!(uds_times([0xC1, 0x00, 0x00], &b), Times::Stored(t));
    }
    #[test]
    fn uds_cshv_only_ff_is_not_stored() {
        // Record 01 nur FF (und kuerzer als 7 Byte): keine Zeitangaben gespeichert.
        let b = data(CSHV);
        assert_eq!(parse_extended_record(&b), None);
        assert_eq!(uds_times([0x9F, 0x67, 0x16], &b), Times::NotStored);
    }
    #[test]
    fn uds_without_any_record_is_not_stored() {
        assert_eq!(
            uds_times([0x9F, 0x67, 0x16], &[0x9F, 0x67, 0x16, 0x08]),
            Times::NotStored
        );
    }
    #[test]
    fn uds_other_dtc_or_record_is_unreadable_with_raw() {
        let b = data(KOM);
        // Antwort gehoert zu einem anderen Fehler.
        assert_eq!(
            uds_times([0xC1, 0x00, 0x01], &b),
            Times::Unreadable(hex_spaced(&b))
        );
        // Erster Record ist nicht 01: Laenge unbekannt, nur roh.
        let mut m = b.clone();
        m[4] = 0x02;
        assert_eq!(parse_extended_record(&m), None);
        assert_eq!(
            uds_times([0xC1, 0x00, 0x00], &m),
            Times::Unreadable(hex_spaced(&m))
        );
        // Record 01 abgeschnitten (nicht nur FF).
        let short = &b[..9];
        assert_eq!(parse_extended_record(short), None);
        assert_eq!(
            uds_times([0xC1, 0x00, 0x00], short),
            Times::Unreadable(hex_spaced(short))
        );
        // Zu kurz fuer DTC und Status.
        assert_eq!(
            uds_times([0xC1, 0x00, 0x00], &[0xC1, 0x00]),
            Times::Unreadable("C1 00".into())
        );
        assert_eq!(
            uds_times([0xC1, 0x00, 0x00], &[]),
            Times::Unreadable(String::new())
        );
    }
    #[test]
    fn uds_short_record_01_before_next_record_is_raw_not_invented_km() {
        // CSHV-Form (Record 01 hier nur 4 Byte FF), danach ein weiterer Record. Ein fester
        // 7-Byte-Block laese den Folgerecord als Kilometer (1 048 560 km, 17x): lieber roh.
        let b = [
            0x9F, 0x67, 0x16, 0x08, 0x01, 0xFF, 0xFF, 0xFF, 0xFF, 0x02, 0x11, 0x22,
        ];
        assert_eq!(parse_extended_record(&b), None);
        assert_eq!(
            uds_times([0x9F, 0x67, 0x16], &b),
            Times::Unreadable(hex_spaced(&b))
        );
        // Block nur teilweise FF: Kilometer FFFF heisst nicht gespeichert, nicht 1 048 560 km.
        let b = [
            0xC1, 0x00, 0x00, 0x28, 0x01, 0x00, 0xFF, 0xFF, 0xFF, 0xFF, 0x00, 0xFF,
        ];
        assert_eq!(
            uds_times([0xC1, 0x00, 0x00], &b),
            Times::Unreadable(hex_spaced(&b))
        );
    }
    #[test]
    fn first_occurrence_after_last_is_raw() {
        // Der Kilometerstand waechst nur: erstes Auftreten nach dem letzten ist keine
        // Zeitangabe, sondern ein falsch gedeuteter Block (UDS wie KWP).
        let mut b = data(KOM);
        b[6..10].copy_from_slice(&[0x13, 0xA7, 0x13, 0xA3]);
        assert_eq!(
            uds_times([0xC1, 0x00, 0x00], &b),
            Times::Unreadable(hex_spaced(&b))
        );
        let mut m = KLIMA;
        m[6..10].copy_from_slice(&[0x13, 0xA6, 0x13, 0x9E]);
        assert_eq!(
            parse_kwp_env(&m),
            Some((0x90, 0x88, 0x20, Times::Unreadable(hex_spaced(&m[5..]))))
        );
    }
    #[test]
    fn uds_saturated_cycles() {
        let mut b = data(KOM);
        b[11] = 0xFF;
        let t = parse_extended_record(&b).expect("Record 01");
        assert!(t.cycles_saturated);
        assert_eq!(t.cycles_since_last, 255);
    }

    // KWP-Klima (7A2/7A3), Antwort auf 17 90 88, 12 Byte ohne Sensorfeld (26.09.).
    const KLIMA: [u8; 12] = [
        0x57, 0x01, 0x90, 0x88, 0x20, 0x01, 0x13, 0x9E, 0x13, 0xA6, 0x02, 0x17,
    ];
    // RDKS-Antworten (16 Byte) aus dem Mitschnitt vom 26.09.
    const RDKS_A279: [u8; 16] = [
        0x57, 0x01, 0xA2, 0x79, 0x20, 0x01, 0x13, 0x53, 0x13, 0xA2, 0x10, 0x0D, 0xFF, 0xFF, 0xFF,
        0xFF,
    ];
    const RDKS_D131: [u8; 16] = [
        0x57, 0x01, 0xD1, 0x31, 0x20, 0x00, 0x13, 0x53, 0x13, 0x53, 0x01, 0xFF, 0x00, 0x00, 0x00,
        0x01,
    ];
    const RDKS_D164: [u8; 16] = [
        0x57, 0x01, 0xD1, 0x64, 0x20, 0x00, 0x13, 0x5E, 0x13, 0xA3, 0x13, 0x0A, 0x00, 0x5C, 0xE8,
        0x9B,
    ];

    #[test]
    fn kwp_klima_seven_byte_block() {
        // 0x139E * 16 = 80352, 0x13A6 * 16 = 80480, 2x, vor 23 Fahrzyklen.
        assert_eq!(
            parse_kwp_env(&KLIMA),
            Some((
                0x90,
                0x88,
                0x20,
                Times::Stored(info(80352, 80480, 2, 23, 0x01))
            ))
        );
    }
    #[test]
    fn kwp_rdks_tail_raw_without_module_knowledge() {
        // Ohne Modulwissen bleiben die fehlerspezifischen Bytes roh; FF FF FF FF = keine.
        let (hi, lo, st, t) = parse_kwp_env(&RDKS_A279).expect("A279");
        assert_eq!((hi, lo, st), (0xA2, 0x79, 0x20));
        assert_eq!(t, Times::Stored(info(79152, 80416, 16, 13, 0x01)));
        let (_, _, _, t) = parse_kwp_env(&RDKS_D131).expect("D131");
        assert_eq!(
            t,
            Times::Stored(TimeInfo {
                extra_raw: "00000001".into(),
                ..info(79152, 79152, 1, 255, 0x00)
            })
        );
        let (_, _, _, t) = parse_kwp_env(&RDKS_D164).expect("D164");
        assert_eq!(
            t,
            Times::Stored(TimeInfo {
                extra_raw: "005CE89B".into(),
                ..info(79328, 80432, 19, 10, 0x00)
            })
        );
    }
    #[test]
    fn kwp_only_ff_is_not_stored_and_short_block_is_raw() {
        let mut m = KLIMA;
        m[5..].copy_from_slice(&[0xFF; 7]);
        assert_eq!(
            parse_kwp_env(&m),
            Some((0x90, 0x88, 0x20, Times::NotStored))
        );
        // Nur DTC und Status, kein Block: nichts gespeichert.
        assert_eq!(
            parse_kwp_env(&KLIMA[..5]),
            Some((0x90, 0x88, 0x20, Times::NotStored))
        );
        // Block abgeschnitten: nur roh.
        assert_eq!(
            parse_kwp_env(&KLIMA[..9]),
            Some((0x90, 0x88, 0x20, Times::Unreadable("01 13 9E 13".into())))
        );
    }
    #[test]
    fn kwp_rejects_other_messages() {
        // Negativantwort, falsche SID, Anzahl nicht 1, zu kurz, leer.
        assert!(parse_kwp_env(&[0x7F, 0x17, 0x12]).is_none());
        let mut m = KLIMA;
        m[0] = 0x58;
        assert!(parse_kwp_env(&m).is_none());
        let mut m = KLIMA;
        m[1] = 0x00;
        assert!(parse_kwp_env(&m).is_none());
        assert!(parse_kwp_env(&KLIMA[..4]).is_none());
        assert!(parse_kwp_env(&[]).is_none());
    }
    #[test]
    fn times_json_is_tagged_for_frontend() {
        let v = serde_json::to_value(Times::Stored(info(80432, 80432, 9, 40, 1))).unwrap();
        assert_eq!(v["kind"], "Stored");
        assert_eq!(v["value"]["first_km"], 80432);
        assert_eq!(v["value"]["cycles_since_last"], 40);
        assert_eq!(v["value"]["more_raw"], "");
        assert_eq!(
            serde_json::to_value(Times::NotStored).unwrap()["kind"],
            "NotStored"
        );
        assert_eq!(
            serde_json::to_value(Times::Missing).unwrap()["kind"],
            "Missing"
        );
        let u = serde_json::to_value(Times::Unreadable("C1 00".into())).unwrap();
        assert_eq!(
            (u["kind"].as_str(), u["value"].as_str()),
            (Some("Unreadable"), Some("C1 00"))
        );
    }
}
