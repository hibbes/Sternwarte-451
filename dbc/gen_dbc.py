#!/usr/bin/env python3
# Erzeugt smart451.dbc aus der bekannten OVMS-Dekodiertabelle (vehicle_smarted.cpp)
# plus unserem 0x2FF-TPMS-Fund. Big-Endian (Motorola/@0), Startbit = Byte*8+7 fuer
# byte-alignte Felder; Sub-Byte-Felder einzeln gesetzt (mit VERIFY-Kommentar).
import os

def be(byte):        # MSB eines byte-aligned BE-Feldes
    return byte*8 + 7

# (id_hex, name, dlc, [ (signal, startbit, len, factor, offset, min, max, unit, kommentar) ])
MSGS = [
 (0x2FF, "TPMS", 8, [
    ("TP_FL", be(3), 8, 2.5, 0, 0, 637, "kPa", "Reifendruck vorn links (0xFF=ungueltig)"),
    ("TP_FR", be(4), 8, 2.5, 0, 0, 637, "kPa", "vorn rechts"),
    ("TP_RL", be(5), 8, 2.5, 0, 0, 637, "kPa", "hinten links"),
    ("TP_RR", be(6), 8, 2.5, 0, 0, 637, "kPa", "hinten rechts"),
 ]),
 (0x518, "Charge_SOC", 8, [
    ("SOC_disp", be(7), 8, 0.5, 0, 0, 100, "%", "angezeigter SOC"),
    ("Charge_climit", be(1), 8, 0.5, 0, 0, 127, "A", "max. Ladestrom Saeule"),
    ("Drivemode_raw", be(2), 8, 1, 0, 0, 255, "", "0x20=D- 0x40=D 0x60=D+ 0x80=Ds"),
 ]),
 (0x2D5, "RealSOC", 8, [
    ("RealSOC", 4*8+1, 10, 0.1, 0, 0, 102.3, "%", "VERIFY 10bit (d4&0x03)<<8|d5"),
 ]),
 (0x508, "HV_Current", 8, [
    ("HV_current", 2*8+5, 14, 0.1, -819.2, -819, 800, "A", "VERIFY 14bit (d2&0x3F,d3)-0x2000"),
    ("Charging", 2*8+6, 1, 1, 0, 0, 1, "", "Laden ja/nein"),
 ]),
 (0x448, "HV_Voltage", 8, [
    ("HV_voltage", be(6), 16, 0.1, 0, 0, 500, "V", "HV-Spannung"),
 ]),
 (0x3D5, "LV_Voltage", 8, [
    ("LV_12V", be(3), 8, 0.1, 0, 0, 25.5, "V", "12V-Bordspannung"),
 ]),
 (0x412, "Odometer", 8, [
    ("Odometer", be(2), 24, 1, 0, 0, 16777215, "km", "Kilometerstand (OVMS nutzt *65535-Quirk)"),
 ]),
 (0x512, "Time_Departure", 8, [
    ("Time_hour", be(0), 8, 1, 0, 0, 23, "h", "Systemzeit Stunde"),
    ("Time_min",  be(1), 8, 1, 0, 0, 59, "min", "Systemzeit Minute"),
    ("Dep_hour",  be(2), 8, 1, 0, 0, 23, "h", "Abfahrtszeit Stunde"),
    ("Dep_min_raw", be(3), 8, 1, 0, 0, 255, "min", "Abfahrt Minute (+0x40=A/C an)"),
    ("Dep_AC", 3*8+6, 1, 1, 0, 0, 1, "", "A/C-Bit der Abfahrtszeit"),
 ]),
 (0x423, "Ignition_Doors", 8, [
    ("Ignition", 0*8+0, 1, 1, 0, 0, 1, "", "Zuendung an"),
    ("Door_FL", 2*8+0, 1, 1, 0, 0, 1, "", "Tuer FL offen"),
    ("Door_FR", 2*8+1, 1, 1, 0, 0, 1, "", "Tuer FR offen"),
    ("Trunk",   2*8+2, 1, 1, 0, 0, 1, "", "Heck offen"),
    ("Headlights", 3*8+1, 1, 1, 0, 0, 1, "", "Licht"),
 ]),
 (0x200, "Brake_Speed", 8, [
    ("Handbrake", be(0), 8, 1, 0, 0, 255, "", "Handbremse"),
    ("Speed", be(2), 16, 0.055556, 0, 0, 250, "km/h", "Geschwindigkeit (/18)"),
 ]),
 (0x318, "Range_Throttle", 8, [
    ("Range_est", be(7), 8, 1, 0, 0, 255, "km", "Restreichweite"),
    ("Throttle", be(5), 8, 1, 0, 0, 255, "%", "Fahrpedal"),
 ]),
 (0x443, "AC_Fan", 8, [
    ("AC_fan_raw", be(2), 8, 1, 0, 0, 255, "", "Klima/Geblaese"),
 ]),
 (0x452, "Cooling", 8, [
    ("Cooling", be(0), 8, 1, 0, 0, 255, "", "Kuehlen aktiv"),
 ]),
 (0x3F2, "Eco", 8, [
    ("Eco_accel", 0*8+7, 7, 1, 0, 0, 100, "%", "Eco Beschleunigung (d0>>1)"),
    ("Eco_const", 1*8+7, 7, 1, 0, 0, 100, "%", "Eco gleichmaessig"),
    ("Eco_coast", 2*8+7, 7, 1, 0, 0, 100, "%", "Eco segeln"),
    ("Eco_score", 3*8+7, 7, 1, 0, 0, 100, "%", "Eco Gesamt (Mittel)"),
 ]),
 (0x418, "Gear", 8, [
    ("Gear_raw", be(4), 8, 1, 0, 0, 255, "", "0xDD=P 0xBB=R 0x00=N 0x11=D"),
 ]),
 (0x408, "Temp_Outdoor", 8, [
    ("Temp_out", be(4), 8, 0.55556, -45.56, -45, 96, "degC", "Aussentemperatur ((d4-82)/1.8)"),
 ]),
 (0x3CE, "Energy", 8, [
    ("Energy_start", be(0), 16, 0.01, 0, 0, 655, "kWh", "Verbrauch seit Start"),
    ("Energy_reset", be(2), 16, 0.01, 0, 0, 655, "kWh", "Verbrauch seit Reset"),
 ]),
 (0x504, "Trip", 8, [
    ("Trip_start", be(1), 16, 0.1, 0, 0, 6553, "km", "Strecke seit Start"),
    ("Trip_reset", be(4), 16, 0.1, 0, 0, 6553, "km", "Strecke seit Reset"),
 ]),
 (0x3D7, "HV_Status", 8, [
    ("HV_active", be(0), 8, 1, 0, 0, 255, "", "HV aktiv"),
 ]),
 (0x312, "Powerflow", 8, [
    ("Powerflow", be(0), 16, 0.2, -400, -400, 400, "%", "Leistungsfluss ((d0d1-2000)*0.2)"),
 ]),
 # --- v0.2: aus dem Fahr-Dump reverse-engineert (12.08.2026, RE-Workflow + Verifikation) ---
 (0x328, "Frame_328", 8, [
    ("VehicleSpeed_328", be(0), 16, 0.066027, 0.054, 0, 250, "km/h", "v0.2 HIGH Geschwindigkeit r=0.9996 MAE0.29 (selbst verifiziert)"),
    ("WheelDist_A_328", be(6), 8, 1, 0, 0, 255, "", "v0.2 HIGH Wegzaehler mod256 Rad A, r=0.998 vs Strecke"),
    ("WheelDist_B_328", be(7), 8, 1, 0, 0, 255, "", "v0.2 HIGH Wegzaehler mod256 Rad B"),
 ]),
 (0x212, "Frame_212", 8, [
    ("Speed_212", be(2), 16, 0.011561, -1.873, 0, 250, "km/h", "v0.2 HIGH r=0.9964 MAE1.3 (offset~0, lstsq-Artefakt)"),
    ("PowerFlow_212", be(4), 16, 0.184308, -1878, -400, 400, "", "v0.2 MED r=0.958 Leistungsfluss, Nullpunkt raw~10192"),
    ("AliveCounter_212", 6*8+7, 4, 1, 0, 0, 15, "", "v0.2 HIGH 4bit Rolling-Counter (~24 Hz)"),
    ("Checksum_212", be(7), 8, 1, 0, 0, 255, "", "v0.2 MED Pruefbyte/CRC, Polynom offen"),
 ]),
 (0x208, "Frame_208", 8, [
    ("WheelSpeed_A_208", be(4), 16, 0.05511, 0.09, 0, 250, "km/h", "v0.2 HIGH Raddrehzahl r=0.915 MAE0.5, 0x3FFF=ungueltig"),
    ("WheelSpeed_B_208", be(6), 16, 0.05514, 0.116, 0, 250, "km/h", "v0.2 HIGH Partnerrad, 0x3FFF=ungueltig"),
    ("Brake_hold_208", be(3), 8, 1, 0, 0, 255, "", "v0.2 LOW Bremsdruck/Haltekraft-Kandidat"),
 ]),
 (0x270, "Frame_270", 8, [
    ("WheelPulse_A_270", be(0), 8, 1, 0, 0, 255, "", "v0.2 HIGH Wegpuls mod256 (~21374/km), r=1.0 unwrapped"),
    ("WheelPulse_B_270", be(1), 8, 1, 0, 0, 255, "", "v0.2 HIGH Wegpuls Partnerrad (~21384/km)"),
    ("PowerFlow_270", be(4), 8, -0.519, 72.75, -60, 73, "", "v0.2 HIGH r=-0.92 vs Powerflow (140=Nullpunkt)"),
    ("StandstillFlag_270", 6*8+1, 1, 1, 0, 0, 1, "", "v0.2 MED b6 Bit1 Stillstand; b6 Bit0=Alive"),
 ]),
 (0x210, "Frame_210", 8, [
    ("TractionPower_210", be(2), 8, 0.3456, -9.16, -9, 77, "", "v0.2 HIGH unsigned Traktionsleistung r=0.81 vs Powerflow, 0xF9=Deckel, Einheit offen"),
    ("DrivetrainEngaged_210", 3*8+6, 1, 1, 0, 0, 1, "", "v0.2 MED b3 Bit6 Antrieb eingelegt/nicht Park; Bit0=Message-Valid"),
    ("MaxPowerEvent_210", 4*8+2, 1, 1, 0, 0, 1, "", "v0.2 LOW b4 Bit2 Volllast-/Kickdown-Event (7 Frames)"),
 ]),
 (0x230, "Frame_230", 3, [
    ("DriveGearState_230", 0*8+3, 4, 1, 0, 0, 15, "", "v0.2 HIGH b0 LowNibble Gang/Fahrzustand-Enum r=0.95 vs Gear_raw"),
    ("LowSpeedFlag_230", 0*8+4, 1, 1, 0, 0, 1, "", "v0.2 MED b0 Bit4 Kriech-/LowSpeed-Flag"),
    ("MessageCounter_230", 1*8+7, 4, 1, 0, 0, 15, "", "v0.2 HIGH 4bit Rolling-Counter (~20 Hz), LowNibble reserviert"),
    ("Checksum_CRC8_230", be(2), 8, 1, 0, 0, 255, "", "v0.2 HIGH CRC-8/SAE-J1850 Poly0x1D ueber b0,b1, 100% Treffer"),
 ]),
 (0x300, "Frame_300", 8, [
    ("StandstillEnum_300", 1*8+6, 7, 1, 0, 0, 127, "", "v0.2 MED b1 Bit0-6 Fahrzustand-Enum {8=fahrend,13=Stillstand}"),
    ("AliveToggle_300", 1*8+7, 1, 1, 0, 0, 1, "", "v0.2 HIGH b1 Bit7 Alive, gespiegelt in b4 Bit7 (r=1.0)"),
    ("MsgCounter_300", 6*8+7, 4, 1, 0, 0, 15, "", "v0.2 MED 4bit Rolling-Counter"),
    ("CoarseSOC_300", be(7), 8, 0.53, -7.6, 0, 100, "%", "v0.2 LOW grober SOC-Kandidat (global instabil, evtl. Batterietemp)"),
 ]),
]

out=[]
out.append('VERSION "smart451 ED3 - v0.2: v0.1-Basis + reverse-engineerte Fahr-Signale (0x208/0x210/0x212/0x230/0x270/0x300/0x328)"')
out.append("")
out.append("NS_ :")
out.append("")
out.append("BS_:")
out.append("")
out.append("BU_ Vehicle Tester")
out.append("")
komm=[]
for mid,name,dlc,sigs in MSGS:
    out.append("BO_ %d %s: %d Vehicle" % (mid, name, dlc))
    for s in sigs:
        nm,sb,ln,fac,off,mn,mx,unit,k = s
        out.append(' SG_ %s : %d|%d@0+ (%s,%s) [%s|%s] "%s" Tester'
                   % (nm, sb, ln, fac, off, mn, mx, unit))
        if k: komm.append('CM_ SG_ %d %s "%s";' % (mid, nm, k))
    out.append("")
out += komm
open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "smart451.dbc"),"w").write("\n".join(out)+"\n")
print("smart451.dbc geschrieben:", len(MSGS), "Botschaften")
