import QtQuick
import Quickshell
import Quickshell.Io
import Quickshell.Wayland

PanelWindow {
    id: popup
    required property var controller
    property alias menuCards: cards
    screen: controller.output
    visible: controller.path.length > 0 && controller.selected !== null
    anchors {
        top: true
        bottom: true
        left: true
        right: true
    }
    exclusionMode: ExclusionMode.Ignore
    mask: Region {
        y: Theme.barHeight
        width: popup.width
        height: popup.height - Theme.barHeight
    }
    color: "transparent"
    WlrLayershell.namespace: "global-menu-prototype-popup"
    WlrLayershell.layer: WlrLayer.Overlay
    // Release the layer before dispatching an app action; bridge still validates its focus token.
    WlrLayershell.keyboardFocus: WlrKeyboardFocus.Exclusive
    FocusScope {
        anchors.fill: parent
        focus: true
        HoverHandler {
            blocking: false
            onPointChanged: if (hovered)
                controller.trackHoverPointer(point.position.x, point.position.y)
            onHoveredChanged: if (!hovered)
                controller.hoverBlock = null
        }
        Keys.onEscapePressed: controller.back()
        Keys.onDownPressed: controller.step(1)
        Keys.onUpPressed: controller.step(-1)
        Keys.onReturnPressed: controller.enterItem()
        Keys.onEnterPressed: controller.enterItem()
        Keys.onRightPressed: {
            const n = controller.node(controller.highlighted[controller.path.length - 1], controller.state.menu);
            if (n && n.submenu)
                controller.enterItem();
            else if (controller.path.length === 1)
                controller.switchTop(1);
        }
        Keys.onLeftPressed: {
            if (controller.path.length > 1)
                controller.back();
            else
                controller.switchTop(-1);
        }
        MouseArea {
            anchors.fill: parent
            onClicked: controller.path = []
        }
        Repeater {
            id: cards
            model: controller.path
            MenuCard {
                required property int modelData
                required property int index
                host: controller
                menuNode: controller.node(modelData, controller.state.menu)
                depth: index
                availableHeight: Math.max(40, popup.height - Theme.barHeight - 100)
                maximumWidth: popup.width - 16
                x: {
                    if (index === 0)
                        return Math.max(8, Math.min(controller.menuX, popup.width - width - 8));
                    const previous = cards.itemAt(index - 1);
                    if (!previous)
                        return 8;
                    return previous.x + previous.width + width + 4 <= popup.width - 8 ?
                        previous.x + previous.width + 4 : Math.max(8, previous.x - width - 4);
                }
                y: Math.max(Theme.barHeight + 1, Math.min(index === 0 ? Theme.barHeight + 1 : (
                        controller.pathY[index] || Theme.barHeight + 1), popup.height - height - 92))
            }
        }
    }
}
