# ADR 0015: Die App erreicht das OVMS über seinen mDNS-Namen, das System muss `.local` auflösen

- **Status:** Angenommen
- **Datum:** 23.10.2026
- **Entschieden von:** Marek (23.10.2026, Wahl zwischen drei vorgelegten Wegen; Begründung
  wörtlich: „mh, wg möglichem dhcp wäre eine Auflösung schon nicht so doof.“)
- **Belege:** 0afd67d (MVP-Plan), 9398ee9 und a61f490 (Voreinstellung des Hosts), 7c6729b
  (Verbindungstest beim Start), 42bed5d, `app/src/lib/stores.ts` (`conn`, `loadConn()`,
  `saveConn()`), `app/src/lib/components/SettingsDialog.svelte`, `app/src-tauri/src/commands.rs`
  (`test_connection()`), Spezifikation „Bauschritt 2“ vom 23.10.2026 (Arbeitsstand der Sitzung,
  nicht im Repo), Arbeitsnotizen vom 08.08., 20.08. und 23.10.2026 (lokal)

## Kontext

Die App spricht das OVMS per SSH im lokalen Netz an. Den Host trägt man in den Einstellungen ein,
er steht mit dem Passwort in `conn.json` ([ADR 0002](0002-ssh-transport-mit-sshpass.md)). Das
Modul meldet sich per mDNS unter einem Namen mit `.local`; seine Adresse bekommt es per DHCP. Seit
dem 20.08.2026 ist sie im Router zusätzlich fest reserviert (Arbeitsnotiz). Der MVP-Plan sah den
mDNS-Namen als Voreinstellung vor (0afd67d), umgesetzt in 9398ee9 und a61f490.

**Vorfall 23.10.2026.** Die App zeigte bei eingeschalteter Zündung „Alles sauber, kein Eintrag.“,
obwohl das Ladegerät einen bestätigten Fehler gespeichert hatte. Jede SSH-Sitzung scheiterte mit
`Could not resolve hostname …: Temporary failure in name resolution`. Ursache auf dem
Linux-Rechner: Avahi lief dort und kannte das Modul (`avahi-resolve` lieferte die Adresse), aber
die Namensauflösung der C-Bibliothek fragte Avahi nicht. `nss-mdns` fehlte, und `nsswitch.conf`
führte kein mDNS. Das mDNS von systemd-resolved ist dort bewusst aus, damit es Avahi nicht in die
Quere kommt. Warum der Fehlschlag wie ein sauberer Befund aussah, behandelt
[ADR 0014](0014-keine-entwarnung-ohne-antwort.md).

Als Überbrückung stand an dem Abend kurz die fest reservierte Adresse in `conn.json`. Vorgelegt
wurden dann drei Wege: der Gerätename ohne `.local` über den DNS des Routers, `nss-mdns`
nachrüsten, oder die feste Adresse behalten.

## Entscheidung

1. **Der Host ist der mDNS-Name des OVMS.** Er folgt einer neuen DHCP-Adresse von selbst. Die
   Reservierung im Router bleibt als Rückfall bestehen.
2. **Das System löst `.local` auf.** Auf dem Linux-Rechner ist seit dem 23.10.2026
   `sys-auth/nss-mdns` installiert (im World-Set), und `nsswitch.conf` führt
   `mdns4_minimal [NOTFOUND=return]` vor `resolve`. Den mDNS-Dienst stellt weiter Avahi;
   systemd-resolved bleibt ohne mDNS. Geprüft am 23.10.2026: Der Name löst auf, SSH zum Modul
   über den Namen klappt, andere Namen lösen unverändert auf. `app/README.md` nennt die
   Voraussetzung („unter Linux nss-mdns für `.local`-Namen“).
3. **Keine privaten Namen im Code.** Die Voreinstellung des Hosts wird leer, der Einstellungsdialog
   zeigt einen allgemeinen Platzhalter (Beispiel `ovms.local`). Der eigene Name steht nur in der
   lokalen `conn.json` ([ADR 0012](0012-fahrzeugdaten-bleiben-privat.md)).
4. **Der Verbindungstest nennt den Grund.** Lässt sich der Name nicht auflösen, sagen
   Einstellungsdialog und Verbindungsleiste das in Klartext, bei einem `.local`-Namen mit dem
   Hinweis auf `nss-mdns`. Zeitüberschreitung, nicht erreichbar und falsches Passwort bekommen
   eigene Texte.

Punkte 1 und 2 gelten seit dem 23.10.2026. Punkte 3 und 4 setzt Bauschritt 2 um (Spezifikation vom
23.10.2026, Stand: in Arbeit).

## Konsequenzen

**Gewinn:** Ein Adresswechsel per DHCP bricht die Verbindung nicht. Andere `.local`-Geräte im Netz
sind auf dem Rechner ebenfalls per Name erreichbar. Ein nicht auflösbarer Name fällt künftig mit
verständlichem Grund auf.

**Kosten und Risiken:**

- Die App hängt an der mDNS-Unterstützung jedes Rechners, auf dem sie läuft. macOS löst `.local`
  von Haus aus auf, Linux braucht Avahi und `nss-mdns`.
- `mdns4_minimal` fragt nur IPv4 ab. Meldet sich das Modul eines Tages nur per IPv6, braucht es
  `mdns_minimal`.
- mDNS reicht nur im selben Netzsegment. Über VPN oder ein anderes Netz hilft der Name nicht.
- Die Systemänderung liegt außerhalb des Repos. Eine Neuinstallation des Rechners muss sie
  wiederholen.

## Erwogene Alternativen

- **Feste, im Router reservierte Adresse** (Vorschlag aus der Fehlersuche, an dem Abend als
  Überbrückung eingetragen): kommt ohne Eingriff am Rechner aus, hängt aber am Router. Geht die
  Reservierung verloren, passt die gespeicherte Adresse nicht mehr. Marek zog die Namensauflösung
  vor.
- **Gerätename ohne `.local` über den DNS des Routers** (vorgelegt als Empfehlung, weil ohne
  Systemänderung): folgt DHCP ebenfalls, hängt aber am Router als DNS-Server und an dessen
  Eintrag der DHCP-Namen. Nicht gewählt.

## Neu prüfen, wenn

- die App auf weiteren Rechnern oder Systemen laufen oder weitergegeben werden soll.
- das OVMS in ein anderes Netz wechselt oder über VPN erreichbar sein soll.
- der Linux-Rechner neu aufgesetzt wird.
