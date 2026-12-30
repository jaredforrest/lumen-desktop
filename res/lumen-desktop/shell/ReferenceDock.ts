// .pragma library

// Keep the authored order and geometry independent of the installed apps.
function slot(key, name, geometry, launch) {
  return {
    key: key,
    name: name,
    appId: launch.appId || null,
    center: geometry.center,
    action: launch.action || null,
    image: key + ".svg",
    canvas: geometry.canvas,
    bottom: geometry.bottom,
  };
}

var items = [
  slot("files", "Files", { "center": 48, "canvas": 67, "bottom": 14 }, { "action": "files" }),
  slot("applications", "Applications", { "center": 121, "canvas": 68, "bottom": 13 }, { "action": "launcher" }),
  slot("browser", "Browser", { "center": 194, "canvas": 68, "bottom": 13 }, { "appId": "brave-browser" }),
  slot("messages", "Messages", { "center": 267, "canvas": 68, "bottom": 13 }, {}),
  slot("mail", "Mail", { "center": 341, "canvas": 68, "bottom": 13 }, {}),
  slot("maps", "Maps", { "center": 414, "canvas": 68, "bottom": 13 }, {}),
  slot("photos", "Photos", { "center": 487, "canvas": 68, "bottom": 13 }, { "appId": "org.darktable.darktable" }),
  slot("calls", "Calls", { "center": 561, "canvas": 68, "bottom": 13 }, {}),
  slot("phone", "Phone", { "center": 634, "canvas": 68, "bottom": 13 }, {}),
  slot("calendar", "Calendar", { "center": 707, "canvas": 62, "bottom": 16 }, { "action": "calendar" }),
  slot("contacts", "Contacts", { "center": 781, "canvas": 68, "bottom": 13 }, { "appId": "org.gnome.Contacts" }),
  slot("reminders", "Reminders", { "center": 854, "canvas": 68, "bottom": 13 }, {}),
  slot("notes", "Notes", { "center": 927, "canvas": 68, "bottom": 13 }, { "appId": "obsidian" }),
  slot(
    "freeform",
    "Freeform",
    { "center": 1001, "canvas": 68, "bottom": 13 },
    { "appId": "com.github.xournalpp.xournalpp" },
  ),
  slot("tv", "TV", { "center": 1074, "canvas": 68, "bottom": 13 }, { "appId": "mpv" }),
  slot("music", "Music", { "center": 1147, "canvas": 68, "bottom": 13 }, { "appId": "audacity" }),
  slot("keynote", "Keynote", { "center": 1221, "canvas": 70, "bottom": 12 }, { "appId": "impress" }),
  slot("numbers", "Numbers", { "center": 1294, "canvas": 68, "bottom": 13 }, { "appId": "calc" }),
  slot("pages", "Pages", { "center": 1367, "canvas": 68, "bottom": 12 }, { "appId": "writer" }),
  slot("games", "Games", { "center": 1441, "canvas": 68, "bottom": 13 }, {}),
  slot("appstore", "App Store", { "center": 1514, "canvas": 68, "bottom": 13 }, {}),
  slot("phone", "Phone Link", { "center": 1588, "canvas": 62, "bottom": 16 }, { "appId": "phone-mirror" }),
  slot("settings", "System Settings", { "center": 1661, "canvas": 68, "bottom": 13 }, { "action": "settings" }),
  slot("news", "News", { "center": 1734, "canvas": 68, "bottom": 13 }, {}),
  slot("feedback", "Feedback Assistant", { "center": 1807, "canvas": 54, "bottom": 20 }, {}),
  slot("utility-a", "Preview", { "center": 1914, "canvas": 68, "bottom": 13 }, { "appId": "org.gnome.Evince" }),
  slot("downloads", "Downloads", { "center": 1987, "canvas": 68, "bottom": 13 }, { "action": "downloads" }),
  slot("trash", "Trash", { "center": 2094, "canvas": 66.28571428571429, "bottom": 13 }, { "action": "trash" }),
];
