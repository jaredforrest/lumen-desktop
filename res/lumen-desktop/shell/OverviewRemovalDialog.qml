import QtQuick
import QtQuick.Controls
import QtQuick.Window

Dialog {
    id: removeDialog
    required property var overview
    property alias destination: removeDestination
    title: "Remove Desktop"
    modal: true
    anchors.centerIn: parent
    width: Math.min(450, parent.width - 40)
    closePolicy: Popup.CloseOnEscape
    background: Rectangle {
        radius: 12
        color: Theme.colors.background
        border.color: Theme.outline
    }
    contentItem: Column {
        spacing: 12
        PanelLabel {
            width: parent.width
            text: overview.removalCapture ? "Remove " + overview.removalCapture.source.label +
                "? Its windows move to the selected desktop. Nothing is closed." : ""
            wrapMode: Text.WordWrap
        }
        DesktopComboBox {
            id: removeDestination
            width: parent.width
            model: overview.removalDestinations
            textRole: "label"
            Accessible.name: "Desktop removal destination"
        }
        Row {
            spacing: 8
            DialogButton {
                text: "Cancel"
                onClicked: removeDialog.close()
            }
            DialogButton {
                text: "Remove Desktop"
                destructive: true
                enabled: !overview.busy && overview.removalDestinations.length > 0
                onClicked: {
                    const capture = overview.removalCapture,
                        target = overview.removalDestinations[removeDestination.currentIndex];
                    overview.send({
                        action: "desktop-remove",
                        source: capture.source.logicalId,
                        destination: target.logicalId,
                        revision: capture.revision,
                        sessionEpoch: capture.sessionEpoch
                    });
                    removeDialog.close();
                }
            }
        }
    }
}
