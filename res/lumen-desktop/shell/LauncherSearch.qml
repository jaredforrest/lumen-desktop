import QtQuick
import QtQuick.Controls
import QtQuick.Window
import Quickshell

Item {
    required property var launcher
    required property var clipboard
    readonly property alias field: search
    id:searchArea;width:parent.width;height:Math.max(66,search.implicitHeight+28)
    SystemGlyph {x:22;anchors.verticalCenter:parent.verticalCenter;name:"search";width:24;height:24;
        ink:Theme.colors.muted}
    TextInput {
        id:search;objectName:"launcher-query";x:60;anchors.verticalCenter:parent.verticalCenter;width:parent.width-84
        font.family:Theme.font;font.pixelSize:Theme.textSize(24);color:Theme.colors.text;
        selectionColor:Theme.colors.accent;clip:true
        onTextChanged:{launcher.selectedIndex=0;
            if(launcher.visible){if(launcher.provider==="Clipboard")clipboard.search(text);
                else if(launcher.providerEnabled("Files"))launcher.service.search(text);}}
        PanelLabel {visible:search.text.length===0;text:"Search";font.pixelSize:Theme.textSize(24);
            color:Theme.colors.muted}
        Keys.onPressed: event => {
            if (InputOwnership.textOwns(event, launcher.Window.window) || !(event.modifiers & Qt.ControlModifier)) {
                event.accepted = false;
                return;
            }
            event.accepted = true;
            switch (event.key) {
            case Qt.Key_1:
                if (launcher.providerEnabled("Applications")) {
                    launcher.provider = "Applications";
                    launcher.gridMode = true;
                }
                break;
            case Qt.Key_2: launcher.setProvider("Files"); break;
            case Qt.Key_3: launcher.setProvider("Actions"); break;
            case Qt.Key_4: launcher.setProvider("Clipboard"); break;
            case Qt.Key_Space: launcher.previewOpen = !launcher.previewOpen; break;
            case Qt.Key_Return: launcher.launch(launcher.selectedIndex, true); break;
            case Qt.Key_R: launcher.service.refresh(); break;
            case Qt.Key_Tab: launcher.cycleProvider(); break;
            default: event.accepted = false;
            }
        }
        Keys.onDownPressed:event=>{if(InputOwnership.textOwns(event,launcher.Window.window)){event.accepted=false;
                return;}if(event.modifiers & Qt.AltModifier)launcher.recallHistory(-1);
            else launcher.moveSelection(launcher.gridMode?5:1);event.accepted=true;}
        Keys.onUpPressed:event=>{if(InputOwnership.textOwns(event,launcher.Window.window)){event.accepted=false;return;}
            if(event.modifiers & Qt.AltModifier)launcher.recallHistory(1);
            else launcher.moveSelection(launcher.gridMode?-5:-1);event.accepted=true;}
        Keys.onReturnPressed:event=>{if(InputOwnership.textOwns(event,launcher.Window.window))event.accepted=false;
            else launcher.launch(launcher.selectedIndex,!!(event.modifiers & Qt.ControlModifier));}
        Keys.onEnterPressed:event=>{if(InputOwnership.textOwns(event,launcher.Window.window))event.accepted=false;
            else launcher.launch(launcher.selectedIndex,!!(event.modifiers & Qt.ControlModifier));}
        Keys.onEscapePressed:event=>{if(InputOwnership.textOwns(event,launcher.Window.window))event.accepted=false;
            else launcher.closeRequested();}
        Accessible.name:"Search applications, files, actions and clipboard history"
    }
}
