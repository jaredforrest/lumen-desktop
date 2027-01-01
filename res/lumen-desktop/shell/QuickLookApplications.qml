import QtQuick
import QtQuick.Controls
import Quickshell

Popup {
    id: openWith
    required property var owner
    required property var service
    onClosed: owner.chooserIntent = null
    anchors.centerIn: parent
    width: Math.min(380, parent.width - 32)
    height: Math.min(360, parent.height - 32)
    modal: true
    focus: true
    padding: 12
    background: Rectangle {
        radius: 12
        color: Theme.colors.background
        border.color: Theme.outline
    }
    contentItem: ListView {
        clip: true
        model: owner.applications
        ScrollBar.vertical: DesktopScrollBar {}
        delegate: CapturedActionButton {
            required property var modelData
            width: ListView.view.width
            text: modelData.name
            selection: owner.chooserIntent ? Object.assign({}, owner.chooserIntent, {
                application: modelData.id
            }) : null
            enabled: !!selection && !service.actionBusy
            onActivatedIntent: captured => {
                service.invoke(captured, "open-with", {}, captured.application);
                openWith.close();
            }
        }
        PanelLabel {
            width: parent.width
            visible: owner.applications.length === 0
            text: "No applications registered for this file"
            wrapMode: Text.WordWrap
        }
    }
}
