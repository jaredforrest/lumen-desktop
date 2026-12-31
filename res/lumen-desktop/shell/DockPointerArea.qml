import QtQuick
import "DockInteraction.js" as DockInteraction

MouseArea {
    required property var controller
    required property var tipState
    required property var hideDelay
    required property var keys
    readonly property var shell: controller.shell
    function removeDrag(source) {
        if (["file", "folder"].includes(source.action))
            shell.removeDockAlias(source);
        else if (source.action !== "minimized-window" && source.entry
                 && shell.canConfigureDockEntry(source.entry) && shell.isDockPinned(source.entry))
            shell.updateDockPin(source.entry, "remove");
    }
    function reorderDrag(source, target) {
        if (source.action === "minimized-window" || target.action === "minimized-window") return;
        if (source.entry && target.entry && shell.isDockPinned(target.entry))
            shell.reorderDockPin(source.entry, target.entry);
    }
    x: 0; y: 28; width: parent.width; height: parent.height-28
    hoverEnabled: true; acceptedButtons: Qt.LeftButton | Qt.RightButton
    onEntered:{controller.revealed=true;hideDelay.stop();controller.trackPointer(mouseX, mouseY);}
    onPositionChanged: mouse => {
        controller.trackPointer(mouse.x, mouse.y);
        if((mouse.buttons & Qt.LeftButton) && controller.pressedKey && Math.hypot(mouse.x-controller.pressX,
                mouse.y-controller.pressY)>12 && !shell.dockPreferencesBusy){
            const item=controller.dragIntentValid()?controller.pressIntent.item:null;
            if(item && ((item.action!=="minimized-window" && item.entry && shell.canConfigureDockEntry(item.entry)) ||
                        ["file","folder"].includes(item.action)) && !["files","applications","downloads",
                    "trash"].includes(item.key)){controller.dragging=true;keys.forceActiveFocus();}
        }
    }
    onExited:{controller.clearPointer();hideDelay.restart();}
    onCanceled: { controller.cancelDrag(); controller.clearPointer(); }
    onPressed: mouse => {
        tipState.dismiss();
        controller.trackPointer(mouse.x,mouse.y);controller.pressX=mouse.x;controller.pressY=mouse.y;
        controller.dragCompleted=false;
        controller.pressedKey=controller.hovered>=0?shell.referenceDock[controller.hovered].key:"";
        controller.pressIntent=mouse.button===Qt.LeftButton && controller.hovered>=0 && !shell.dockPreferencesBusy?{
            items:shell.referenceDock,item:shell.referenceDock[controller.hovered]}:null;
    }
    onReleased: mouse => {
        controller.trackPointer(mouse.x,mouse.y);
        if(controller.dragging){
            const source=controller.dragIntentValid()?controller.pressIntent.item:null;
            const target=shell.referenceDock[controller.hovered];
            if (source && !containsMouse) removeDrag(source);
            else if (containsMouse && source && target) reorderDrag(source, target);
            controller.cancelDrag();
        }
        if(!containsMouse){controller.pressIntent=null;controller.pressedKey="";controller.clearPointer();}
    }
    onClicked: mouse => {
        if(controller.dragCompleted){controller.dragCompleted=false;return;}
        controller.trackPointer(mouse.x, mouse.y);
        if (controller.hovered < 0) {controller.pressedKey="";controller.pressIntent=null;return;}
        const index = controller.hovered;
        const item = DockInteraction.releaseTarget(shell.referenceDock,controller.pressedKey,index);
        controller.pressedKey="";controller.pressIntent=null;
        if (!item) return;
        if(item.action==="minimized-window" && (mouse.button===Qt.RightButton ||
                    (mouse.modifiers & Qt.ControlModifier)))return;
        if ((mouse.button === Qt.RightButton || (mouse.modifiers & Qt.ControlModifier)) &&
                (item.entry || ["file","folder"].includes(item.action))) {
            controller.openContext(item,index);
        } else shell.activateDock(item, !!(mouse.modifiers & Qt.ShiftModifier), controller.outputName, mouse.modifiers);
    }
}
