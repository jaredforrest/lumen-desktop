import QtQuick
import QtQuick.Controls
import QtQuick.Window
import QtQuick.Effects
import Quickshell
import "FilesShortcuts.js" as Shortcuts
Item {
    required property var hostWindow
    required property var mask
    readonly property alias views:files
    readonly property alias header:toolbar
    readonly property alias dialogs:popups
    readonly property alias sidebarActionsItem: sidebarActions
    readonly property alias filterItem: filter
    readonly property alias filterDelayItem: filterDelay
    readonly property alias networkPopupItem: networkPopup
    readonly property alias editorItem: editor
    readonly property alias entryItem: editor.entryItem
    readonly property alias batchRenameItem: batchRename
    readonly property alias cancelEditorItem: editor.cancelItem
    layer.enabled:!Theme.nativeWindowFrame && GraphicsInfo.api !== GraphicsInfo.Software
    layer.effect:MultiEffect {maskEnabled:true;maskSource:content.mask}
    id:content;objectName:"files-keyboard-content";anchors.fill:parent;focus:true

    function toggleFullscreen(win) {
        if (win.visibility===Window.FullScreen) win.showNormal();
        else win.showFullScreen();
    }
    Keys.onPressed:event=>{
        if(InputOwnership.textOwns(event,content.Window.window)){event.accepted=false;return;}
        event.accepted=Shortcuts.handle(event,content.hostWindow,content);
    }
    Rectangle {x:content.hostWindow.sidebarWidth;width:parent.width-x;height:parent.height;color:Theme.content}
    Rectangle {width:content.hostWindow.sidebarWidth;height:parent.height;color:Theme.sidebarMaterial}
    Rectangle {x:content.hostWindow.sidebarWidth;width:parent.width-x;height:57;color:Theme.colors.background}
    MouseArea {x:0;y:0;width:parent.width;height:48;
        onPressed:if(content.Window.window)content.Window.window.startSystemMove()}
    WindowControls {
        windowName:"Files"
        windowActive:content.Window.window ? content.Window.window.active : false
        onTriggered: index => {
            const win=content.Window.window;
            if(index===0)content.hostWindow.visible=false;
            else if(win && index===1){
                if(Quickshell.env("SWAYSOCK")){content.hostWindow.minimized=true;Quickshell.execDetached(["swaymsg",
                        '[con_id='+content.hostWindow.swayContainer+'] move scratchpad']);}
                else win.showMinimized();
            }
            else if(win) content.toggleFullscreen(win);
        }
    }
    FilesToolbar {id:toolbar;hostWindow:content.hostWindow;anchors.fill:parent}
    Item {id:dragGhost;width:1;height:1
        Drag.active:content.hostWindow.dragging
        Drag.dragType:Drag.Automatic
        Drag.supportedActions:Qt.CopyAction
        Drag.mimeData:({"text/uri-list":content.hostWindow.dragUris.join("\r\n")})
        Drag.onDragFinished:Qt.callLater(()=>content.hostWindow.dragging=false)
    }
    FilesDropArea {id:fileDrop;x:files.x;y:files.y;width:files.width;height:files.height;z:100;
        enabled:content.hostWindow.service.writable
        currentFolder:content.hostWindow.service.path
        onOpenFolder:path=>content.hostWindow.navigate(path)
        onFilesDropped:(urls,destination)=>content.hostWindow.service.drop(urls,destination)
    }
    Row {x:content.hostWindow.sidebarWidth+14;y:parent.height-98;visible:!!content.hostWindow.service.currentJob;
        width:parent.width-x-14;height:36;spacing:8
        PanelLabel {width:parent.width-78;anchors.verticalCenter:parent.verticalCenter;
            font.pixelSize:Theme.textRole("metadata");textFormat:Text.PlainText
            text:content.hostWindow.service.currentJob?
                content.hostWindow.service.currentJob.operation+" · "+
                content.hostWindow.service.currentJob.completed+"/"+content.hostWindow.service.currentJob.total+" · "+
                content.hostWindow.service.currentJob.state+(
                content.hostWindow.service.working?" · "+(
                    content.hostWindow.service.currentJob.bytes/1048576).toFixed(1)+" MB":""):""
            Accessible.name:text
        }
        DialogButton {width:70;height:26;visible:content.hostWindow.service.working;text:"Cancel";
            onClicked:content.hostWindow.service.cancelJob()}
    }
    Popup {id:sidebarActions;width:175;height:124;modal:true;focus:true;padding:6
        background:Rectangle {radius:8;color:Theme.colors.background;border.color:Theme.outline}
        contentItem:Column {spacing:2
            ControlRow {width:parent.width;text:"Move Up";enabled:content.hostWindow.sidebarEditIndex>0;
                onClicked:content.hostWindow.editSidebar("up")}
            ControlRow {width:parent.width;text:"Move Down";enabled:content.hostWindow.sidebarEditIndex>=0 &&
                    content.hostWindow.sidebarEditIndex<content.hostWindow.sidebarFavorites.length-1;
                onClicked:content.hostWindow.editSidebar("down")}
            ControlRow {width:parent.width;text:"Remove from Sidebar";
                onClicked:content.hostWindow.editSidebar("remove")}
        }
    }
    DesktopTextField {
        placeholderTextColor:Theme.colors.muted;selectionColor:Theme.colors.accent;
        selectedTextColor:Theme.colors.selectedText

        id:filter;objectName:"files-filter";x:content.hostWindow.sidebarWidth+14;y:66+content.hostWindow.tabHeight;
        width:parent.width-x-14;height:30
        placeholderText:"Filter folder or tag:red";font.family:Theme.font;font.pixelSize:Theme.textRole("label");
        color:Theme.colors.text;selectByMouse:true
        Accessible.name:"Filter this folder"
        background:Rectangle {radius:7;color:Theme.colors.background;
            border.color:filter.activeFocus?Theme.colors.accent:Theme.hairline}
        onTextEdited:{content.hostWindow.service.query=text;filterDelay.restart();}
        Keys.onDownPressed:event=>{if(InputOwnership.textOwns(event,content.Window.window))event.accepted=false;
            else {content.forceActiveFocus();content.hostWindow.step(1);}}
        onAccepted:{content.hostWindow.service.query=text;content.hostWindow.service.refresh();
            content.forceActiveFocus();}
    }
    Timer {id:filterDelay;interval:220;onTriggered:content.hostWindow.service.refresh()}
    PanelLabel {
        id:message;x:content.hostWindow.sidebarWidth+14;y:103+content.hostWindow.tabHeight;width:parent.width-x-14;
        height:visible?Math.max(48,Math.ceil(messageMetrics.height)*3):0
        visible:content.hostWindow.service.error!=="" || (content.hostWindow.service.visibleWarning ||
                content.hostWindow.service.warning)!=="" || content.hostWindow.previewMessage!==""
        text:content.hostWindow.service.error || (content.hostWindow.service.visibleWarning ||
                content.hostWindow.service.warning) || content.hostWindow.previewMessage;
        wrapMode:Text.WrapAnywhere;textFormat:Text.PlainText;font.pixelSize:Theme.textRole("label");
        color:Theme.colors.muted;elide:Text.ElideRight;maximumLineCount:3
        MouseArea {anchors.fill:parent;enabled:content.hostWindow.service.error!=="" || (
                content.hostWindow.service.visibleWarning || content.hostWindow.service.warning)!=="";
            onClicked:errorDetails.open()}
        FontMetrics {id:messageMetrics;font.family:Theme.font;font.pixelSize:Theme.textRole("label")}
        Accessible.name:(content.hostWindow.service.error || (content.hostWindow.service.visibleWarning ||
                    content.hostWindow.service.warning)?"Operation details: ":"")+text
        Accessible.onPressAction:if(content.hostWindow.service.error || (content.hostWindow.service.visibleWarning ||
                    content.hostWindow.service.warning))errorDetails.open()
    }
    FilesErrorDetails {id:errorDetails; hostWindow:content.hostWindow}
    FilesViews {
        id:files
        hostWindow:content.hostWindow
        notices:message
        dropTarget:fileDrop
        ghost:dragGhost
    }
    FilesPreviewPane {id:previewPane; hostWindow:content.hostWindow; views: files}
    SplitResizeHandle {objectName:"files-preview-resize";label:"Preview width";
        direction:-1;visible:content.hostWindow.previewVisible &&
            content.hostWindow.previewLimits.maximum>content.hostWindow.previewLimits.minimum;
        x:previewPane.x-4;y:previewPane.y;height:previewPane.height;value:content.hostWindow.previewWidth;
        minimum:content.hostWindow.previewLimits.minimum;maximum:content.hostWindow.previewLimits.maximum
        onPreviewRequested:value=>content.hostWindow.previewDragWidth=value
        onCommitted:value=>{content.hostWindow.service.previewWidth=value;content.hostWindow.previewDragWidth=-1;}
        onCancelled:content.hostWindow.previewDragWidth=-1
    }
    Flickable {
        id:pathbar;onContentWidthChanged:Qt.callLater(()=>contentX=Math.max(0,contentWidth-width));
        x:content.hostWindow.sidebarWidth+12;y:parent.height-57-(content.hostWindow.footerHeight-20);
        width:parent.width-x-12;height:25+(Theme.textRole("body")-13);contentWidth:crumbs.width;clip:true
        Row {
            id:crumbs;spacing:1
            Repeater {
                model:content.hostWindow.displayCrumbs()
                ControlRow {required property var modelData;text:modelData.name+"  ›";
                    height:25+(Theme.textRole("body")-13);contentItem:PanelLabel {text:parent.text;
                        verticalAlignment:Text.AlignVCenter;elide:Text.ElideRight}topPadding:3;bottomPadding:3;
                    width:Math.min(220,Math.max(40,labelMetrics.advanceWidth(modelData.name)+46));
                    enabled:!content.hostWindow.service.busy;onClicked:content.hostWindow.navigate(modelData.path)}
            }
        }
    }
    FontMetrics {id:labelMetrics;font.family:Theme.font;font.pixelSize:Theme.textRole("body")}
    PanelLabel {x:content.hostWindow.sidebarWidth+14;y:parent.height-content.hostWindow.footerHeight-8;
        width:parent.width-x-14;height:content.hostWindow.footerHeight;
        text:content.hostWindow.service.busy?"Loading…":content.hostWindow.selectedPaths.length?
            content.hostWindow.selectedPaths.length+" selected · "+content.hostWindow.service.rows.length+" items":
            content.hostWindow.service.stagedPath?(content.hostWindow.service.stagedAction==="move"?"Move":
            "Copy")+" ready · Navigate to a destination and Paste":content.hostWindow.service.rows.length+(
            content.hostWindow.service.rows.length===1?" item":" items")+(content.hostWindow.service.hidden?
            " · Hidden items shown":"");font.pixelSize:Theme.textRole("metadata");color:Theme.colors.muted}
    FilesDialogs {id:popups;hostWindow:content.hostWindow;anchors.fill:parent}
    FilesNetworkPopup {id:networkPopup; hostWindow:content.hostWindow}
    BatchRenameDialog {id:batchRename;service:content.hostWindow.service;
        ownerWidth:content.hostWindow.width;ownerHeight:content.hostWindow.height}
    FilesEditorPopup {id:editor; hostWindow:content.hostWindow}
}
