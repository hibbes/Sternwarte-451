# ADR 0002: Transport über System-ssh mit sshpass, das Passwort geht nur über die Umgebung

- **Status:** Angenommen
- **Datum:** 13.08.2026 (System-ssh mit sshpass und Legacy-Optionen); 26.09.2026 (Passwort über `SSHPASS`, Keepalive)
- **Entschieden von:** Marek
- **Belege:** 1260b23 (Spezifikation, Abschnitte „Architektur“ und „Sicherheit“), 0afd67d (Plan MVP), 6ffbc7e, d921606, 87a6b82, 98ac6bb, 90015fb, 9871e40, 42bed5d, 888ccfd, 46c0a04, `app/core/src/ovms.rs` (`LEGACY`, `ssh_command()`), `app/src-tauri/src/config.rs` (`load_config()`, `save_config()`), `app/README.md` (Voraussetzungen, Sicherheit und Datenschutz), `BACKLOG.md`, Arbeitsnotizen vom 13.08. und 23.10.2026 (lokal)

## Kontext

Das OVMS bietet eine SSH-Konsole mit dem Benutzer `ovms` und dem Modul-Passwort; als Server
läuft darin wolfSSH v1.4.10 (90015fb). Aktuelles OpenSSH baut die Verbindung erst auf, wenn
`ssh-rsa` und `diffie-hellman-group14-sha1` ausdrücklich erlaubt sind (Arbeitsnotiz). Mit diesen
Optionen lief die Konsole seit August von Hand; die Spezifikation vom 13.08.2026 spricht von den
„erprobten Legacy-Optionen“. Sie verlangt außerdem, das Modul-Passwort nur lokal zu speichern.

Die erste Umsetzung (6ffbc7e, 13.08.2026) übergab das Passwort als `sshpass -p <Passwort>`. Bei
der Prüfung am 26.09.2026 fiel auf: Die Kommandozeile kann jeder lokale Nutzer per `ps` lesen,
die Umgebung eines Prozesses nur der eigene Nutzer (90015fb).

## Entscheidung

1. Der Rust-Kern ruft die Systemprogramme `sshpass` und `ssh` auf. `ssh_command()` in
   `app/core/src/ovms.rs` baut den Aufruf für alle Wege: Einzelanfrage, Mehrbefehls-Sitzung und
   gestaffelte Löschsitzung.
2. Die Optionen stehen in `LEGACY`: `ConnectTimeout=8`, `ServerAliveInterval=5`,
   `ServerAliveCountMax=3`, `StrictHostKeyChecking=no`, `HostKeyAlgorithms=+ssh-rsa`,
   `PubkeyAcceptedAlgorithms=+ssh-rsa`, `KexAlgorithms=+diffie-hellman-group14-sha1`. Durch den
   Keepalive gibt ssh nach rund 20 s Stille auf, wenn das Modul mitten in einer Sitzung abstürzt.
   wolfSSH beantwortet die Keepalive-Anfrage mit REQUEST_FAILURE, ein lebendes Modul bleibt also
   verbunden (90015fb).
3. Das Passwort geht als Umgebungsvariable `SSHPASS` an `sshpass -e`; die Kommandozeile trägt
   nur Optionen, Benutzer und Host. Lokal geprüft: sshpass 1.10 nimmt `-e` an, auch mit leerem
   Passwort (90015fb).
4. Host und Passwort stehen nur lokal in `conn.json` im Konfigurationsverzeichnis der App
   (`save_config()`, d921606). Die Datei enthält genau diese zwei Werte; Starthinweis und eigenes
   Auto liegen in eigenen Dateien daneben (`notice.json`, 888ccfd; `vehicle.json`, 46c0a04).
   Zugangsdaten bleiben außerhalb des Repos (Spezifikation, Abschnitt „Sicherheit“). 42bed5d
   ersetzte das Host-Beispiel in `app/README.md` und im Live-Test-Schritt des MVP-Plans durch
   „Name oder Adresse des OVMS im lokalen Netz“; 9871e40 ersetzte im RDKS-Plan zwei Hostnamen
   durch „keine internen Hostnamen“. Der voreingestellte mDNS-Name steht weiter in Code und
   MVP-Plan ([ADR 0012](0012-fahrzeugdaten-bleiben-privat.md),
   [ADR 0015](0015-ovms-ueber-mdns-namen.md)).

## Konsequenzen

**Gewinn:**

- Der Transport funktionierte vom ersten Live-Test am 13.08.2026 an (87a6b82) mit denselben
  Optionen, die von Hand erprobt waren.
- Das Passwort taucht in der Prozessliste nicht auf.
- `ovms.rs` kapselt den Transport. Der Trait `Bus` (98ac6bb) lässt den Ablauf in Tests ohne SSH
  laufen; ein eigener SSH-Client kann später an die Stelle von `ssh_command()` treten.

**Kosten und Risiken:**

- `ssh` und `sshpass` müssen auf dem Rechner installiert sein (`app/README.md`). Für den ersten
  Bau auf einem Mac musste sshpass aus dem Quelltext gebaut werden (Arbeitsnotiz 13.08.2026).
  Die App ist für Linux und macOS beschrieben (`README.md`).
- `StrictHostKeyChecking=no` nimmt jeden Host-Schlüssel ungeprüft an. Ein Gerät im lokalen Netz,
  das sich als OVMS ausgibt, bekäme das Modul-Passwort.
- `conn.json` hält das Passwort im Klartext; `save_config()` schreibt die Datei mit den
  Standardrechten des Systems.
- `ssh-rsa` und der Schlüsseltausch mit SHA-1 gelten als schwach. Die Optionen gelten nur für
  diese Verbindung.
- Die Namensauflösung des Hosts liegt beim System. Am 23.10.2026 ließ sich ein gespeicherter
  mDNS-Name (`*.local`) auf dem Linux-Rechner nicht auflösen, weil dessen Namensdienst kein mDNS
  nutzt; jede Sitzung scheiterte. Seitdem löst der Rechner `.local` über `nss-mdns` auf
  ([ADR 0015](0015-ovms-ueber-mdns-namen.md)).
- Frühe Commits enthalten noch eine private IP-Adresse und zwei interne Hostnamen; die
  Bereinigung der Historie steht vor einer Veröffentlichung im Backlog (`BACKLOG.md`).

## Erwogene Alternativen

- **Eigener SSH-Client in Rust (russh):** Die Spezifikation sieht ihn als späteren Ersatz für die
  plattformübergreifende Weitergabe vor, der MVP-Plan setzt ihn nach dem MVP an, die Roadmap in
  `app/README.md` führt „natives Rust-SSH und Packaging für die Weitergabe“ weiter (Stand
  23.10.2026). Für den Start fiel die Wahl auf das erprobte System-ssh.
- **SSH_ASKPASS:** In der Spezifikation neben sshpass genannt („sshpass/askpass“); der Plan legte
  sich auf sshpass fest, eine Begründung ist nicht festgehalten.
- **`sshpass -p`:** erste Umsetzung (6ffbc7e), am 26.09.2026 ersetzt, weil das Passwort in der
  Prozessliste stand.

## Neu prüfen, wenn

- die App an andere weitergegeben werden oder unter Windows laufen soll (Packaging, eigener
  SSH-Client).
- eine OVMS-Firmware einen SSH-Server mit aktuellen Verfahren mitbringt.
- die App außerhalb eines vertrauenswürdigen lokalen Netzes genutzt werden soll; dann gehört die
  Prüfung des Host-Schlüssels dazu.
