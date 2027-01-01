import QtQuick
import QtQuick.Controls
import QtQuick.Window

Item {
    required property var overview
    required property var desktopWindowDrag
    required property var activation
    required property var groupsDialog
    property alias strip: desktopStrip
    property alias desktopChoice: manageDesktop
    property alias groupsButton: manageGroups
    height: orderHelp.visible ? orderHelp.y + orderHelp.height : desktopStrip.height
    DesktopStrip {
        id: desktopStrip
        x: 20
        y: 0
        width: parent.width - 40
        height: implicitHeight
        desktops: overview.workspaces
        revision: overview.revision
        sessionEpoch: overview.sessionEpoch
        busy: overview.busy
        dropController: desktopWindowDrag
        outputId: overview.outputs[desktopOutput.currentIndex] ? overview.outputs[
            desktopOutput.currentIndex].logicalId : ""
        selectedId: overview.managedDesktopId
        onSelectedIdChanged: overview.managedDesktopId = selectedId
        onActivateDesktop: desktop => {
            overview.managedDesktopId = desktop.logicalId;
            overview.visible = false;
            activation.data = {
                action: "workspace",
                logicalId: desktop.logicalId,
                sessionEpoch: overview.sessionEpoch
            };
            activation.restart();
        }
        onReorderRequested: request => overview.send(request)
        onCancelledEdit: reason => overview.error = reason
    }
    Flow {
        id: desktopCommands
        visible: overview.managementExpanded
        x: 20
        y: desktopStrip.y + desktopStrip.height + 8
        spacing: 6
        width: parent.width - 40
        DesktopComboBox {
            id: desktopOutput
            width: Math.min(parent.width, 120 * Theme.textScale)
            model: overview.outputs
            textRole: "label"
            Accessible.name: "Desktop display"
            enabled: !overview.busy && !desktopStrip.editing
            onCurrentIndexChanged: {
                const id = (overview.outputs[currentIndex] || {}).logicalId;
                if (!overview.managedDesktop || overview.managedDesktop.outputId !== id) {
                    const next = overview.workspaces.find(item => item.available && item.outputId === id);
                    overview.managedDesktopId = next ? next.logicalId : "";
                }
            }
        }
        DesktopComboBox {
            id: manageDesktop
            width: Math.min(parent.width, 150 * Theme.textScale)
            model: overview.workspaces.filter(item => item.outputId === (overview.outputs[
                    desktopOutput.currentIndex] || {}).logicalId && item.available)
            textRole: "label"
            Accessible.name: "Manage desktop"
            enabled: !overview.busy && !desktopStrip.editing
            onActivated: index => overview.managedDesktopId = model[index].logicalId
        }
        DialogButton {
            width: Math.max(76, implicitWidth)
            text: "New"
            Accessible.name: "Create desktop"
            enabled: !overview.busy && !desktopStrip.editing && overview.outputs.length > 0
            onClicked: overview.send({
                action: "desktop-create",
                outputId: overview.outputs[desktopOutput.currentIndex].logicalId,
                revision: overview.revision,
                sessionEpoch: overview.sessionEpoch
            })
        }
        DialogButton {
            width: Math.max(76, implicitWidth)
            text: "Remove"
            Accessible.name: "Remove desktop"
            enabled: overview.removalSupported && !overview.busy && !desktopStrip.editing &&
                !!overview.managedDesktop && overview.workspaces.filter(
                item => item.outputId === overview.managedDesktop.outputId && item.available).length > 1
            onClicked: overview.beginRemoval()
        }
    }
    Flow {
        id: orderCommands
        visible: overview.managementExpanded || desktopStrip.editing
        x: 20
        y: desktopCommands.y + (desktopCommands.visible ? desktopCommands.implicitHeight : 0) + 6
        spacing: 6
        width: parent.width - manageGroups.width - 50
        DialogButton {
            width: 42
            text: "←"
            Accessible.name: "Move desktop left"
            enabled: !overview.busy
            onClicked: {
                desktopStrip.selectedId = overview.managedDesktopId;
                desktopStrip.step(-1);
            }
        }
        DialogButton {
            width: 42
            text: "→"
            Accessible.name: "Move desktop right"
            enabled: !overview.busy
            onClicked: {
                desktopStrip.selectedId = overview.managedDesktopId;
                desktopStrip.step(1);
            }
        }
        DialogButton {
            width: Math.max(80, implicitWidth)
            text: "Save Order"
            visible: desktopStrip.editing
            enabled: !overview.busy
            onClicked: desktopStrip.commit()
        }
        DialogButton {
            width: Math.max(65, implicitWidth)
            text: "Cancel"
            visible: desktopStrip.editing
            onClicked: desktopStrip.cancel()
        }
    }
    DialogButton {
        id: manageGroups
        visible: overview.managementExpanded
        x: parent.width - width - 20
        y: orderCommands.y
        width: Math.max(128, implicitWidth)
        objectName: "window-groups-open"
        text: "Window Groups"
        Accessible.name: "Manage window groups"
        enabled: !!overview.windowGroups && !desktopStrip.editing
        onClicked: groupsDialog.open()
    }

    PanelLabel {
        id: orderHelp
        visible: overview.managementExpanded || desktopStrip.editing
        x: 20
        y: orderCommands.y + Math.max(30, orderCommands.implicitHeight, manageGroups.height) + 5
        width: parent.width - 40
        height: Math.max(16, implicitHeight)
        wrapMode: Text.WordWrap
        font.pixelSize: Theme.textRole("caption")
        color: Theme.colors.muted
        text: desktopStrip.editing ? "Manual order turns off recent-use ordering · Return to save · Escape to cancel" :
            "Drag desktops to reorder · Control + Left/Right to preview order"
    }
}
