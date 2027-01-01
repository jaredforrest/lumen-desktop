import QtQuick
import QtQuick.Controls

Popup {
    id: errorDetails
    required property var hostWindow
    modal: true
    focus: true
    width: Math.min(600, parent.width - 40)
    height: Math.min(400, parent.height - 40)
    anchors.centerIn: parent
    padding: 18
    background: Rectangle {
        radius: 12
        color: Theme.colors.background
        border.color: Theme.outline
    }
    contentItem: Column {
        spacing: 12
        PanelLabel {
            text: "Operation Details"
            font.weight: Font.DemiBold
        }
        ScrollView {
            width: parent.width
            height: errorDetails.height - 115
            TextArea {
                text: hostWindow.service.error || (hostWindow.service.visibleWarning || hostWindow.service.warning)
                readOnly: true
                selectByMouse: true
                wrapMode: TextEdit.Wrap
                color: Theme.colors.text
                font.family: Theme.font
                background: Rectangle {
                    color: "transparent"
                }
            }
        }
        DialogButton {
            width: 100
            text: "Done"
            onClicked: errorDetails.close()
        }
    }
}
