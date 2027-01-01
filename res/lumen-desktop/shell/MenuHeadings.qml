import QtQuick
import QtQuick.Controls
import Quickshell

Row {
    id: headings
    required property var controller
    readonly property var shell: controller.shell
    readonly property var exported: controller.exported
    readonly property alias brandButtonItem: brandButton
    readonly property alias applicationButtonItem: applicationButton
    readonly property alias fullscreenExitButtonItem: fullscreenExitButton
    readonly property alias exportedHeadingsItem: exportedHeadings
    readonly property alias overflowButtonItem: overflowButton
    x: 16
    anchors.verticalCenter: parent.verticalCenter
    spacing: 0
    MenuButton {
        id: brandButton
        text: ""
        iconName: "lumen"
        strong: true
        selected: controller.menu === "Desktop"
        onClicked: controller.toggle("Desktop", mapToItem(controller.contentItem, 0, 0).x)
    }
    AbstractButton {
        id: fullscreenExitButton
        objectName: "fullscreen-exit"
        visible: controller.outputFullscreen
        property string pressedOutput: ""
        implicitWidth: exitLabel.implicitWidth + 40
        implicitHeight: 24
        Accessible.name: "Exit Full Screen"
        Accessible.description: controller.shortcutHint({
            action: "fullscreen"
        })
        function exitOutput(name) {
            if (!controller.outputFullscreen || name !== controller.outputName)
                return;
            Quickshell.execDetached(["lumen-focus-window", "--exit-fullscreen", name]);
        }
        onPressed: pressedOutput = controller.outputName
        onCanceled: pressedOutput = ""
        onClicked: {
            const name = pressedOutput;
            pressedOutput = "";
            exitOutput(name);
        }
        Accessible.onPressAction: exitOutput(controller.outputName)
        background: Rectangle {
            radius: 6
            color: parent.hovered || parent.down ? Theme.colors.hover : "transparent"
            border.width: parent.activeFocus ? 1 : 0
            border.color: Theme.colors.accent
        }
        contentItem: Item {
            Rectangle {
                x: 8
                anchors.verticalCenter: parent.verticalCenter
                width: 12
                height: 12
                radius: 6
                color: "#28c840"
                Text {
                    anchors.centerIn: parent
                    text: "↙"
                    color: "#17321d"
                    font.pixelSize: 10
                }
            }
            Text {
                id: exitLabel
                x: 26
                anchors.verticalCenter: parent.verticalCenter
                text: "Exit Full Screen"
                color: Theme.colors.text
                font.family: Theme.font
                font.pixelSize: 13
            }
        }
    }
    MenuButton {
        id: applicationButton
        width: Math.min(implicitWidth, Math.max(60, Math.min(160, controller.menuBudget * 0.4)))
        text: controller.menu !== "" ? controller.menuAppName : controller.displayName
        strong: true
        selected: controller.menu === "Application"
        onClicked: {
            controller.selectedWindow = shell.active;
            controller.toggle("Application", mapToItem(controller.contentItem, 0, 0).x);
        }
    }
    Repeater {
        id: exportedHeadings
        model: controller.menuHeadings.slice(0, controller.visibleHeadingCount)
        MenuButton {
            required property var modelData
            text: modelData.label
            enabled: modelData.enabled
            opacity: enabled ? 1 : 0.45
            selected: modelData.heading ? controller.menu === modelData.heading : exported.path.length > 0 &&
                exported.path[0] === modelData.exportId && exported.output === controller.screen
            onEntered: if (modelData.exportId !== undefined && exported.path.length && exported.path[
                    0] !== modelData.exportId)
                exported.openMenu(modelData.exportId, mapToItem(controller.contentItem, 0, 0).x, controller.screen)
            onClicked: {
                controller.selectedWindow = shell.active;
                if (modelData.heading)
                    controller.toggle(modelData.heading, mapToItem(controller.contentItem, 0, 0).x);
                else {
                    const context = controller.menu ? controller.headingContext() : undefined;
                    controller.menu = "";
                    if (context && !controller.validHeadingContext(context))
                        return;
                    exported.openMenu(modelData.exportId, mapToItem(controller.contentItem,
                            0, 0).x, controller.screen, context);
                }
            }
        }
    }
    MenuButton {
        id: overflowButton
        visible: controller.overflowItems.length > 0
        text: "»"
        selected: controller.menu === "Overflow"
        Accessible.name: "More menus and status controls"
        onClicked: {
            controller.selectedWindow = shell.active;
            controller.toggle("Overflow", mapToItem(controller.contentItem, 0, 0).x);
        }
    }
    function exportX(id) {
        for (let i = 0; i < exportedHeadings.count; i++) {
            const b = exportedHeadings.itemAt(i);
            if (b.modelData.exportId === id)
                return b.mapToItem(controller.contentItem, 0, 0).x;
        }
        return overflowButton.mapToItem(controller.contentItem, 0, 0).x;
    }
    function headingRing() {
        return [
            {
                heading: "Desktop",
                x: brandButton.mapToItem(controller.contentItem, 0, 0).x
            },
            {
                heading: "Application",
                x: applicationButton.mapToItem(controller.contentItem, 0, 0).x
            }
        ].concat(controller.menuHeadings.filter(n => n.enabled).map(n => Object.assign({}, n, {
                x: n.exportId !== undefined ? exportX(n.exportId) : headingX(n.heading)
            })));
    }
    function headingX(name) {
        for (let i = 0; i < exportedHeadings.count; i++) {
            const b = exportedHeadings.itemAt(i);
            if (b.modelData.heading === name)
                return b.mapToItem(controller.contentItem, 0, 0).x;
        }
        return overflowButton.mapToItem(controller.contentItem, 0, 0).x;
    }
}
