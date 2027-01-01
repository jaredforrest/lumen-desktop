import Quickshell.Io

Process {
    id: background
    required property var card
    stdinEnabled: true
    property int epoch
    property string requestMonth
    property string requestDate
    onStarted: write(JSON.stringify({
        action: "load",
        selectedDate: requestDate,
        month: requestMonth
    }) + "\n")
    stdout: StdioCollector {
        onStreamFinished: {
            try {
                const data = JSON.parse(text);
                if (data.error) {
                    card.backgroundError = data.error;
                    CalendarHealth.report(data.error);
                    return;
                }
                if (background.epoch === card.mutationEpoch && background.requestMonth === card.iso(
                        card.month) && !card.editing && !card.busy) {
                    card.apply(data);
                    card.updateSelection();
                    card.backgroundError = "";
                }
            } catch (e) {
                card.backgroundError = "Calendar refresh is unavailable. Saved events are still displayed.";
                CalendarHealth.report(card.backgroundError);
            }
        }
    }
    onExited: (code, status) => {
        if (code !== 0) {
            card.backgroundError = "Calendar refresh failed. Saved events are still displayed.";
            CalendarHealth.report(card.backgroundError);
        }
        if (requestMonth !== card.iso(card.month) && card.active)
            Qt.callLater(card.refreshBackground);
    }
}
