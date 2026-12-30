// Texts of one area; every key starts with "offline.".
export const en = {
  "offline.about": "Version {version}",
  "offline.about.hint": "Offline use, storage, licences",
  "offline.about.update": "A new version is ready",
  "offline.loadingPage": "Loading …",
  "offline.pageMissing":
    "This page could not be loaded: there is no connection, or a new version is on the server. Your project is kept when you reload.",
  "offline.close": "Close",
  "offline.later": "Later",
  "offline.more": "More",
  "offline.save": "Save as a file",
  "offline.updateTitle": "New version",
  "offline.update": "A new version of eLamX is ready. Your project is kept; only the undo history starts anew.",
  "offline.updateElsewhere":
    "eLamX was updated in another window. This one still runs on the version before. Your project is kept when you switch.",
  "offline.updateNow": "Switch now",
  "offline.title": "Without a network",
  "offline.state.ready": "Stored completely in this browser. eLamX starts and calculates without a network.",
  "offline.state.storing": "Being stored for use without a network …",
  "offline.state.failed": "Not everything could be stored yet. The next visit tries again.",
  "offline.state.unavailable": "This address cannot be stored for use without a network; that takes a browser with service workers and an https address.",
  "offline.state.desktop": "The desktop program never needs a network.",
  "offline.install": "Install as an app",
  "offline.storage": "Where your project is",
  "offline.storage.persisted":
    "In this browser, on this device, protected from being cleared automatically. It is lost if you delete the browser's data.",
  "offline.storage.bestEffort":
    "In this browser, on this device only. The browser may clear it when space runs out, and so do deleted browser data and private windows. Save anything important as an .elamx file.",
  "offline.storage.week":
    "Safari, and every browser on an iPhone or iPad, deletes it after seven days of use without a visit here. An app on the home screen is exempt: “Share”, then “Add to Home Screen”. It starts with a storage of its own, so save your project as a file first and open it there.",
  "offline.storage.desktop": "On this computer, until you save it as a file. Save anything important as an .elamx file.",
  "offline.storage.ask": "Protect from being cleared",
  "offline.storage.refused": "The browser has not agreed. It may after a few more visits; until then, save as a file.",
  "offline.weekWarning":
    "This project is only in this browser, and the browser deletes it after seven days without a visit here. Save it as a file to keep it.",
  "offline.full": "The browser's space is full: your last changes are not stored and will be gone after a reload. Save the project as a file now.",
  "offline.privacy": "Privacy",
  "offline.privacy.text":
    "All calculations run on this device. eLamX sends no project data, uses no cookies and no statistics, and calls no other server than the one it was loaded from.",
  "offline.licence": "Licence",
  "offline.licence.text": "Free software under the GNU GPL, version 3, without any warranty. Source code:",
  "offline.licence.own": "Licence of eLamX",
  "offline.licence.others": "Licences of the components used",
  "offline.licence.missing": "The text could not be loaded.",
} as const;

export const de: Record<keyof typeof en, string> = {
  "offline.about": "Version {version}",
  "offline.about.hint": "Offline-Betrieb, Speicherort, Lizenzen",
  "offline.about.update": "Neue Version bereit",
  "offline.loadingPage": "Wird geladen …",
  "offline.pageMissing":
    "Diese Seite konnte nicht geladen werden: Es besteht keine Verbindung, oder auf dem Server liegt eine neue Version. Beim Neuladen bleibt Ihr Projekt erhalten.",
  "offline.close": "Schließen",
  "offline.later": "Später",
  "offline.more": "Mehr dazu",
  "offline.save": "Als Datei speichern",
  "offline.updateTitle": "Neue Version",
  "offline.update": "Eine neue Version von eLamX ist bereit. Ihr Projekt bleibt erhalten, nur „Rückgängig“ beginnt von vorn.",
  "offline.updateElsewhere":
    "eLamX wurde in einem anderen Fenster aktualisiert. Dieses läuft noch mit der Version davor. Beim Wechsel bleibt Ihr Projekt erhalten.",
  "offline.updateNow": "Jetzt wechseln",
  "offline.title": "Ohne Netz",
  "offline.state.ready": "Vollständig in diesem Browser gespeichert. eLamX startet und rechnet ohne Netz.",
  "offline.state.storing": "Wird für den Betrieb ohne Netz gespeichert …",
  "offline.state.failed": "Noch nicht alles konnte gespeichert werden. Der nächste Besuch versucht es erneut.",
  "offline.state.unavailable": "Unter dieser Adresse ist kein Betrieb ohne Netz möglich; nötig sind ein Browser mit Service Workern und eine https-Adresse.",
  "offline.state.desktop": "Das Desktop-Programm braucht nie ein Netz.",
  "offline.install": "Als App installieren",
  "offline.storage": "Wo Ihr Projekt liegt",
  "offline.storage.persisted":
    "In diesem Browser auf diesem Gerät, geschützt vor automatischem Löschen. Es geht verloren, wenn Sie die Browserdaten löschen.",
  "offline.storage.bestEffort":
    "Nur in diesem Browser auf diesem Gerät. Bei Platzmangel darf der Browser es löschen; auch gelöschte Browserdaten und private Fenster entfernen es. Speichern Sie Wichtiges als .elamx-Datei.",
  "offline.storage.week":
    "Safari und jeder Browser auf iPhone und iPad löschen es nach sieben Nutzungstagen ohne Besuch dieser Seite. Ausgenommen ist die App auf dem Home-Bildschirm: „Teilen“, dann „Zum Home-Bildschirm“. Sie beginnt mit eigenem Speicher; sichern Sie Ihr Projekt deshalb vorher als Datei und öffnen Sie es dort.",
  "offline.storage.desktop": "Auf diesem Rechner, bis Sie es als Datei speichern. Speichern Sie Wichtiges als .elamx-Datei.",
  "offline.storage.ask": "Vor Löschen schützen",
  "offline.storage.refused": "Der Browser hat nicht zugestimmt. Nach einigen Besuchen kann sich das ändern; speichern Sie bis dahin als Datei.",
  "offline.weekWarning":
    "Dieses Projekt liegt nur in diesem Browser, und der löscht es nach sieben Tagen ohne Besuch dieser Seite. Als Datei bleibt es Ihnen erhalten.",
  "offline.full": "Der Speicherplatz des Browsers ist voll: Ihre letzten Änderungen sind nicht gesichert und nach dem Neuladen weg. Speichern Sie das Projekt jetzt als Datei.",
  "offline.privacy": "Datenschutz",
  "offline.privacy.text":
    "Alle Rechnungen laufen auf diesem Gerät. eLamX sendet keine Projektdaten, verwendet weder Cookies noch Statistik und ruft keinen anderen Server auf als den, von dem es geladen wurde.",
  "offline.licence": "Lizenz",
  "offline.licence.text": "Freie Software unter der GNU GPL, Version 3, ohne jede Gewährleistung. Quelltext:",
  "offline.licence.own": "Lizenz von eLamX",
  "offline.licence.others": "Lizenzen der verwendeten Bestandteile",
  "offline.licence.missing": "Der Text konnte nicht geladen werden.",
};
