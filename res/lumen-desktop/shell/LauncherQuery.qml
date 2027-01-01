import QtQuick

QtObject {
    required property var launcher
    required property var clipboard
    readonly property var shell: launcher.shell
    readonly property var service: launcher.service
    readonly property string provider: launcher.provider
    readonly property var actions: [
        {
            id: "text-tools",
            title: "Text Tools",
            subtitle: "Dictionary, read aloud and shared replacements",
            glyph: "document",
            enabled: true
        },
        {
            id: "overview",
            title: "Window Overview",
            subtitle: "Windows, workspaces and displays",
            glyph: "screen",
            enabled: true
        },
        {
            id: "focus",
            title: shell.notifications.dnd ? "Turn Focus Off" : "Turn Focus On",
            subtitle: shell.notifications.dnd ? "Resume notification banners" : "Silence notification banners",
            glyph: "moon",
            enabled: shell.notifications.available
        },
        {
            id: "mute",
            title: shell.audioState.muted ? "Unmute Sound" : "Mute Sound",
            subtitle: "Change the current sound output",
            glyph: "speaker",
            enabled: shell.audioState.available
        },
        {
            id: "up",
            title: "Increase Volume",
            subtitle: "Raise volume by 5%",
            glyph: "speaker",
            enabled: shell.audioState.available
        },
        {
            id: "down",
            title: "Decrease Volume",
            subtitle: "Lower volume by 5%",
            glyph: "speaker-low",
            enabled: shell.audioState.available
        },
        {
            id: "emoji",
            title: "Emoji & Symbols",
            subtitle: "Open the Character Viewer",
            glyph: "grid",
            enabled: true
        },
        {
            id: "capture",
            title: "Take a Screenshot",
            subtitle: "Open screenshot capture options",
            glyph: "capture",
            enabled: true
        },
        {
            id: "controls",
            title: "Open Control Centre",
            subtitle: "Sound, connectivity and display controls",
            glyph: "controls",
            enabled: true
        },
        {
            id: "calendar",
            title: "Open Calendar",
            subtitle: "Show calendar and notifications",
            glyph: "calendar",
            enabled: true
        },
        {
            id: "lock",
            title: "Lock Screen",
            subtitle: "Lock this desktop session",
            glyph: "lock",
            enabled: true
        }
    ]
    property var results: {
        const query = launcher.queryText.toLowerCase().trim(), words = query.split(/\s+/).filter(Boolean);
        const match = text => words.every(w => text.toLowerCase().includes(w));
        let apps = launcher.providerEnabled("Applications") ? shell.entries.filter(
            e => !e.noDisplay && match(shell.appLabel(e) + " " + e.id + " " + (e.genericName || ""))).sort((a,
                b) => Number(shell.appLabel(b).toLowerCase().startsWith(query)) - Number(shell.appLabel(
                a).toLowerCase().startsWith(query)) || shell.appLabel(a).localeCompare(shell.appLabel(b))).map(e => ({
                    kind: "app",
                    id: e.id,
                    title: shell.appLabel(e),
                    subtitle: e.genericName || "Application",
                    entry: e
                })) : [];
        let menuRows = [];
        const exported = shell.exportedMenu;
        function collect(node, parents) {
            if (!node.visible || !node.enabled)
                return;
            const title = exported.label(node.label), parts = parents.concat(title ? [title] : []);
            if (!node.submenu && !node.separator && title && match(parts.join(" ")))
                menuRows.push({
                    kind: "menu-command",
                    id: node.id,
                    token: exported.state.token,
                    title: title,
                    subtitle: parts.join(" › "),
                    glyph: "list"
                });
            for (const child of node.children || [])
                collect(child, parts);
        }
        if (launcher.providerEnabled("Actions") && exported.state.menu)
            for (const child of exported.state.menu.children)
                collect(child, []);
        let actionRows = launcher.providerEnabled("Actions") ? actions.filter(
            a => a.enabled && match(a.title + " " + a.subtitle)).map(a => Object.assign({
                kind: "action"
            }, a)) : [];
        if (provider === "Clipboard")
            return clipboard.entries.map(e => ({
                        kind: "clipboard",
                        id: e.id,
                        title: e.text,
                        subtitle: "Clipboard history · Select to copy",
                        glyph: "document"
                    }));
        if (provider === "Applications")
            return apps;
        if (provider === "Files")
            return launcher.providerEnabled("Files") ? service.files : [];
        if (provider === "Actions")
            return actionRows.concat(menuRows);
        if (!query)
            return [];
        return apps.slice(0, 6).concat(launcher.providerEnabled("Files") ? service.files.slice(0,
                12) : [], actionRows.slice(0, 5), menuRows.slice(0, 8));
    }
}
