import QtQuick
import QtQuick.Controls
import QtQuick.Window
import Quickshell

FloatingWindow {
    required property var shell
    required property var service
    property int windowNumber: 1
    title: "Files" + (windowNumber > 1 ? " " + windowNumber : "") + " — " + (
        service.path === "trash:" ? "Trash" : service.path.split("/").pop() || "Computer")
    visible: false
    implicitWidth: 900
    implicitHeight: 600
    minimumSize: Qt.size(480, 320)
    readonly property int labelRowHeight: 31 + Theme.textRole("label") - 12
    readonly property int footerHeight: 20 + Theme.textRole("metadata") - 11
    readonly property var defaultFavorites: [
        {
            name: "Home",
            path: Quickshell.env("HOME")
        },
        {
            name: "Desktop",
            path: Quickshell.env("HOME") + "/Desktop"
        },
        {
            name: "Documents",
            path: Quickshell.env("HOME") + "/Documents"
        },
        {
            name: "Downloads",
            path: Quickshell.env("HOME") + "/Downloads"
        },
        {
            name: "Pictures",
            path: Quickshell.env("HOME") + "/Pictures"
        },
        {
            name: "Music",
            path: Quickshell.env("HOME") + "/Music"
        },
        {
            name: "Videos",
            path: Quickshell.env("HOME") + "/Videos"
        },
        {
            name: "Data",
            path: Quickshell.env("HOME") + "/data"
        }
    ]
    color: "transparent"
    surfaceFormat.opaque: false
    property bool minimized: false
    property var swayContainer: 0
    readonly property bool listMode: service.viewMode === "list"
    readonly property bool galleryMode: service.viewMode === "gallery"
    readonly property bool columnsMode: service.viewMode === "columns"
    property int selected: -1
    property var selectedPaths: []
    property var bandPreviewPaths: null
    readonly property real selectionGutter: 12
}
