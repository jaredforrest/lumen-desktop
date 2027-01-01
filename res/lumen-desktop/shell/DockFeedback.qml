import QtQuick

Item {
    anchors.fill: parent
    required property var controller
    readonly property var shell: controller.shell
    Rectangle {
        visible: controller.dragging && controller.hovered < 0 && controller.removableDrag()
        anchors.horizontalCenter: parent.horizontalCenter
        y: 0
        width: removeLabel.implicitWidth + 20
        height: removeLabel.implicitHeight + 8
        radius: 10
        color: Theme.colors.background
        border.color: Theme.outline
        border.width: 1
        PanelLabel {
            id: removeLabel
            anchors.centerIn: parent
            text: "Remove from Dock"
            font.pixelSize: Theme.textSize(12)
            color: Theme.colors.text
        }
    }
    Rectangle {
        visible: controller.dragging && controller.hovered >= 0
        x: 12 + (controller.position === "right" ? shell.referenceDock.length - 1 - controller.hovered :
                controller.hovered) * controller.slot
        y: 54
        width: 2
        height: 60
        radius: 1
        color: Theme.colors.accent
    }
    PanelSurface {
        visible: !!(controller.dropError || shell.aliasError || shell.applicationCommandError)
        x: Math.max(0, (controller.width - width) / 2)
        y: 0
        width: Math.min(420, controller.width)
        height: 44
        PanelLabel {
            anchors.fill: parent
            anchors.margins: 8
            text: shell.applicationCommandError || controller.dropError || shell.aliasError || ""
            wrapMode: Text.WordWrap
            font.pixelSize: 11
            color: Theme.colors.text
        }
    }
}
