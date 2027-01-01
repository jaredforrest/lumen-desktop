import QtQuick
import QtQuick.Controls

Item {
    id: previewPane
    required property var hostWindow
    required property var views
    visible: hostWindow.previewVisible
    x: views.x + views.width + 8
    y: views.y
    width: parent.width - x - 14
    height: views.height
    Rectangle {
        width: 1
        height: parent.height
        color: Theme.hairline
    }
    Column {
        x: 12
        width: parent.width - 12
        spacing: 10
        PanelLabel {
            width: parent.width
            text: hostWindow.current ? hostWindow.current.name : "Select an item"
            textFormat: Text.PlainText
            wrapMode: Text.WrapAnywhere
            maximumLineCount: 3
            font.weight: Font.DemiBold
        }
        PanelLabel {
            width: parent.width
            text: hostWindow.current ? (hostWindow.current.directory ? "Folder" : hostWindow.sizeText(
                    hostWindow.current)) : ""
            color: Theme.colors.muted
            font.pixelSize: Theme.textRole("metadata")
        }
        PreviewResourceConsumer {
            manager: hostWindow.service.previewResourceRetirement
            sourceObjects: [sidebarPreviewImage]
        }
        Image {
            id: sidebarPreviewImage
            visible: hostWindow.service.preview.type === "image"
            width: parent.width
            height: visible ? Math.max(80, previewPane.height - 105) : 0
            source: visible ? hostWindow.service.preview.uri || "" : ""
            sourceSize: Qt.size(800, 800)
            fillMode: Image.PreserveAspectFit
            asynchronous: true
            PanelLabel {
                visible: parent.status === Image.Error
                anchors.centerIn: parent
                text: "Preview unavailable"
                color: Theme.colors.muted
            }
        }
        Flickable {
            visible: hostWindow.service.preview.type !== "image"
            width: parent.width
            height: Math.max(40, previewPane.height - 110)
            clip: true
            contentHeight: previewText.height
            contentWidth: width
            PanelLabel {
                id: previewText
                width: parent.width
                text: hostWindow.current ? hostWindow.service.preview.text || hostWindow.service.preview.error || (
                    hostWindow.service.previewBusy ? "Loading preview…" : "Preview unavailable") : ""
                textFormat: Text.PlainText
                wrapMode: Text.WrapAnywhere
                elide: Text.ElideNone
                font.pixelSize: Theme.textRole("label")
            }
        }
        PanelLabel {
            visible: !!hostWindow.service.preview.truncated
            text: "Preview shortened"
            font.pixelSize: Theme.textRole("caption")
            color: Theme.colors.muted
        }
    }
}
