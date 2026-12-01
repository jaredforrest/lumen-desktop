import QtQml
import Quickshell

QtObject {
    id: root
    property var entries: []
    function refresh() { entries = Array.from(DesktopEntries.applications.values); }
    Component.onCompleted: refresh()
    // ObjectModel.values changes for each insertion; the singleton signals a complete scan.
    property Connections updates: Connections {
        target: DesktopEntries
        function onApplicationsChanged() { Qt.callLater(root.refresh); }
    }
}
