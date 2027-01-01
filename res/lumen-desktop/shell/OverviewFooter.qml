import QtQuick
import QtQuick.Controls
import QtQuick.Window

Column {
    id: footer
    required property var overview
    property alias assignmentBox: assignment
    spacing: 10
    visible: !(overview.shell.groupMembershipDrag && overview.shell.groupMembershipDrag.active)
    Row {
        visible: overview.managementExpanded || overview.draggedId > 0
        width: parent.width
        height: Math.max(30, workspace.implicitHeight, moveCommand.implicitHeight, output.implicitHeight)
        spacing: 8
        DesktopComboBox {
            id: workspace
            width: (parent.width - 136) / 2
            model: overview.workspaces.filter(item => item.available)
            textRole: "label"
            Accessible.name: "Destination desktop"
        }
        DialogButton {
            id: moveCommand
            width: 120
            text: "Move Window"
            enabled: !!overview.current && !overview.busy && workspace.count > 0
            onClicked: overview.send({
                action: "move",
                id: overview.current.id,
                pid: overview.current.pid,
                logicalId: workspace.model[workspace.currentIndex].logicalId,
                sessionEpoch: overview.sessionEpoch
            })
        }
        DesktopComboBox {
            id: output
            width: (parent.width - 136) / 2
            enabled: !!overview.current && !overview.busy
            model: overview.outputs
            textRole: "label"
            Accessible.name: "Destination display"
            onActivated: index => {
                if (overview.current)
                    overview.send({
                        action: "output",
                        id: overview.current.id,
                        pid: overview.current.pid,
                        output: overview.outputs[index].name
                    });
            }
        }
    }
    Row {
        visible: overview.managementExpanded
        spacing: 8
        width: parent.width
        height: Math.max(30, assignment.implicitHeight, assignCommand.implicitHeight)
        DesktopComboBox {
            id: assignment
            width: parent.width - 168
            model: overview.assignmentChoices
            textRole: "label"
            Accessible.name: "Persistent application desktop assignment"
        }
        DialogButton {
            id: assignCommand
            width: 160
            text: "Assign Application"
            enabled: !!overview.current && !!overview.current.application && !overview.busy
            onClicked: {
                const choice = overview.assignmentChoices[assignment.currentIndex];
                overview.send({
                    action: "assign",
                    id: overview.current.id,
                    pid: overview.current.pid,
                    kind: choice.kind,
                    target: choice.target,
                    sessionEpoch: overview.sessionEpoch
                });
            }
        }
    }
    Flow {
        width: parent.width
        spacing: 20
        PanelLabel {
            width: Math.max(200, parent.width - (recentOrdering.visible ? recentOrdering.width + 20 : 0))
            topPadding: 4
            font.pixelSize: Theme.textRole("metadata")
            color: Theme.colors.muted
            text: overview.error || (overview.current && overview.current.transferUnavailable || "") || (
                overview.current && overview.current.allDesktopMembership &&
                    overview.current.allDesktopMembership.reason ? overview.current.allDesktopMembership.reason : "") ||
                (overview.draggedId > 0 ? "Choose a desktop, then Move Window · Escape to cancel" :
                    "Arrow keys to select · Return to open · Escape to close")
            wrapMode: Text.WordWrap
        }
        SettingsToggle {
            id: recentOrdering
            visible: overview.managementExpanded
            width: Math.min(parent.width, 250 * Theme.textScale)
            height: Math.max(36, implicitHeight)
            text: "Recent desktop order"
            enabled: !overview.busy
            Accessible.name: "Order desktops by recent use"
            checked: overview.autoReorder
            onToggled: overview.send({
                action: "ordering",
                enabled: checked
            })
        }
    }
}
