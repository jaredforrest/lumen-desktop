import QtQuick
import QtQuick.Controls

Row {
    id: headings
    required property var hostWindow
    required property var scrollbar
    visible: hostWindow.listMode
    width: Math.max(0, parent.width - hostWindow.selectionGutter - (scrollbar.visible ? scrollbar.width : 0))
    height: Math.max(26, Theme.textRole("body") + 12)
    Repeater {
        model: hostWindow.compactMetadata ? [
            {
                key: "name",
                label: "Name",
                fraction: 1
            }
        ] : [
            {
                key: "name",
                label: "Name",
                fraction: 0.55
            },
            {
                key: "modified",
                label: "Modified",
                fraction: 0.27
            },
            {
                key: "size",
                label: "Size",
                fraction: 0.18
            }
        ]
        ControlRow {
            required property var modelData
            width: headings.width * modelData.fraction
            height: Math.max(26, implicitHeight)
            topPadding: 3
            bottomPadding: 3
            text: modelData.label + (hostWindow.service.sort === modelData.key ? (
                    hostWindow.service.descending ? " ↓" : " ↑") : "")
            contentItem: PanelLabel {
                text: parent.text
                elide: Text.ElideRight
                verticalAlignment: Text.AlignVCenter
            }
            onClicked: hostWindow.sortBy(modelData.key)
        }
    }
}
