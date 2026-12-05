/* ladelog451.js - smart 451 ED: Ladeprotokoll auf der SD-Karte (Sternwarte 451ED).

   Zeichnet jeden Ladevorgang in einer eigenen Datei auf:
     /sd/usr/sternwarte/ladung/JJJJMMTT-HHMM.csv   (UTC-Startzeit)
   Die App Sternwarte 451ED holt die Dateien auf Knopfdruck ab und raeumt sie danach auf.

   Das Plugin liest nur Metriken (OvmsMetrics.GetValues). Es sendet nichts auf den Bus,
   setzt keine Metriken und aendert nichts am Fahrzeug. Es loescht keine Dateien.

   Gemessen wird die Akkuseite. Netzspannung, Netzstrom und Wirkungsgrad liefert das
   smart-ED-Modul der Firmware 3.3.006 nicht verlaesslich (v.c.voltage 0, v.c.power haengt),
   deshalb fehlen sie hier.

   Veraltete Messwerte (OvmsMetrics.IsStale) bleiben leer, statt alte Werte als Messung
   auszugeben. Am 05.12.2026 beim Laden ohne Zuendung waren Zellspannungen, Fuehler und
   Ladegeraetewerte veraltet (BMS-Anfrage 22 02 08: Zeitueberschreitung); dann enthalten die
   M-Zeilen nur die Werte vom Bus, und es entstehen keine Z-Zeilen.

   Formatversion 1, eine Zeile je Satz, Trenner Komma, leeres Feld = kein Wert:
     K,<format>,<plugin>,<v.c.type>,<v.c.mode>,<Ladegeraet Sollstrom A>
     M,<t>,<soc>,<echter soc>,<U>,<I>,<P kW>,<kWh>,<Zelle min mV>,<max mV>,<Mittel mV>,
       <Streuung mV>,<Zelle mit min>,<Zelle mit max>,<Temp min>,<Temp max>,
       <Ladegeraet Kuehlplatte>,<Ladesteckdose>,<Ladegeraet DC V>,<12 V>,<v.c.state>
     Z,<t>,<93 Zellspannungen mV>,<9 Temperaturen in 0,1 Grad C>
     L,<t>,<Anzahl verworfener Zeilen>
     E,<t>,<v.c.state>,<charging_no|pilot_off>
   t = Unix-Sekunden (UTC). M jede Minute; Z am Anfang, alle 10 Minuten, ab 90 % jede Minute
   und am Ende. Geschrieben (angehaengt) wird alle 10 Minuten und am Ende; fehlt die
   SD-Karte, bleiben hoechstens 64 KB im Speicher, eine L-Zeile markiert Verworfenes.

   Installation: /store/scripts/lib/ladelog451.js, in /store/scripts/ovmsmain.js
     ladelog451 = require('lib/ladelog451');
   dann: script reload
   Diagnose (Web-Editor): ladelog451.status() */

var VERSION = '1.1';
var FORMAT = 1;
var DIR = '/sd/usr/sternwarte/ladung/';
var Z_INTERVAL = 600;      // s zwischen zwei Zellvektoren
var FLUSH_INTERVAL = 600;  // s zwischen zwei Schreibvorgaengen
var FULL_SOC = 90;         // ab hier jede Minute ein Zellvektor
var MAX_BYTES = 65536;     // Obergrenze des Puffers bei fehlender SD-Karte
var MIN_TIME = 1577836800; // 2020-01-01: davor ist die Uhr des Moduls nicht gestellt

var METRICS = [
  'v.c.charging', 'v.c.pilot', 'v.c.state', 'v.c.type', 'v.c.mode', 'v.c.kwh',
  'v.b.soc', 'xse.v.b.real.soc', 'v.b.voltage', 'v.b.current', 'v.b.power', 'v.b.12v.voltage',
  'v.b.c.voltage', 'v.b.c.temp',
  'xse.v.nlg6.temp.coolingplate', 'xse.v.nlg6.temp.socket', 'xse.v.nlg6.dc.hv',
  'xse.v.nlg6.amps.setpoint'
];

/* Messwerte, die bei Veraltung wegfallen. Schalter und Zustaende (v.c.charging, v.c.pilot,
   v.c.state, v.c.type, v.c.mode) bleiben immer, sonst haengt die Erkennung des Ladens an
   der Staleness-Einstellung der Firmware. */
var DATA = [
  'v.c.kwh', 'v.b.soc', 'xse.v.b.real.soc', 'v.b.voltage', 'v.b.current', 'v.b.power',
  'v.b.12v.voltage', 'v.b.c.voltage', 'v.b.c.temp',
  'xse.v.nlg6.temp.coolingplate', 'xse.v.nlg6.temp.socket', 'xse.v.nlg6.dc.hv',
  'xse.v.nlg6.amps.setpoint'
];

/* ---- reine Logik ---------------------------------------------------------------------- */

function num(x) {
  return (typeof x === 'number' && isFinite(x)) ? x : null;
}

/* Schaltermetrik als true/false, unbekannt -> null (GetValues liefert Bool, die Konsole yes/no). */
function flag(x) {
  if (x === true || x === 1 || x === 'yes') return true;
  if (x === false || x === 0 || x === 'no') return false;
  return null;
}

function txt(x) {
  if (x === undefined || x === null) return '';
  return String(x).replace(/[,\r\n]/g, ' ').replace(/^\s+|\s+$/g, '');
}

/* Zahl mit hoechstens `digits` Nachkommastellen, ohne angehaengte Nullen; null -> ''. */
function fmt(x, digits) {
  var v = num(x);
  if (v === null) return '';
  var f = Math.pow(10, digits);
  return String(Math.round(v * f) / f);
}

function numbers(arr) {
  if (!arr || typeof arr.length !== 'number' || arr.length === 0) return null;
  var out = [];
  for (var i = 0; i < arr.length; i++) {
    if (num(arr[i]) === null) return null;
    out.push(arr[i]);
  }
  return out;
}

/* Kopie von m ohne die veralteten Messwerte (isStale(name) === true). */
function fresh(m, isStale) {
  var out = {}, k, i;
  for (k in m) {
    if (Object.prototype.hasOwnProperty.call(m, k)) out[k] = m[k];
  }
  for (i = 0; i < DATA.length; i++) {
    if (isStale(DATA[i]) === true) delete out[DATA[i]];
  }
  return out;
}

function staleCheck() {
  if (typeof OvmsMetrics.IsStale !== 'function') return function () { return false; };
  return function (name) { return OvmsMetrics.IsStale(name) === true; };
}

function pad2(n) {
  return (n < 10 ? '0' : '') + n;
}

/* Zellstatistik in mV (Streuung mit einer Nachkommastelle), Zellnummern 1-basiert. */
function cellStats(volts) {
  var v = numbers(volts);
  if (!v) return null;
  var min = v[0], max = v[0], minCell = 1, maxCell = 1, sum = 0, i;
  for (i = 0; i < v.length; i++) {
    if (v[i] < min) { min = v[i]; minCell = i + 1; }
    if (v[i] > max) { max = v[i]; maxCell = i + 1; }
    sum += v[i];
  }
  var mean = sum / v.length;
  var sq = 0;
  for (i = 0; i < v.length; i++) sq += (v[i] - mean) * (v[i] - mean);
  var sd = Math.sqrt(sq / v.length) * 1000;
  return {
    min: Math.round(min * 1000), max: Math.round(max * 1000), mean: Math.round(mean * 1000),
    sd: Math.round(sd * 10) / 10, minCell: minCell, maxCell: maxCell
  };
}

function fileName(date) {
  return date.getUTCFullYear() + pad2(date.getUTCMonth() + 1) + pad2(date.getUTCDate()) +
    '-' + pad2(date.getUTCHours()) + pad2(date.getUTCMinutes()) + '.csv';
}

function lineK(m, version) {
  return ['K', FORMAT, txt(version), txt(m['v.c.type']), txt(m['v.c.mode']),
    fmt(m['xse.v.nlg6.amps.setpoint'], 1)].join(',');
}

function lineM(t, m) {
  var c = cellStats(m['v.b.c.voltage']);
  var temps = numbers(m['v.b.c.temp']);
  var tmin = temps ? Math.min.apply(null, temps) : null;
  var tmax = temps ? Math.max.apply(null, temps) : null;
  return ['M', t,
    fmt(m['v.b.soc'], 1), fmt(m['xse.v.b.real.soc'], 1),
    fmt(m['v.b.voltage'], 1), fmt(m['v.b.current'], 1), fmt(m['v.b.power'], 2), fmt(m['v.c.kwh'], 2),
    c ? c.min : '', c ? c.max : '', c ? c.mean : '', c ? c.sd : '',
    c ? c.minCell : '', c ? c.maxCell : '',
    fmt(tmin, 1), fmt(tmax, 1),
    fmt(m['xse.v.nlg6.temp.coolingplate'], 1), fmt(m['xse.v.nlg6.temp.socket'], 1),
    fmt(m['xse.v.nlg6.dc.hv'], 1), fmt(m['v.b.12v.voltage'], 2),
    txt(m['v.c.state'])].join(',');
}

/* Zellvektor; ohne Zellspannungen null (keine Zeile). */
function lineZ(t, m) {
  var v = numbers(m['v.b.c.voltage']);
  if (!v) return null;
  var f = ['Z', t], i;
  for (i = 0; i < v.length; i++) f.push(Math.round(v[i] * 1000));
  var temps = numbers(m['v.b.c.temp']);
  for (i = 0; i < 9; i++) f.push(temps && i < temps.length ? Math.round(temps[i] * 10) : '');
  return f.join(',');
}

function lineL(t, n) {
  return ['L', t, n].join(',');
}

function lineE(t, state, reason) {
  return ['E', t, txt(state), txt(reason)].join(',');
}

function pushZ(lines, t, m) {
  var z = lineZ(t, m);
  if (z !== null) lines.push(z);
}

/* Ein Schritt der Zustandsmaschine (jede Minute). Liefert den neuen Zustand (null = kein
   Ladevorgang), die neuen Zeilen, die Datei, ob geschrieben werden soll und ob der
   Ladevorgang zu Ende ist. Der alte Zustand bleibt unveraendert. */
function step(st, m, t) {
  var charging = flag(m['v.c.charging']) === true;
  var pilotOff = flag(m['v.c.pilot']) === false;
  var out = { state: st, lines: [], file: st ? st.file : null, flush: false, close: false };
  if (!st) {
    if (!charging || t < MIN_TIME) return out;
    out.file = fileName(new Date(t * 1000));
    out.state = { file: out.file, lastZ: t, lastFlush: t, offTicks: 0 };
    out.lines.push(lineK(m, VERSION));
    out.lines.push(lineM(t, m));
    pushZ(out.lines, t, m);
    return out;
  }
  var ns = { file: st.file, lastZ: st.lastZ, lastFlush: st.lastFlush, offTicks: st.offTicks };
  if (charging && !pilotOff) {
    ns.offTicks = 0;
    out.lines.push(lineM(t, m));
    var soc = num(m['v.b.soc']);
    if (t - ns.lastZ >= Z_INTERVAL || (soc !== null && soc >= FULL_SOC)) {
      pushZ(out.lines, t, m);
      ns.lastZ = t;
    }
  } else {
    ns.offTicks += 1;
    if (ns.offTicks >= 2 || pilotOff) {
      pushZ(out.lines, t, m);
      out.lines.push(lineE(t, m['v.c.state'], pilotOff ? 'pilot_off' : 'charging_no'));
      out.state = null;
      out.flush = true;
      out.close = true;
      return out;
    }
  }
  if (t - ns.lastFlush >= FLUSH_INTERVAL) {
    out.flush = true;
    ns.lastFlush = t;
  }
  out.state = ns;
  return out;
}

function bytes(lines) {
  var n = 0;
  for (var i = 0; i < lines.length; i++) n += lines[i].length + 1;
  return n;
}

/* Kappt den Puffer auf maxBytes: zuerst die aeltesten Z-, dann die aeltesten M-Zeilen. */
function capBuffer(lines, maxBytes) {
  var out = lines.slice();
  var dropped = 0;
  var total = bytes(out);
  var kinds = ['Z', 'M'];
  for (var k = 0; k < kinds.length; k++) {
    var i = 0;
    while (total > maxBytes && i < out.length) {
      if (out[i].charAt(0) === kinds[k]) {
        total -= out[i].length + 1;
        out.splice(i, 1);
        dropped += 1;
      } else {
        i += 1;
      }
    }
  }
  return { lines: out, dropped: dropped };
}

/* ---- Anbindung ans OVMS --------------------------------------------------------------- */

var session = null;   // Zustand des laufenden Ladevorgangs
var pending = [];     // [{ path, lines, lost }] in Schreibreihenfolge
var saving = false;
var lastError = '';
var lastRetry = 0;

function addLines(path, lines) {
  var last = pending.length > 0 ? pending[pending.length - 1] : null;
  if (!last || last.path !== path) {
    last = { path: path, lines: [], lost: 0 };
    pending.push(last);
  }
  for (var i = 0; i < lines.length; i++) last.lines.push(lines[i]);
  var c = capBuffer(last.lines, MAX_BYTES);
  last.lines = c.lines;
  last.lost += c.dropped;
}

function flush(now) {
  if (saving || pending.length === 0) return;
  var item = pending.shift();
  if (item.lost > 0) {
    item.lines.unshift(lineL(now, item.lost));
    item.lost = 0;
  }
  saving = true;
  VFS.Save({
    path: item.path,
    data: item.lines.join('\n') + '\n',
    append: true,
    done: function () {
      saving = false;
      lastError = '';
      if (pending.length > 0) flush(now);
    },
    fail: function (error) {
      saving = false;
      lastError = String(error);
      var head = (pending.length > 0 && pending[0].path === item.path) ? pending.shift() : null;
      var merged = head ? item.lines.concat(head.lines) : item.lines;
      var c = capBuffer(merged, MAX_BYTES);
      pending.unshift({ path: item.path, lines: c.lines, lost: c.dropped + (head ? head.lost : 0) });
    }
  });
}

/* Jede Minute (ticker.60). `t` nur fuer Tests; vom OVMS kommt der Name des Ereignisses. */
function tick(t) {
  var now = (typeof t === 'number') ? t : Math.floor(Date.now() / 1000);
  var m;
  try {
    m = fresh(OvmsMetrics.GetValues(METRICS), staleCheck());
  } catch (e) {
    lastError = String(e);
    return;
  }
  var r = step(session, m, now);
  if (r.lines.length > 0) addLines(DIR + r.file, r.lines);
  session = r.state;
  if (r.flush) {
    flush(now);
  } else if (!session && pending.length > 0 && now - lastRetry >= FLUSH_INTERVAL) {
    lastRetry = now;
    flush(now);
  }
}

function state() {
  var lines = 0, size = 0;
  for (var i = 0; i < pending.length; i++) {
    lines += pending[i].lines.length;
    size += bytes(pending[i].lines);
  }
  return { session: session, pendingLines: lines, pendingBytes: size, saving: saving, lastError: lastError };
}

function status() {
  var s = state();
  return 'ladelog451 ' + VERSION + ': ' + (s.session ? 'Ladevorgang ' + s.session.file : 'kein Ladevorgang') +
    ', Puffer ' + s.pendingLines + ' Zeilen (' + s.pendingBytes + ' Byte)' +
    (s.saving ? ', schreibt' : '') + (s.lastError ? ', letzter Fehler: ' + s.lastError : '');
}

PubSub.subscribe('ticker.60', tick);

exports.METRICS = METRICS;
exports.DATA = DATA;
exports.fresh = fresh;
exports.cellStats = cellStats;
exports.fileName = fileName;
exports.lineK = lineK;
exports.lineM = lineM;
exports.lineZ = lineZ;
exports.lineL = lineL;
exports.lineE = lineE;
exports.step = step;
exports.capBuffer = capBuffer;
exports.tick = tick;
exports.state = state;
exports.status = status;
