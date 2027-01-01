import QtQuick
import Quickshell
import Quickshell.Io

Scope {
    id: root
    required property var desktop
    function removeDockAlias(item) {
        if (desktop.dockPreferencesBusy)
            return;
        if (item.action === "file")
            desktop.settingsState.setPreference("dockFiles",
                (Theme.preferences.dockFiles || []).filter(path => path !== item.path));
        else if (item.action === "folder")
            desktop.settingsState.setPreference("dockFolders",
                (Theme.preferences.dockFolders || []).filter(folder => folder.path !== item.folder.path));
    }
    function revealDockAlias(item) {
        if (item.action === "folder")
            desktop.openFiles(item.folder.path);
        else {
            if (!desktop.ensureFilesWindow())
                return;
            desktop.filesState.nextSelection = item.path;
            desktop.openFiles(item.path.slice(0, item.path.lastIndexOf("/")) || "/");
        }
    }

    property string aliasError: ""
    function openFileAlias(path) {
        if (fileAliasWorker.running) {
            aliasError = "Wait for the current file to open";
            aliasErrorTimer.restart();
            return;
        }
        aliasError = "";
        fileAliasWorker.command = ["lumen-file-alias", path];
        fileAliasWorker.running = true;
    }
    Timer {
        id: aliasErrorTimer
        interval: 6000
        onTriggered: root.aliasError = ""
    }
    Process {
        id: fileAliasWorker
        property bool received: false
        onRunningChanged: if (running)
            received = false
        stdout: StdioCollector {
            onStreamFinished: {
                try {
                    const result = JSON.parse(text);
                    fileAliasWorker.received = true;
                    root.aliasError = result.error || "";
                } catch (error) {
                    root.aliasError = "The file alias could not be opened";
                }
                aliasErrorTimer.restart();
            }
        }
        onExited: (code, status) => {
            if (!received) {
                root.aliasError = "The file alias service is unavailable";
                aliasErrorTimer.restart();
            }
        }
    }
}
