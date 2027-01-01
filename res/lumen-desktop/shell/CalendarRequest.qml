import Quickshell.Io

Process {
    id: worker
    required property var card
    stdinEnabled: true
    property bool received: false
    property bool success: false
    onStarted: {
        received = false;
        success = false;
        write(JSON.stringify(card.request) + "\n");
    }
    stdout: StdioCollector {
        onStreamFinished: {
            try {
                const data = JSON.parse(text);
                worker.received = true;
                if (data.error) {
                    card.error = data.error;
                    return;
                }
                if (data.mutationSuccess) {
                    card.editing = false;
                    card.deletePending = false;
                    card.mutationWarning = data.mutationWarning || "";
                }
                if (data.month === undefined || data.month === card.iso(card.month)) {
                    card.apply(data);
                    card.updateSelection();
                }
                worker.success = true;
            } catch (e) {
                card.error = "Unable to read the calendar";
            }
        }
    }
    onExited: (code, status) => {
        if (!received || code !== 0) {
            if (!card.error)
                card.error = "Calendar did not respond";
        }
        if (card.error)
            CalendarHealth.report(card.error);
        if (card.refreshPending) {
            card.refreshPending = false;
            Qt.callLater(card.refresh);
        } else if (success && card.request.action === "list" && card.active)
            Qt.callLater(card.refreshBackground);
    }
}
