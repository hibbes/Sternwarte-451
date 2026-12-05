// Tauri lädt das Frontend als statische Seite aus dem eingebetteten build/-Verzeichnis.
// prerender erzeugt echtes HTML (die Seite ist damit auch ohne laufendes JS sichtbar),
// danach hydriert der Client für die Interaktivität (invoke, Buttons etc.).
export const prerender = true;
