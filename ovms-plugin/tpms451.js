/* tpms451.js - smart 451 ED: Reifendruck und RDKS-Zustand aus CAN 0x2FF (TPM_A1).

   Die Anzeige ersetzt nicht die Reifendruckkontrolle des Fahrzeugs. Massgeblich ist die
   Warnlampe im Kombiinstrument.

   Belegung (am Fahrzeug bestaetigt 26.09.2026, Daimler-Matrix TPM_A1, MSB-first):
   d[0] oben = Meldungsanforderung, d[0] unten = RDKS-Zustand (6 normal, 5 Stoerung, 15 Hochlauf),
   d[1] Bit 5 = Stoerungslampe, d[1] Bit 3 = Drucklampe,
   d[3]=VL d[4]=VR d[5]=HL d[6]=HR, 2,5 kPa je Schritt, 0xFF = kein Signal.

   Anzeige-Politik (ab 26.09.2026):
   - Ein Rad ohne aktuelles Signal behaelt seinen LETZTEN ECHTEN Wert. Nie erfundene
     Mittelwerte. Nach einem OVMS-Neustart kommen die letzten Werte aus der persistenten
     Metrik v.t.pressure zurueck. Nie gesehene Raeder: Metrik bleibt unangetastet
     (eine 0 laesst Quarz die ganze Anzeige verwerfen).
   - v.t.alert: 0 im Normalfall. Fordert das RDKS die Stoerungslampe an, bekommen die
     Raeder ohne aktuelles Signal 1. Fordert es die Drucklampe an, alle 2.
   - Lampenwechsel werden als Benachrichtigung gemeldet (OVMS-App, Quarz).
   Installation: /store/scripts/lib/tpms451.js, require in ovmsmain.js, dann: script reload
   Diagnose (Web-Editor): tpms451.dump() */

var CANFILTER = '1:2ff';
var CANKEY    = 'can1/2ff';
var BYTES     = [3, 4, 5, 6];
var NAMES     = ['vorne links', 'vorne rechts', 'hinten links', 'hinten rechts'];
var FACTOR    = 2.5;
var INVALID   = 0xFE;
var lastGood  = [null, null, null, null];  // letzter echter kPa-Wert je Rad
var restored  = false;
var lastLamp  = 'aus';

function readFrame() {
  var out = OvmsCommand.Exec('re list ' + CANKEY);
  var lines = out.split(String.fromCharCode(10));
  for (var i = 0; i < lines.length; i++) {
    if (lines[i].indexOf(CANKEY) < 0) continue;
    var tok = lines[i].split(' ').filter(function (t) { return t.length > 0; });
    var bytes = [];
    for (var j = 3; j < tok.length && tok[j] !== '|'; j++) {
      var v = parseInt(tok[j], 16);
      if (isNaN(v)) break;
      bytes.push(v);
    }
    if (bytes.length >= 7) return bytes;
  }
  return null;
}

/* Letzte Werte aus der persistenten Metrik holen (ueberlebt einen OVMS-Neustart).
   metrics list zeigt die Nutzereinheit (bar, psi oder kPa), zurueck nach kPa. */
function restore() {
  restored = true;
  var out = OvmsCommand.Exec('metrics list v.t.pressure');
  var m = out.split(String.fromCharCode(10)).filter(function (l) { return l.indexOf('v.t.pressure') >= 0; })[0];
  if (!m) return;
  var val = m.replace('v.t.pressure', '').trim();
  var mult = val.indexOf('psi') >= 0 ? 6.89476 : (val.indexOf('kPa') >= 0 ? 1 : 100);
  var parts = val.split(',');
  if (parts.length !== 4) return;
  for (var i = 0; i < 4; i++) {
    var p = parseFloat(parts[i]);
    if (!isNaN(p) && p > 0) lastGood[i] = Math.round(p * mult * 10) / 10;
  }
}

function decode(d) {
  return {
    msg: d[0] >> 4,
    stat: d[0] & 0x0F,
    malf: (d[1] & 0x20) !== 0,
    ind: (d[1] & 0x08) !== 0
  };
}

function notifyLamp(st, missing) {
  var lamp = st.ind ? 'druck' : (st.malf ? 'stoerung' : 'aus');
  if (lamp === lastLamp) return;
  var text;
  if (lamp === 'druck') text = 'RDKS: Druckverlust, Warnlampe an. Reifendruck pruefen.';
  else if (lamp === 'stoerung') text = 'RDKS-Stoerung, Warnlampe an' +
    (missing.length ? ('. Ohne Signal: ' + missing.join(', ')) : '') + '.';
  else text = 'RDKS: Warnlampe wieder aus.';
  lastLamp = lamp;
  OvmsNotify.Raise('alert', 'usr.tpms451', text);
}

function ticker() {
  if (!restored) restore();
  var d = readFrame();
  if (!d || d.length < 7) return;
  var st = decode(d);
  if (st.stat === 15) return;              // Hochlauf-Frame (0f ... ff): nichts uebernehmen
  var missing = [];
  var alert = [];
  for (var i = 0; i < 4; i++) {
    var raw = d[BYTES[i]];
    var live = raw !== undefined && raw < INVALID;
    if (live) lastGood[i] = raw * FACTOR;
    else missing.push(NAMES[i]);
    alert.push(st.ind ? '2' : ((st.malf && !live) ? '1' : '0'));
  }
  notifyLamp(st, missing);
  OvmsCommand.Exec('metrics set v.t.alert ' + alert.join(','));
  for (var k = 0; k < 4; k++) if (lastGood[k] === null) return;  // nie gesehen: Druck nicht anfassen
  var kpa = lastGood.map(function (v) { return v.toFixed(1); });
  OvmsCommand.Exec('metrics set v.t.pressure ' + kpa.join(','));
}

if (OvmsCommand.Exec('re status').indexOf('not running') >= 0) {
  OvmsCommand.Exec('re start ' + CANFILTER);
}

PubSub.subscribe('ticker.10', ticker);

exports.dump = function () {
  var d = readFrame();
  print('frame=' + JSON.stringify(d) + ' zustand=' + (d ? JSON.stringify(decode(d)) : '-') +
        ' lastGood=' + JSON.stringify(lastGood) + ' lampe=' + lastLamp);
};
exports.tick = ticker;
