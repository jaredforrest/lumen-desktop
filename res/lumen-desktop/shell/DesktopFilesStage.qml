import QtQuick
import QtQuick.Controls
import QtQuick.Window
Item {
    id:stage
    required property var desktop
    required property var layoutState
    required property var metrics
    readonly property alias backgroundDrop: backgroundDropControl
    readonly property alias actions: actionsControl
    readonly property alias editor: editorControl
    readonly property alias nameField: nameFieldControl
    readonly property alias dropConfirmation: dropConfirmationControl
    readonly property alias trashConfirmation: trashConfirmationControl
    readonly property alias dragProxy: dragProxyControl
    readonly property alias cancelDrop: cancelDropControl; readonly property alias cancelTrash: cancelTrashControl
    anchors {top:parent.top;right:parent.right;bottom:parent.bottom;topMargin:Theme.barHeight+16;left:parent.left;
        leftMargin:Theme.preferences.dockPosition==="left"?(Theme.preferences.dockSize || 48)+100:16;
        rightMargin:Theme.preferences.dockPosition==="right"?Math.min(parent.width-110,
            (Theme.preferences.dockSize || 48)+100):16;bottomMargin:110}
    focus:stage.desktop.keyboardActive

    function cancelInteractions() {
        if (desktop.nativeDragActive) dragProxy.Drag.cancel();
        else desktop.cancelDrag();
        dropConfirmation.close(); actions.close();
        editor.close(); trashConfirmation.close();
        desktop.pendingTrash = [];
        desktop.leaveKeyboard();
    }
    function edit(key) {
        switch (key) {
        case Qt.Key_A:
            desktop.selectedPaths = desktop.service.rows.map(row => row.path);
            if (desktop.selectedPaths.length) desktop.currentPath = desktop.selectedPaths[0];
            break;
        case Qt.Key_C: desktop.service.stage(desktop.selectedPaths, "copy"); break;
        case Qt.Key_X: desktop.service.stage(desktop.selectedPaths, "move"); break;
        case Qt.Key_V: desktop.service.paste(); break;
        case Qt.Key_Z: desktop.service.undo(); break;
        case Qt.Key_Backspace: desktop.askTrash(); break;
        default: return false;
        }
        return true;
    }
    function activate(key, modifiers) {
        switch (key) {
        case Qt.Key_Delete: desktop.askTrash(); break;
        case Qt.Key_F2: desktop.beginRename(); break;
        case Qt.Key_Return: case Qt.Key_Enter:
            if (!desktop.activateStack()) desktop.openCurrent();
            break;
        case Qt.Key_Space:
            if (desktop.activateStack()) return true;
            if (!desktop.current) return false;
            desktop.shell.openQuickLook(desktop.current.path, desktop);
            break;
        case Qt.Key_F10:
            if (!(modifiers & Qt.ShiftModifier)) return false;
            desktop.context();
            break;
        case Qt.Key_Menu: desktop.context(); break;
        default: return false;
        }
        return true;
    }
    Keys.onPressed: event => {
        if (InputOwnership.textOwns(event, desktop.Window.window)) {
            event.accepted = false;
            return;
        }
        if (event.key === Qt.Key_Escape) {
            cancelInteractions();
            event.accepted = true;
            return;
        }
        const primary = event.modifiers & (Qt.ControlModifier | Qt.MetaModifier);
        const directions = ({[Qt.Key_Left]:"left", [Qt.Key_Right]:"right", [Qt.Key_Up]:"up", [Qt.Key_Down]:"down"});
        if (directions[event.key]) {
            desktop.navigateVisible(directions[event.key], event.modifiers);
            event.accepted = true;
            return;
        }
        event.accepted = (primary && edit(event.key)) || activate(event.key, event.modifiers);
    }
    Item {id:dragProxyControl
        Drag.active:stage.desktop.nativeDragActive
        Drag.dragType:Drag.Automatic
        Drag.source:dragProxyControl
        Drag.supportedActions:Qt.CopyAction
        Drag.proposedAction:Qt.CopyAction
        Drag.mimeData:({"text/uri-list":stage.desktop.nativeUris,"application/x-lumen-desktop-arrangement":
                    stage.desktop.nativeToken})
        Drag.onDragFinished:dropAction=>stage.desktop.endNativeDrag()
    }
    Item {
        id:grid;anchors.fill:parent
        DropArea {anchors.fill:parent
            id:backgroundDropControl
            objectName:"desktopBackgroundDrop"
            onEntered:drag=>{drag.accepted=(stage.desktop.nativeDragActive &&
                        drag.formats.includes("application/x-lumen-desktop-arrangement")) ||
                    (!stage.desktop.nativeDragActive && drag.hasUrls && (drag.supportedActions & Qt.CopyAction));}
            onDropped:drop=>{if(stage.desktop.nativeDragActive && drop.getDataAsString(
                    "application/x-lumen-desktop-arrangement")===stage.desktop.nativeToken &&
                    stage.desktop.receiveInternalDrop(drop.x,drop.y))drop.accept(Qt.CopyAction);
                else if(!stage.desktop.nativeDragActive && drop.hasUrls && (drop.supportedActions & Qt.CopyAction) &&
                    stage.desktop.proposeCopy(drop.urls.map(url=>url.toString()),
                    stage.desktop.directory))drop.accept(Qt.CopyAction);}
        }
        Repeater {model:stage.desktop.displayItems
            DesktopFileTile { surface: stage }
        }
    }
    PanelLabel {anchors.bottom:parent.bottom;width:parent.width;wrapMode:Text.Wrap;
        text:stage.desktop.error || stage.layoutState.error || stage.desktop.service.error ||
            stage.desktop.service.warning || (stage.desktop.overflowCount?stage.desktop.overflowCount+
                " desktop items do not fit. Open Desktop in Files to access every item.":"");textFormat:Text.PlainText;
        color:"white";style:Text.Outline;styleColor:"black";visible:!!text}
    Popup {id:actionsControl;width:Math.min(240,stage.width);height:Math.min(460,stage.height);
        x:Math.max(0,stage.width-width);y:0;modal:true;focus:true;padding:8
        background:Rectangle {radius:10;color:Theme.colors.background;border.color:Theme.outline}
        contentItem:Column {spacing:2
            ControlRow {width:parent.width;text:"Open";enabled:!!stage.desktop.current;
                onClicked:{actions.close();stage.desktop.openCurrent();}}
            ControlRow {width:parent.width;text:"Open Desktop in Files";
                onClicked:{actions.close();stage.desktop.shell.openFiles(stage.desktop.directory);
                    stage.desktop.leaveKeyboard();}}
            ControlRow {width:parent.width;text:"New Folder…";enabled:stage.desktop.service.writable;
                onClicked:{actions.close();stage.desktop.beginFolder();}}
            ControlRow {width:parent.width;text:"Rename…";enabled:stage.desktop.selectedPaths.length===1;
                onClicked:{actions.close();stage.desktop.beginRename();}}
            ControlRow {width:parent.width;text:"Get Info";enabled:!!stage.desktop.current;
                onClicked:{actions.close();stage.desktop.service.send("info",{path:stage.desktop.current.path});}}
            ControlRow {width:parent.width;text:"Copy";enabled:stage.desktop.selectedPaths.length>0;
                onClicked:{actions.close();stage.desktop.service.stage(stage.desktop.selectedPaths,"copy");}}
            ControlRow {width:parent.width;text:"Move to Trash…";enabled:stage.desktop.selectedPaths.length>0;
                onClicked:{actions.close();stage.desktop.askTrash();}}
            ControlRow {width:parent.width;text:"Reset Icon Arrangement";
                onClicked:{actions.close();stage.layoutState.request("reset");}}
            ControlRow {width:parent.width;text:"No Stacks";onClicked:{actions.close();stage.desktop.grouping("none");}}
            ControlRow {width:parent.width;text:"Group by Kind";onClicked:{actions.close();
                    stage.desktop.grouping("kind");}}
            ControlRow {width:parent.width;text:"Group by Modification Date";
                onClicked:{actions.close();stage.desktop.grouping("modified");}}
            ControlRow {width:parent.width;text:"Group by Tags";onClicked:{actions.close();
                    stage.desktop.grouping("tags");}}
            ControlRow {width:parent.width;text:"Refresh";onClicked:{actions.close();stage.desktop.service.refresh();}}
        }
    }
    Popup {id:dropConfirmationControl;width:Math.min(360,stage.width);
        height:Math.min(dropBody.implicitHeight+28,stage.height);x:stage.width-width;
        y:Math.max(0,(stage.height-height)/2);modal:true;focus:true;padding:14
        onClosed:{stage.desktop.pendingDropPaths=[];stage.desktop.pendingDropDestination="";}
        background:Rectangle {radius:12;color:Theme.colors.background;border.color:Theme.outline}
        contentItem:Column {id:dropBody;spacing:12
            PanelLabel {text:"Copy Dropped Files?";font.weight:Font.DemiBold}
            PanelLabel {width:parent.width;wrapMode:Text.Wrap;
                text:stage.desktop.pendingDropPaths.length+" item(s) to "+stage.desktop.pendingDropDestination;
                maximumLineCount:3;elide:Text.ElideMiddle;textFormat:Text.PlainText}
            PanelLabel {width:parent.width;wrapMode:Text.Wrap;
                text:"Existing names will be skipped. Originals will remain in place.";textFormat:Text.PlainText}
            DialogButton {id:cancelDropControl;width:parent.width;text:"Cancel";defaultAction:true;
                onClicked:dropConfirmation.close()}
            DialogButton {width:parent.width;text:"Copy Files";primary:true;onClicked:stage.desktop.confirmDrop()}
        }
    }
    Popup {id:trashConfirmationControl;width:Math.min(330,stage.width);
        height:Math.min(trashBody.implicitHeight+28,stage.height);x:stage.width-width;
        y:Math.max(0,(stage.height-height)/2);modal:true;focus:true;padding:14
        onClosed:stage.desktop.pendingTrash=[]
        background:Rectangle {radius:12;color:Theme.colors.background;border.color:Theme.outline}
        contentItem:Column {id:trashBody;spacing:12
            PanelLabel {text:"Move to Trash?";font.weight:Font.DemiBold}
            PanelLabel {width:parent.width;wrapMode:Text.Wrap;
                text:stage.desktop.pendingTrash.length+
                    " selected item(s) will be moved to Trash. You can put them back from Files.";
                textFormat:Text.PlainText}
            DialogButton {id:cancelTrashControl;width:parent.width;text:"Cancel";defaultAction:true;
                onClicked:trashConfirmation.close()}
            DialogButton {width:parent.width;text:"Move to Trash";destructive:true;
                onClicked:stage.desktop.confirmTrash()}
        }
    }
    Popup {id:editorControl;property string mode:"mkdir";width:Math.min(330,stage.width);height:170;x:stage.width-width;
        y:Math.max(0,(stage.height-height)/2);modal:true;focus:true;padding:14
        background:Rectangle {radius:12;color:Theme.colors.background;border.color:Theme.outline}
        contentItem:Column {spacing:12
            PanelLabel {text:editor.mode==="rename"?"Rename":"New Folder";font.weight:Font.DemiBold}
            DesktopTextField {id:nameFieldControl;width:parent.width;Accessible.name:"Name";color:Theme.colors.text;
                selectByMouse:true;background:Rectangle {radius:6;color:Theme.colors.field;
                    border.color:Theme.colors.accent}onAccepted:if(text)stage.desktop.submitName()}
            Row {width:parent.width;spacing:8
                DialogButton {width:(parent.width-8)/2;text:"Cancel";onClicked:editor.close()}
                DialogButton {width:(parent.width-8)/2;text:editor.mode==="rename"?"Rename":"Create";
                    enabled:!!nameField.text;primary:true;onClicked:stage.desktop.submitName()}
            }
        }
    }
}
