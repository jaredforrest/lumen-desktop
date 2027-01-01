import QtQuick
import Quickshell
import Quickshell.Io
import "FilesReplies.js" as Replies

Process {
    id: transport
    required property var owner
    required property var refreshTimer
    stdinEnabled: true
    onStarted: {
        owner.ready = true;
        for (const line of owner.queued)
            write(line);
        owner.queued = [];
    }
    command: [Quickshell.env("LUMEN_FILES_BIN") || "lumen-files-rust-wip"]
    stdout: SplitParser {
        onRead: line => {
            try {
                const data = JSON.parse(line);
                Replies.accept(owner, data, refreshTimer);
            } catch (e) {
                owner.committedListingId = 0;
                owner.busy = false;
                owner.error = "Unable to read Files results: " + e;
            }
        }
    }
    onExited: (code, status) => {
        owner.cancelApplications();
        owner.committedListingId = 0;
        owner.ready = false;
        owner.queued = [];
        owner.busy = false;
        owner.error = "Files disconnected. Refresh to reconnect.";
    }
}
