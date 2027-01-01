import QtQuick

QtObject {
    required property var menu
    readonly property var shell: menu.shell
    readonly property var controller: menu.controller
    readonly property var rows: menu.contextAlias ? [
        {
            label: "Open",
            action: "alias-open"
        },
        {
            label: "Show in Files",
            action: "alias-reveal"
        },
        {
            label: "Remove from Dock",
            action: "alias-remove",
            enabled: !shell.dockPreferencesBusy
        }
    ] : menu.contextEntry ? [
        {
            label: "Open New",
            action: "new"
        }
    ].concat(shell.windowsFor(menu.contextEntry).map(w => ({
                label: (w.minimized ? "Minimized — " : "") + (w.title || "Window"),
                action: "window",
                win: w
            }))).concat(!shell.canConfigureDockEntry(menu.contextEntry) ? [] : shell.dockPreferencesBusy ? [
        {
            label: "Saving Dock settings…",
            enabled: false
        }
    ] : shell.isDockPinned(menu.contextEntry) ? [
        {
            label: "Remove from Dock",
            action: "remove"
        },
        {
            label: "Move Earlier",
            action: "earlier"
        },
        {
            label: "Move Later",
            action: "later"
        }
    ] : [
        {
            label: "Keep in Dock",
            action: "pin"
        }
    ]).concat([
        {
            label: "Close Windows",
            action: "close",
            enabled: shell.windowsFor(menu.contextEntry).length > 0
        },
        {
            label: "Request Quit",
            action: "quit",
            enabled: controller.applicationRunning(menu.contextEntry) &&
                typeof shell.applicationInstanceKey === "function" && !!shell.applicationInstanceKey(menu.contextEntry)
        }
    ]).concat(shell.canForceQuit(menu.contextEntry) ? [
        {
            label: "Force Quit…",
            action: "force-quit"
        }
    ] : []) : []
}
