import QtQuick

Item {
    required property var controller
    required property var tooltip
    readonly property var shell: controller.shell
    focus: controller.keyboardMode || controller.dragging

    function isNavigation(key) {
        const arrows = controller.vertical ? [Qt.Key_Up, Qt.Key_Down] : [Qt.Key_Left, Qt.Key_Right];
        return key === Qt.Key_Home || key === Qt.Key_End || arrows.includes(key);
    }
    function isContextKey(key) {
        const side = controller.position === "left" ? Qt.Key_Right : Qt.Key_Left;
        return key === Qt.Key_Menu || key === (controller.vertical ? side : Qt.Key_Up);
    }
    function move(event) {
        const n=shell.referenceDock.length;
        controller.keyboardIndex=event.key===Qt.Key_Home?0:event.key===Qt.Key_End?n-1:
            (controller.keyboardIndex+([Qt.Key_Right,Qt.Key_Down].includes(event.key)?1:-1)+n)%n;
        controller.hovered=controller.keyboardIndex;controller.pointerSlot=controller.keyboardIndex;
    }

    Keys.onPressed: event => {
        if (controller.dragging) {
            if (event.key === Qt.Key_Escape) controller.cancelDrag();
            event.accepted = true;
            return;
        }
        if (!controller.keyboardMode) return;
        if (!shell.referenceDock.length || event.key === Qt.Key_Escape) {
            controller.leaveKeyboard();
            event.accepted = true;
            return;
        }
        if (event.key === Qt.Key_F1) { tooltip.help(); event.accepted = true; return; }
        if (isNavigation(event.key)) { move(event); event.accepted = true; return; }
        const item = shell.referenceDock[controller.keyboardIndex];
        if (event.key === Qt.Key_Return || event.key === Qt.Key_Space) {
            controller.leaveKeyboard();
            shell.activateDock(item, !!(event.modifiers & Qt.ShiftModifier), controller.outputName, event.modifiers);
            event.accepted = true;
            return;
        }
        if (isContextKey(event.key)) {
            if (item.entry || ["file", "folder"].includes(item.action))
                controller.openContext(item, controller.keyboardIndex);
            event.accepted = true;
        }
    }
}
