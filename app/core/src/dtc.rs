pub fn decode_dtc_code(b1: u8, b2: u8) -> String {
    let letter = ['P', 'C', 'B', 'U'][((b1 >> 6) & 0x03) as usize];
    let d1 = (b1 >> 4) & 0x03;
    let d2 = b1 & 0x0F;
    let d3 = (b2 >> 4) & 0x0F;
    let d4 = b2 & 0x0F;
    // d1 ist auf 0..3 maskiert; alle Ziffern einheitlich als Hex ausgeben.
    format!("{}{:X}{:X}{:X}{:X}", letter, d1, d2, d3, d4)
}

pub fn format_dtc(b1: u8, b2: u8, b3: u8) -> String {
    format!("{}-{:02X}", decode_dtc_code(b1, b2), b3)
}

#[derive(serde::Serialize, Clone, Debug, PartialEq, Default)]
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
    /// Statusbyte, wie das Steuergeraet es sendet (ohne die Verfuegbarkeitsmaske).
    pub status_raw: u8,
    /// Die drei DTC-Bytes (ohne Status), z.B. fuer `19 06 <DTC> FF`.
    #[serde(skip)]
    pub dtc: [u8; 3],
}

pub fn parse_dtc_response(bytes: &[u8]) -> Vec<DecodedDtc> {
    if bytes.is_empty() {
        return Vec::new();
    }
    let sam = bytes[0];
    bytes[1..]
        .as_chunks::<4>()
        .0
        .iter()
        .map(|c| DecodedDtc {
            display: format_dtc(c[0], c[1], c[2]),
            failure_type: c[2],
            status: decode_status(c[3], sam),
            raw: format!("{:02X} {:02X} {:02X} {:02X}", c[0], c[1], c[2], c[3]),
            status_raw: c[3],
            dtc: [c[0], c[1], c[2]],
        })
        .collect()
}

#[derive(serde::Serialize, Clone, Debug)]
pub struct DecodedKwpDtc {
    pub display: String,
    pub status_raw: u8,
    /// Daimler-Schreibweise (DAS/Xentry): die zwei Rohbytes, z.B. "D164" fuer U1164.
    pub oem_hex: String,
    /// Die zwei DTC-Bytes, z.B. fuer `17 <hi> <lo>`.
    #[serde(skip)]
    pub dtc: [u8; 2],
}

/// Die zwei DTC-Rohbytes als 4 Hex-Stellen, so wie Daimler-Werkstatttester sie zeigen.
pub fn daimler_hex(b1: u8, b2: u8) -> String {
    format!("{:02X}{:02X}", b1, b2)
}

/// Deutung des KWP2000-statusOfDTC nach ISO 14230-3: Bits 6..5 = Speicherzustand,
/// Bit 7 = Warnlampe angefordert. Bits 0..4 (Symptom, Readiness) bleiben im Rohstatus.
pub fn kwp_status_text(status: u8) -> String {
    let state = match (status >> 5) & 0x03 {
        0 => "kein Fehler erkannt",
        1 => "gespeichert, aktuell nicht vorhanden",
        2 => "sporadisch",
        _ => "aktuell vorhanden",
    };
    if status & 0x80 != 0 {
        format!("{state}; Warnlampe angefordert")
    } else {
        state.to_string()
    }
}

/// KWP2000 (ISO 14230-3) Antwort von readDTCByStatus, wie vom OVMS geliefert
/// (Response-SID 0x58 abgestreift): bytes[0] = numberOfDTC, danach je Fehler
/// 3 Byte (DTC-High, DTC-Low, statusOfDTC). Der 2-Byte-DTC wird nach SAE J2012
/// dekodiert (ohne Failure-Type-Byte, also ohne -XX), dazu die Rohbytes als oem_hex.
/// Das statusOfDTC-Byte wird ROH uebernommen; die ISO-Deutung liefert kwp_status_text.
pub fn parse_kwp_dtc_response(bytes: &[u8]) -> Vec<DecodedKwpDtc> {
    if bytes.is_empty() {
        return Vec::new();
    }
    bytes[1..]
        .as_chunks::<3>()
        .0
        .iter()
        .map(|c| DecodedKwpDtc {
            display: decode_dtc_code(c[0], c[1]),
            status_raw: c[2],
            oem_hex: daimler_hex(c[0], c[1]),
            dtc: [c[0], c[1]],
        })
        .collect()
}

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
        // Brief listete faelschlich "U1152-64"; die Formel ergibt "U0152-64":
        // 0xC1 = 0b11000001 -> U (Bits 7-6 = 11), d1=(b1>>4)&0x03=0, d2=b1&0x0F=1 -> "U01..".
        assert_eq!(format_dtc(0xC1, 0x52, 0x64), "U0152-64");
    }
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
        // Die drei DTC-Bytes fuer Folgeanfragen (19 06 <DTC> FF), ohne Status.
        assert_eq!(dtcs[0].dtc, [0x01, 0x23, 0x00]);
        assert_eq!(dtcs[1].dtc, [0xC1, 0x52, 0x64]);
        // Statusbyte ungefiltert (vor der Maske), z.B. fuer den Befund vor dem Loeschen.
        assert_eq!((dtcs[0].status_raw, dtcs[1].status_raw), (0x08, 0x88));
        let masked = parse_dtc_response(&[0x08, 0x01, 0x23, 0x00, 0x2C]);
        assert_eq!(masked[0].status_raw, 0x2C);
        assert!(!masked[0].status.pending, "Maske 0x08 blendet Bit 2 aus");
    }
    #[test]
    fn parse_empty_no_faults() {
        // vollstaendig leer: Guard greift, kein Panic beim Zugriff auf bytes[0]
        assert_eq!(parse_dtc_response(&[]).len(), 0);
        // nur SAM, keine Records
        assert_eq!(parse_dtc_response(&[0xFF]).len(), 0);
    }
    #[test]
    fn status_each_bit_maps() {
        // Jedes einzelne Statusbit muss genau sein zugehoeriges Feld setzen (SAM offen).
        assert!(decode_status(0x01, 0xFF).test_failed);
        assert!(decode_status(0x02, 0xFF).test_failed_this_cycle);
        assert!(decode_status(0x04, 0xFF).pending);
        assert!(decode_status(0x08, 0xFF).confirmed);
        assert!(decode_status(0x10, 0xFF).test_not_completed_since_clear);
        assert!(decode_status(0x20, 0xFF).test_failed_since_clear);
        assert!(decode_status(0x40, 0xFF).test_not_completed_this_cycle);
        assert!(decode_status(0x80, 0xFF).warning_indicator);
        // Gegenprobe: ein gesetztes Bit setzt genau EIN Feld.
        let s = decode_status(0x08, 0xFF);
        assert!(
            s.confirmed
                && !s.test_failed
                && !s.test_failed_this_cycle
                && !s.pending
                && !s.test_not_completed_since_clear
                && !s.test_failed_since_clear
                && !s.test_not_completed_this_cycle
                && !s.warning_indicator
        );
        // Alle Bits an, SAM offen -> alle Felder true.
        let all = decode_status(0xFF, 0xFF);
        assert!(
            all.test_failed
                && all.test_failed_this_cycle
                && all.pending
                && all.confirmed
                && all.test_not_completed_since_clear
                && all.test_failed_since_clear
                && all.test_not_completed_this_cycle
                && all.warning_indicator
        );
    }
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
    fn kwp_parse_real_klima() {
        // Echte Antwort der Klimaregelung (7A2/7A3) auf 1802FF00, Live am Auto
        // 20.08.2026 (OVMS hat SID 0x58 abgestreift): count=2, dann 2 Records.
        let bytes = [0x02, 0x90, 0x88, 0x20, 0x90, 0x84, 0x20];
        let d = parse_kwp_dtc_response(&bytes);
        assert_eq!(d.len(), 2);
        assert_eq!(d[0].display, "B1088");
        assert_eq!(d[0].status_raw, 0x20);
        assert_eq!(d[1].display, "B1084");
        assert_eq!(d[1].status_raw, 0x20);
    }
    #[test]
    fn daimler_hex_is_raw_bytes() {
        // Daimler-Schreibweise (DAS/Xentry) = die zwei Rohbytes, 4 Hex-Stellen mit Nullen.
        assert_eq!(daimler_hex(0xD1, 0x64), "D164");
        assert_eq!(daimler_hex(0xA2, 0x79), "A279");
        assert_eq!(daimler_hex(0x0A, 0x05), "0A05");
    }
    #[test]
    fn kwp_status_text_iso14230() {
        // Bits 6..5 = Speicherzustand, Bit 7 = Warnlampe (ISO 14230-3 statusOfDTC).
        assert_eq!(
            kwp_status_text(0x20),
            "gespeichert, aktuell nicht vorhanden"
        );
        assert_eq!(kwp_status_text(0x40), "sporadisch");
        assert_eq!(kwp_status_text(0x60), "aktuell vorhanden");
        assert_eq!(
            kwp_status_text(0xE0),
            "aktuell vorhanden; Warnlampe angefordert"
        );
        assert_eq!(kwp_status_text(0x00), "kein Fehler erkannt");
        // Bits 0..4 (Symptom, Readiness) aendern den Text nicht.
        assert_eq!(
            kwp_status_text(0x3F),
            "gespeichert, aktuell nicht vorhanden"
        );
    }
    #[test]
    fn kwp_parse_real_rdks() {
        // Echte RDKS-Antwort (6B8/4F8) auf 1802FF00, Live am Auto 26.09.2026.
        use crate::ovms::{parse_ovms_output, OvmsResult};
        let out = "6b8[4f8] 1802ff00: Response:\n04 a2 79 20 d1 31 20 d1 65 20 d1 64 20          | ..y .1 .e .d    \n";
        let OvmsResult::Data(b) = parse_ovms_output(out) else {
            panic!("erwartet Data");
        };
        let d = parse_kwp_dtc_response(&b);
        let codes: Vec<&str> = d.iter().map(|x| x.display.as_str()).collect();
        assert_eq!(codes, ["B2279", "U1131", "U1165", "U1164"]);
        let oem: Vec<&str> = d.iter().map(|x| x.oem_hex.as_str()).collect();
        assert_eq!(oem, ["A279", "D131", "D165", "D164"]);
        // Die zwei DTC-Bytes fuer Folgeanfragen (17 <hi> <lo>).
        let raw: Vec<[u8; 2]> = d.iter().map(|x| x.dtc).collect();
        assert_eq!(
            raw,
            [[0xA2, 0x79], [0xD1, 0x31], [0xD1, 0x65], [0xD1, 0x64]]
        );
        assert!(d.iter().all(|x| x.status_raw == 0x20));
    }
    #[test]
    fn kwp_parse_real_rdks_after_clear() {
        // Gleiche Anfrage nach dem Loeschen (14FF00): count=0, keine Fehler.
        use crate::ovms::{parse_ovms_output, OvmsResult};
        let out =
            "6b8[4f8] 1802ff00: Response:\n00                                              | .\n";
        let OvmsResult::Data(b) = parse_ovms_output(out) else {
            panic!("erwartet Data");
        };
        assert!(parse_kwp_dtc_response(&b).is_empty());
    }
    #[test]
    fn kwp_parse_real_sam_esp_eps() {
        // Echte Antworten von SAM, ESP und Lenkung auf 1802FF00, 26.09.2026.
        use crate::ovms::{parse_ovms_output, OvmsResult};
        use crate::testdata::{EPS_1802, ESP_1802, SAM_1802};
        let decode = |out: &str| {
            let OvmsResult::Data(b) = parse_ovms_output(out) else {
                panic!("erwartet Data: {out}");
            };
            parse_kwp_dtc_response(&b)
        };
        let sam = decode(SAM_1802);
        assert_eq!(sam.len(), 1);
        assert_eq!(
            (sam[0].display.as_str(), sam[0].oem_hex.as_str()),
            ("B1720", "9720")
        );
        assert_eq!(sam[0].status_raw, 0x20);
        assert!(decode(ESP_1802).is_empty());
        let eps = decode(EPS_1802);
        let codes: Vec<(&str, &str, u8)> = eps
            .iter()
            .map(|x| (x.display.as_str(), x.oem_hex.as_str(), x.status_raw))
            .collect();
        assert_eq!(codes, [("C1502", "5502", 0x30), ("C1511", "5511", 0x30)]);
        // Status 30: Bits 6..5 = 01, also gespeichert und derzeit nicht vorhanden.
        assert_eq!(
            kwp_status_text(0x30),
            "gespeichert, aktuell nicht vorhanden"
        );
    }
    #[test]
    fn dtc_status_default_all_false() {
        let s = DtcStatus::default();
        assert!(!s.confirmed && !s.pending && !s.warning_indicator);
    }
}
