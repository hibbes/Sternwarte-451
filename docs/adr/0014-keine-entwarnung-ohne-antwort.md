# ADR 0014: Entwarnung gibt die Oberfläche nur für Module, die geantwortet haben

- **Status:** Angenommen
- **Datum:** 23.10.2026
- **Entschieden von:** Marek (23.10.2026, Vorschlag aus der Fehlersuche angenommen; Umsetzung in Bauschritt 2)
- **Belege:** 0afd67d (Plan MVP, `bubble` und `ConnectionBar`), a61f490, 7c6729b, 1537e07;
  `app/src/routes/+page.svelte` (`faultCount`, `bubble`, `connected={c.ok || reports.length > 0}`),
  `app/src/lib/components/ConnectionBar.svelte`, `app/src/lib/components/EcuCard.svelte`
  (`pill()`), `app/src/lib/format.ts` (`visibleHint()`), `app/src/lib/stores.ts` (`loadConn()`),
  `app/core/src/ovms.rs` (`session_with()`), `app/src-tauri/src/commands.rs` (`report_from()`,
  `test_connection()`), Spec `docs/superpowers/specs/2026-08-13-fehlerspeicher-tool-design.md`
  (UI-Zustände), `BACKLOG.md`, Arbeitsnotizen vom 23.10.2026 (lokal)

## Kontext

Am 23.10.2026 fuhr der smart nicht los, nach kurzem Laden ging es wieder. Gegen 19:45 Uhr las
Marek bei eingeschalteter Zündung mit der App aus, und die Sprechblase meldete „Alles sauber,
kein Eintrag.“ Dieselben Anfragen, am selben Abend bei eingeschalteter Zündung von Hand an der
OVMS-Konsole gestellt,
lieferten Einträge in mehreren Modulen, darunter beim Ladegerät P0D9F-00 mit Status 0x28, also
mit gesetztem Bit „bestätigt“ (Arbeitsnotiz).

Ursache war der gespeicherte Host, ein mDNS-Name (*.local), den der Rechner nicht auflösen
konnte (Abhilfe: [ADR 0015](0015-ovms-ueber-mdns-namen.md)); jede SSH-Sitzung scheiterte mit
„Could not resolve hostname …: Temporary failure in name resolution“ (Arbeitsnotiz). Die Oberfläche machte daraus eine Entwarnung:

- Scheitert die Sitzung, trägt jede Anfrage den Fehler (`session_with()`), jede Karte bekommt
  den Zustand `Error` mit leerer Fehlerliste (`report_from()`).
- Die Sprechblase zählt nur Fehlereinträge. Liegen Karten vor und tragen zusammen keinen
  Eintrag, sagt sie „Alles sauber, kein Eintrag.“ (`bubble`).
- Die Verbindungsleiste zeigt „OVMS verbunden“, sobald der Verbindungstest gelang oder Karten
  vorliegen. Nach dem Code sprang sie hier nach dem Auslesen von „nicht erreichbar“ auf
  „verbunden“.
- Die Karte zeigt für `Error` eine graue Pille mit dem Wort „Fehler“; die Meldung der Sitzung
  erscheint nirgends (`pill()`, `visibleHint()`).

Die Zählweise der Sprechblase (`faultCount`) und die Bedingung
`connected={c.ok || reports.length > 0}` stammen aus dem Plan vom 13.08.2026 (0afd67d) und sind
seit a61f490 unverändert; 7c6729b ergänzte in der Verbindungsleiste die Zustände „prüfe
Verbindung“ und „OVMS nicht erreichbar“. Die Spezifikation vom 13.08.2026 sah bei schlafendem
Bus eine Weck-Sprechblase vor („Ich schlafe noch, weck mich: laden oder Zuendung an“) und Lesefehler je
Steuergerät einzeln. 1537e07 führte das Nichtfinden zunächst auf die Abfrage nur bestätigter
Fehler zurück; der Eintrag mit Status 0x28 zeigt, dass hier die gescheiterte Sitzung entschied
([ADR 0007](0007-nur-bestaetigte-fehler-auslesen.md)). Der Backlog verlangt seitdem zu prüfen,
ob die App „keine Antwort“ deutlich von „0 Fehler“ trennt.

## Entscheidung

Es gilt:

1. **Entwarnung nur mit Antwort.** „kein Eintrag“ gilt nur für Module im Zustand `Ok`. „Alles
   sauber“ steht nur, wenn alle Karten `Ok` sind. Liefern Module nichts (`Asleep`, `NoResponse`,
   `Nrc`, `Error`), nennt die Sprechblase neben den gefundenen Fehlern, wie viele es sind.
2. **Eine gescheiterte Sitzung heißt so.** Tragen alle Karten `Error`, meldet die Sprechblase,
   dass das OVMS nicht erreichbar war, mit der Meldung der Sitzung.
3. **Verbindungsleiste mit dem Maß von `test_connection()`.** Dort gilt alles außer einem
   SSH-Fehler als erreichbar. Entsprechend zeigt die Leiste „verbunden“ nach einem gelungenen
   Test oder einer Abfrage, bei der mindestens eine Karte einen anderen Zustand als `Error` hat.
   Tragen alle Karten `Error`, steht sie auf „nicht erreichbar“.
4. **Karte mit gescheiterter Abfrage.** Ihre Pille ist von einem Fehlereintrag klar zu
   unterscheiden, und die Meldung der Sitzung ist an der Karte lesbar.
5. **Prüfbar.** Die Regeln für Sprechblase und Leiste liegen in einer reinen Funktion mit
   Node-Test; die Oberflächenattrappe bekommt Szenarien für eine gescheiterte Sitzung und für
   teils schweigende Module ([ADR 0009](0009-rust-kern-tauri-sveltekit.md)).

Den Wortlaut der Texte legt die Umsetzung fest.

## Konsequenzen

**Gewinn:** Eine Entwarnung ist wieder eine Aussage über das Auto. Ein falscher Host, ein
falsches Passwort oder ein ausgeschaltetes OVMS fallen beim ersten Auslesen auf.

**Kosten und Risiken:**

- Bei Zündung aus antworten SAM, ESP/ABS, Lenkung, RDKS und Airbag nie (`app/README.md`); die
  Sprechblase nennt sie dann bei jedem Auslesen. Der Text muss das als Normalfall erkennbar
  machen, etwa mit dem Hinweis auf die Zündung.
- Weil ein Vorgang eine Sitzung ist ([ADR 0003](0003-eine-ssh-sitzung-je-vorgang.md)), trifft
  ein Abbruch immer alle Karten; Regel 2 greift dann vollständig, Regel 1 bei Teilantworten.
- Die Reifendruck-Karte meldet eine gescheiterte Sitzung schon als „keine Antwort vom OVMS“
  (`TyreCard.svelte`); Wortlaut und Farben der Karten müssen dazu passen.
- Die Lücke für unbestätigte Ereignisse bleibt davon unberührt ([ADR 0007](0007-nur-bestaetigte-fehler-auslesen.md)).

## Erwogene Alternativen

Keine belegt erwogen.

## Neu prüfen, wenn

- `19 02 2C` dazukommt (Backlog „einmal aufgetretene Fehler zeigen“) und die Sprechblase zwei
  Arten von Einträgen zählen muss,
- Reifendruck- oder Zellwerte-Karte in die Zusammenfassung der Sprechblase eingehen sollen.
