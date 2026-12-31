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
    readonly property alias entryItem: entry
    readonly property alias batchRenameItem: batchRename
    readonly property alias cancelEditorItem: cancelEditor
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
                if(Quickshell.env("SWAYSOCK")){content.hostWindow.minimized=true;Quickshell.execDetached(["swaymsg",'[con_id='+content.hostWindow.swayContainer+'] move scratchpad']);}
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
            text:content.hostWindow.service.currentJob?content.hostWindow.service.currentJob.operation+" · "+content.hostWindow.service.currentJob.completed+"/"+content.hostWindow.service.currentJob.total+" · "+content.hostWindow.service.currentJob.state+(content.hostWindow.service.working?" · "+(content.hostWindow.service.currentJob.bytes/1048576).toFixed(1)+" MB":""):""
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
            ControlRow {width:parent.width;text:"Move Down";enabled:content.hostWindow.sidebarEditIndex>=0 && content.hostWindow.sidebarEditIndex<content.hostWindow.sidebarFavorites.length-1;onClicked:content.hostWindow.editSidebar("down")}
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
        text:content.hostWindow.service.error || (content.hostWindow.service.visibleWarning || content.hostWindow.service.warning) || content.hostWindow.previewMessage;wrapMode:Text.WrapAnywhere;textFormat:Text.PlainText;font.pixelSize:Theme.textRole("label");color:Theme.colors.muted;elide:Text.ElideRight;maximumLineCount:3
        MouseArea {anchors.fill:parent;enabled:content.hostWindow.service.error!=="" || (content.hostWindow.service.visibleWarning || content.hostWindow.service.warning)!=="";onClicked:errorDetails.open()}
        FontMetrics {id:messageMetrics;font.family:Theme.font;font.pixelSize:Theme.textRole("label")}
        Accessible.name:(content.hostWindow.service.error || (content.hostWindow.service.visibleWarning ||
                    content.hostWindow.service.warning)?"Operation details: ":"")+text
        Accessible.onPressAction:if(content.hostWindow.service.error || (content.hostWindow.service.visibleWarning ||
                    content.hostWindow.service.warning))errorDetails.open()
    }
    Popup {id:errorDetails;modal:true;focus:true;width:Math.min(600,content.width-40);
        height:Math.min(400,content.height-40);anchors.centerIn:parent;padding:18
        background:Rectangle {radius:12;color:Theme.colors.background;border.color:Theme.outline}
        contentItem:Column {spacing:12
            PanelLabel {text:"Operation Details";font.weight:Font.DemiBold}
            ScrollView {width:parent.width;height:errorDetails.height-115
                TextArea {text:content.hostWindow.service.error || (content.hostWindow.service.visibleWarning || content.hostWindow.service.warning);readOnly:true;selectByMouse:true;wrapMode:TextEdit.Wrap;color:Theme.colors.text;font.family:Theme.font;background:Rectangle {color:"transparent"}}
            }
            DialogButton {width:100;text:"Done";onClicked:errorDetails.close()}
        }
    }
    FilesViews {
        id:files
        hostWindow:content.hostWindow
        notices:message
        dropTarget:fileDrop
        ghost:dragGhost
    }
    Item {
        id:previewPane;visible:content.hostWindow.previewVisible;x:files.x+files.width+8;y:files.y;
        width:parent.width-x-14;height:files.height
        Rectangle {width:1;height:parent.height;color:Theme.hairline}
        Column {
            x:12;width:parent.width-12;spacing:10
            PanelLabel {width:parent.width;text:content.hostWindow.current?content.hostWindow.current.name:"Select an item";textFormat:Text.PlainText;wrapMode:Text.WrapAnywhere;maximumLineCount:3;font.weight:Font.DemiBold}
            PanelLabel {width:parent.width;text:content.hostWindow.current?(content.hostWindow.current.directory?"Folder":content.hostWindow.sizeText(content.hostWindow.current)):"";color:Theme.colors.muted;font.pixelSize:Theme.textRole("metadata")}
            PreviewResourceConsumer {manager:content.hostWindow.service.previewResourceRetirement;
                sourceObjects:[sidebarPreviewImage]}
            Image {id:sidebarPreviewImage;visible:content.hostWindow.service.preview.type==="image";width:parent.width;height:visible?Math.max(80,previewPane.height-105):0;source:visible?content.hostWindow.service.preview.uri || "":"";sourceSize:Qt.size(800,800);fillMode:Image.PreserveAspectFit;asynchronous:true;PanelLabel {visible:parent.status===Image.Error;anchors.centerIn:parent;text:"Preview unavailable";color:Theme.colors.muted}}
            Flickable {
                visible:content.hostWindow.service.preview.type!=="image";width:parent.width;
                height:Math.max(40,previewPane.height-110);clip:true;contentHeight:previewText.height;contentWidth:width
                PanelLabel {id:previewText;width:parent.width;text:content.hostWindow.current?content.hostWindow.service.preview.text || content.hostWindow.service.preview.error || (content.hostWindow.service.previewBusy?"Loading preview…":"Preview unavailable"):"";textFormat:Text.PlainText;wrapMode:Text.WrapAnywhere;elide:Text.ElideNone;font.pixelSize:Theme.textRole("label")}
            }
            PanelLabel {visible:!!content.hostWindow.service.preview.truncated;text:"Preview shortened";font.pixelSize:Theme.textRole("caption");color:Theme.colors.muted}
        }
    }
    SplitResizeHandle {objectName:"files-preview-resize";label:"Preview width";direction:-1;visible:content.hostWindow.previewVisible && content.hostWindow.previewLimits.maximum>content.hostWindow.previewLimits.minimum;x:previewPane.x-4;y:previewPane.y;height:previewPane.height;value:content.hostWindow.previewWidth;minimum:content.hostWindow.previewLimits.minimum;maximum:content.hostWindow.previewLimits.maximum
        onPreviewRequested:value=>content.hostWindow.previewDragWidth=value
        onCommitted:value=>{content.hostWindow.service.previewWidth=value;content.hostWindow.previewDragWidth=-1;}
        onCancelled:content.hostWindow.previewDragWidth=-1
    }
    Flickable {
        id:pathbar;onContentWidthChanged:Qt.callLater(()=>contentX=Math.max(0,contentWidth-width));x:content.hostWindow.sidebarWidth+12;y:parent.height-57-(content.hostWindow.footerHeight-20);width:parent.width-x-12;height:25+(Theme.textRole("body")-13);contentWidth:crumbs.width;clip:true
        Row {
            id:crumbs;spacing:1
            Repeater {
                model:content.hostWindow.displayCrumbs()
                ControlRow {required property var modelData;text:modelData.name+"  ›";height:25+(Theme.textRole("body")-13);contentItem:PanelLabel {text:parent.text;verticalAlignment:Text.AlignVCenter;elide:Text.ElideRight}topPadding:3;bottomPadding:3;width:Math.min(220,Math.max(40,labelMetrics.advanceWidth(modelData.name)+46));enabled:!content.hostWindow.service.busy;onClicked:content.hostWindow.navigate(modelData.path)}
            }
        }
    }
    FontMetrics {id:labelMetrics;font.family:Theme.font;font.pixelSize:Theme.textRole("body")}
    PanelLabel {x:content.hostWindow.sidebarWidth+14;y:parent.height-content.hostWindow.footerHeight-8;width:parent.width-x-14;height:content.hostWindow.footerHeight;text:content.hostWindow.service.busy?"Loading…":content.hostWindow.selectedPaths.length?content.hostWindow.selectedPaths.length+" selected · "+content.hostWindow.service.rows.length+" items":content.hostWindow.service.stagedPath?(content.hostWindow.service.stagedAction==="move"?"Move":"Copy")+" ready · Navigate to a destination and Paste":content.hostWindow.service.rows.length+(content.hostWindow.service.rows.length===1?" item":" items")+(content.hostWindow.service.hidden?" · Hidden items shown":"");font.pixelSize:Theme.textRole("metadata");color:Theme.colors.muted}
    FilesDialogs {id:popups;hostWindow:content.hostWindow;anchors.fill:parent}
    Popup {
        id:networkPopup;modal:true;focus:true;width:Math.min(620,content.hostWindow.width-32);height:Math.min(760,content.hostWindow.height-32);x:(content.hostWindow.width-width)/2;y:16;padding:16
        background:Rectangle {radius:14;color:Theme.colors.background;border.color:Theme.outline}
        contentItem:Column {spacing:9
            ScrollView {id:networkScroll;width:parent.width;height:parent.height-42;clip:true;ScrollBar.vertical:DesktopScrollBar {}
                NetworkLocationsPane {width:networkScroll.availableWidth;service:content.hostWindow.locations;onOpenLocalFolder:path=>{networkPopup.close();content.hostWindow.navigate(path);}}
            }
            DialogButton {width:parent.width;height:32;text:"Done";onClicked:networkPopup.close()}
        }
    }
    BatchRenameDialog {id:batchRename;service:content.hostWindow.service;ownerWidth:content.hostWindow.width;ownerHeight:content.hostWindow.height}
    Popup {
        id:editor;property string action:"";property string target:"";property string label:""
        modal:true;focus:true;width:Math.min(430,content.hostWindow.width-40);x:(content.hostWindow.width-width)/2;y:Math.max(30,(content.hostWindow.height-height)/2);padding:20
        background:Rectangle {radius:14;color:Theme.colors.background;border.color:Theme.outline}
        contentItem:Column {
            spacing:14
            PanelLabel {width:parent.width;text:editor.action==="trash"?"Move to Trash?":editor.action==="rename"?"Rename":editor.action==="goto"?"Go to Folder":"New Folder";font.pixelSize:Theme.textRole("heading");font.weight:Font.DemiBold}
            PanelLabel {visible:editor.action==="trash";width:parent.width;text:editor.label+" will be moved to Trash.";textFormat:Text.PlainText;wrapMode:Text.WrapAnywhere}
            DesktopTextField {
        placeholderTextColor:Theme.colors.muted;selectionColor:Theme.colors.accent;selectedTextColor:Theme.colors.selectedText
id:entry;visible:editor.action!=="trash";width:parent.width;height:Math.max(34,Theme.textRole("body")+16);font.pixelSize:Theme.textRole("body");color:Theme.colors.text;font.family:Theme.font;selectByMouse:true;placeholderText:editor.action==="goto"?"Folder path":"Name";Accessible.name:placeholderText;background:Rectangle{radius:6;color:Theme.colors.field;border.color:Theme.colors.accent} onAccepted:if(text)content.hostWindow.submit()}
            Row {
                spacing:8
                DialogButton {id:cancelEditor;width:110;text:"Cancel";defaultAction:editor.action==="trash";onClicked:editor.close()}
                DialogButton {width:160;destructive:editor.action==="trash";primary:editor.action!=="trash";text:editor.action==="trash"?"Move to Trash":editor.action==="goto"?"Go":editor.action==="mkdir"?"Create":"Rename";enabled:editor.action==="trash" || entry.text.length>0;onClicked:content.hostWindow.submit()}
            }
        }
    }
}
