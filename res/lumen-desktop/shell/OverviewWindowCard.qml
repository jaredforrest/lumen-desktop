import QtQuick
import QtQuick.Controls

AbstractButton {
    required property var overview
    required property var dragSession
    required property real titleHeight
    required property real cardWidth
    id:windowCard
    required property var modelData;required property int index
    width:cardWidth;height:overview.cardHeight;enabled:!overview.busy
    Accessible.name:modelData.title+" · "+modelData.app+" · "+(modelData.projectionScopeUnavailable?
            "Desktop placement unavailable":modelData.allDesktops?"All desktops · current "+
            modelData.effectiveWorkspaceLabel+" · origin "+modelData.workspaceLabel:"workspace "+
            modelData.workspaceLabel);Accessible.selected:index===overview.selected
    onClicked:{overview.draggedId=0;overview.selected=index;overview.activate();}
    background:Rectangle {radius:12;color:Theme.colors.surface;border.width:parent.index===overview.selected?2:1;
        border.color:parent.index===overview.selected?Theme.colors.accent:Theme.hairline}
    contentItem:Item {
        DesktopWindowCardDrag {
            objectName:"desktop-window-card-drag-"+windowCard.modelData.id
            width:parent.width;height:Math.max(0,Math.min(groupDragHandle.y,desktopDragHandle.y)-4)
            controller:dragSession
            sourceFactory:()=>overview.captureDesktopWindow(windowCard.modelData)
            onPressCaptured:{overview.draggedId=0;overview.selected=windowCard.index;
                windowCard.forceActiveFocus(Qt.MouseFocusReason);}
            onClicked:windowCard.clicked()
        }
        SystemGlyph {x:12;y:15;width:24;height:24;name:"screen";ink:Theme.colors.accent}
        PanelLabel {id:cardTitle;objectName:"overview-card-title";x:46;y:13;width:parent.width-58;
            height:Math.max(38,Math.ceil(titleHeight*2)+8);text:modelData.title;textFormat:Text.PlainText;
            wrapMode:Text.Wrap;maximumLineCount:2;font.weight:Font.DemiBold;font.pixelSize:Theme.textRole("label")}
        GroupDragHandle {id:groupDragHandle;sourceLabel:windowCard.modelData.title;
            objectName:"group-drag-"+windowCard.modelData.id;x:parent.width-88;y:parent.height-height-2;
            controller:overview.shell.groupMembershipDrag;
            sourceFactory:()=>overview.captureGroupWindow(windowCard.modelData);
            enabled:!!overview.captureGroupWindow(windowCard.modelData)}
        GroupDragHandle {id:desktopDragHandle;text:"Desktop…";Accessible.name:"Move "+sourceLabel+" to desktop";
            Accessible.description:windowCard.modelData.transferUnavailable ||
                "Drag to a desktop in the strip, or activate then select the destination desktop";
            intentMimeType:"application/x-lumen-desktop-window-intent";sourceLabel:windowCard.modelData.title;
            objectName:"desktop-window-drag-"+windowCard.modelData.id;x:parent.width-184;y:parent.height-height-2;
            controller:dragSession;sourceFactory:()=>overview.captureDesktopWindow(windowCard.modelData);
            enabled:!!overview.captureDesktopWindow(windowCard.modelData) && !dragSession.busy}
        PanelLabel {id:cardDesktop;objectName:"overview-card-desktop";x:12;y:cardTitle.y+cardTitle.height+10;
            width:parent.width-24;text:modelData.projectionScopeUnavailable?"Desktop placement unavailable":
                modelData.workspace==="__i3_scratch"?"Minimised":modelData.allDesktops?"All desktops · "+
                modelData.effectiveWorkspaceLabel:modelData.workspaceLabel || "Desktop "+modelData.workspace;
            textFormat:Text.PlainText;color:Theme.colors.muted;font.pixelSize:Theme.textRole("metadata")}
    }
}
