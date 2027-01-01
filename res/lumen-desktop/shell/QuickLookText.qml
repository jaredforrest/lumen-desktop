import QtQuick
import QtQuick.Controls
import Quickshell

Popup {
    id: recognized
    required property var owner
    anchors.centerIn: parent
    width: Math.min(580, parent.width - 24)
    height: Math.min(380, parent.height - 24)
    modal: true
    focus: true
    padding: 16
    background: Rectangle {
        radius: 12
        color: Theme.colors.background
        border.color: Theme.outline
    }
    contentItem: Column {
        spacing: 10
        PanelLabel {
            text: "Recognized Text"
            font.weight: Font.DemiBold
        }
        ScrollView {
            width: parent.width
            height: recognized.height - 115
            TextArea {
                text: owner.ocrText
                readOnly: true
                selectByMouse: true
                wrapMode: TextEdit.Wrap
                color: Theme.colors.text
                font.family: Theme.font
                Accessible.name: "Recognized text"
                background: Rectangle {
                    color: Theme.colors.field
                    radius: 6
                }
            }
        }
        Row {
            spacing: 8
            DialogButton {
                text: "Copy"
                onClicked: Quickshell.execDetached(["wl-copy", "--", owner.ocrText])
            }
            DialogButton {
                text: "Done"
                onClicked: recognized.close()
            }
        }
    }
}
