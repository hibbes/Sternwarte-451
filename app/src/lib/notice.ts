// Einmaliger Starthinweis (Sicherheitsrunde S6), erscheint vor dem ersten Verbindungsaufbau.
// Der Text bleibt im versionierten Quelltext: Er belegt spaeter, womit jede Version gewarnt
// hat. Textaenderung heisst Version erhoehen, dann erscheint er einmal neu
// (notice.test.mjs haelt den Text der aktuellen Version per Pruefsumme fest).

/** Ein Punkt der Liste: fett gesetzter Anfang und der Rest des Satzes. */
export interface NoticeItem { lead: string; text: string; }
export interface Notice { title: string; intro: string; items: NoticeItem[]; footer: string; }

export const NOTICE_VERSION = 4;

export const NOTICE: Notice = {
  title: 'Bevor es losgeht',
  intro: 'Sternwarte 451ED ist ein privates Hobbyprojekt: experimentell, ohne Gewähr und nicht '
    + 'mit smart, Mercedes-Benz oder dem OVMS-Projekt verbunden.',
  items: [
    {
      lead: 'Nur am stehenden Fahrzeug',
      text: ' benutzen: Zündung an, nicht fahrbereit, Feststellbremse angezogen. Nie während der Fahrt.',
    },
    {
      lead: 'Ab Werk wird nur gelesen.',
      text: ' Löschen ist erst nach Umlegen des Schalters „CAN-Write“ möglich und fragt jedes '
        + 'Mal nach. Der Schalter springt bei jedem Start zurück.',
    },
    {
      lead: 'Löschen behebt keinen Fehler',
      text: ' und vernichtet Hinweise für die Werkstatt. Einträge zu Hochvolt-Batterie, '
        + 'Isolation, Crash-Hochvoltabschaltung, ESP/ABS oder Lenkung vor dem Löschen in einer '
        + 'Fachwerkstatt klären lassen. Die Steuergeräte Hochvolt-Batterie, '
        + 'Crash-Hochvoltabschaltung, ESP/ABS und Lenkung löscht die App nur einzeln und nach '
        + 'einer zweiten Rückfrage, den Airbag gar nicht. Einträge zu Isolation in anderen '
        + 'Steuergeräten, etwa im Ladegerät, löscht sie ohne zweite Rückfrage.',
    },
    {
      lead: 'Nur am eigenen Fahrzeug',
      text: ' löschen oder mit Zustimmung des Eigentümers, etwa bei Leasing oder Finanzierung.',
    },
    {
      lead: 'Reifendrücke',
      text: ' in dieser App ersetzen nicht die Reifendruckkontrolle des Fahrzeugs. Maßgeblich '
        + 'ist die Warnlampe im Kombiinstrument.',
    },
    {
      lead: 'Akkuwerte',
      text: ' (Ladestand, SOH, Zellspannungen, Kapazitäten) meldet das Batteriesteuergerät; SOH '
        + 'und Kapazitäten sind Schätzungen. Sie ersetzen keine Prüfung des Akkus in einer '
        + 'Fachwerkstatt.',
    },
    {
      lead: 'Hochvolt ist lebensgefährlich.',
      text: ' Diese App ist keine Anleitung für Arbeiten am Fahrzeug.',
    },
    {
      lead: '',
      text: 'Das OVMS kann unter Dauerlast neu starten. Bisher ohne erkennbare Folgen für das '
        + 'Auto, garantiert ist das nicht.',
    },
  ],
  footer: 'Lizenz, Haftung und Herkunft: siehe README.',
};

/** Muss der Hinweis erscheinen? Ja, solange nicht mindestens die aktuelle Version
 *  bestaetigt ist (0: nie bestaetigt). */
export function noticeDue(seen: number): boolean {
  return seen < NOTICE_VERSION;
}
