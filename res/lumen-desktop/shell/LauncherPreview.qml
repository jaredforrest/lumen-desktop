import QtQuick
import QtQuick.Controls
import QtQuick.Window
import Quickshell

Item {
    required property var launcher
    id:previewPane;visible:launcher.previewOpen;anchors.right:parent.right;width:launcher.splitPreview?300:parent.width;
    height:parent.height
    Rectangle {visible:launcher.splitPreview;width:1;height:parent.height;color:Theme.hairline}
    FocusFlickable {
        anchors.fill:parent;clip:true;contentWidth:width;contentHeight:previewColumn.height+16
        activeFocusOnTab:true
        Accessible.name:"Search result preview"
        Keys.onUpPressed:contentY=Math.max(0,contentY-Theme.textRole("body")*3)
        Keys.onDownPressed:contentY=Math.min(Math.max(0,contentHeight-height),contentY+Theme.textRole("body")*3)
        Keys.onPressed: event => {
            const bottom = Math.max(0, contentHeight - height);
            switch (event.key) {
            case Qt.Key_Home: contentY = 0; break;
            case Qt.Key_End: contentY = bottom; break;
            case Qt.Key_PageDown: contentY = Math.min(bottom, contentY + height); break;
            case Qt.Key_PageUp: contentY = Math.max(0, contentY - height); break;
            default: event.accepted = false; return;
            }
            event.accepted = true;
        }
        ScrollBar.vertical:DesktopScrollBar {}
    Column {id:previewColumn;x:18;y:8;width:parent.width-36;spacing:8
        PanelLabel {width:parent.width;text:launcher.current?launcher.current.title:"Select a result";
            textFormat:Text.PlainText;font.pixelSize:Theme.textSize(15);font.weight:Font.DemiBold}
        PanelLabel {width:parent.width;
            text:launcher.current && launcher.current.kind==="file"?launcher.metadata(launcher.current):
                launcher.current?launcher.current.subtitle:"";textFormat:Text.PlainText;
            font.pixelSize:Theme.textSize(10);color:Theme.colors.muted}
        PreviewResourceConsumer {manager:launcher.service.resourceRetirement;sourceObjects:[launcherPreviewImage]}
        Image {id:launcherPreviewImage;visible:launcher.current && launcher.current.kind==="file" &&
                launcher.service.preview.type==="image";width:parent.width;
            height:visible?Math.max(60,previewPane.height-120):0;source:visible?launcher.service.preview.uri || "":"";
            fillMode:Image.PreserveAspectFit;sourceSize.width:640;sourceSize.height:640;asynchronous:true;
            PanelLabel {anchors.centerIn:parent;visible:parent.status===Image.Error;text:"Image preview unavailable";
                font.pixelSize:Theme.textSize(11);color:Theme.colors.muted}}
        PanelLabel {
            id:previewText
            visible:!launcher.current || launcher.current.kind!=="file" || launcher.service.preview.type!=="image"
            width:parent.width;wrapMode:Text.WrapAnywhere;elide:Text.ElideNone;textFormat:Text.PlainText;
            font.pixelSize:Theme.textSize(12)
            text:!launcher.current?"":launcher.current.kind==="file"?(launcher.service.preview.text ||
                    (launcher.service.preview.type?"No preview available":"Loading preview…")):
                launcher.current.kind==="app"?"Open this application with Return.":launcher.current.subtitle
        }
        PanelLabel {width:parent.width;visible:!!launcher.service.preview.truncated && launcher.current &&
                launcher.current.kind==="file";text:"Preview shortened";font.pixelSize:Theme.textSize(10);
            color:Theme.colors.muted}
        Row {spacing:8;visible:!!launcher.current
            Repeater {model:launcher.current && launcher.current.kind==="file"?["Open","Show Folder"]:["Open"]
                AbstractButton {
                    id:previewAction
                    required property string modelData
                    property string pressedKey:""
                    property string focusKey:""
                    width:label.implicitWidth+20;height:Math.max(26,label.implicitHeight+12)
                    activeFocusOnTab:true
                    enabled:!launcher.service.opening
                    Accessible.name:modelData
                    Accessible.onPressAction:if(enabled && visible)launcher.activatePreviewKey(
                        launcher.resultKey(launcher.current),modelData==="Show Folder")
                    onActiveFocusChanged:if(activeFocus)focusKey=launcher.resultKey(launcher.current)
                    onPressed:pressedKey=launcher.resultKey(launcher.current)
                    onCanceled:pressedKey=""
                    onClicked:{const key=pressedKey;pressedKey="";
                        launcher.activatePreviewKey(key,modelData==="Show Folder");}
                    Keys.onReturnPressed:event=>{launcher.activatePreviewKey(focusKey,modelData==="Show Folder");
                        event.accepted=true;}
                    Keys.onSpacePressed:event=>{launcher.activatePreviewKey(focusKey,modelData==="Show Folder");
                        event.accepted=true;}
                    background:Rectangle {radius:6;color:Theme.colors.field;border.width:previewAction.activeFocus?2:0;
                        border.color:Theme.colors.accent}
                    contentItem:PanelLabel {id:label;text:previewAction.modelData;font.pixelSize:Theme.textSize(11);
                        horizontalAlignment:Text.AlignHCenter;verticalAlignment:Text.AlignVCenter}
                }
            }
        }
    }
    }
}
