import QtQuick
import QtQuick.Controls
import QtQuick.Window
import Quickshell

Item {
    required property var controller
    required property real statusHeight
    readonly property alias field: search
    readonly property alias viewport: sidebarScroll
    readonly property real headerBottom: pageHeader.y + pageHeader.height

    DesktopTextField {
        placeholderTextColor:Theme.colors.muted;selectionColor:Theme.colors.accent;
        selectedTextColor:Theme.colors.selectedText

        id:search;objectName:"settings-search";x:14;y:56;width:controller.sidebarWidth-28;
        height:Math.max(30,implicitHeight+8)
        placeholderText:"Search";color:Theme.colors.text;font.family:Theme.font;font.pixelSize:Theme.textSize(13)
        selectByMouse:true;Accessible.name:"Search settings"
        background:Rectangle {radius:7;color:Theme.colors.background;
            border.color:search.activeFocus?Theme.colors.accent:Theme.hairline}
        onTextChanged:controller.searchIndex=0
        onAccepted:controller.acceptSearch(controller.searchResults[controller.searchIndex])
        Keys.onDownPressed:event=>{if(InputOwnership.textOwns(event,search.Window.window))event.accepted=false;
            else controller.searchIndex=Math.min(controller.searchResults.length-1,controller.searchIndex+1);}
        Keys.onUpPressed:event=>{if(InputOwnership.textOwns(event,search.Window.window))event.accepted=false;
            else controller.searchIndex=Math.max(0,controller.searchIndex-1);}
    }
    ScrollView {
        id:sidebarScroll;objectName:"settings-navigation-viewport"
        ScrollBar.vertical:DesktopScrollBar {}
        x:12;y:search.y+search.height+15;width:controller.sidebarWidth-24;
        height:Math.max(1,parent.height-y-12-statusHeight);clip:true
        Column {
            width:controller.sidebarWidth-24;spacing:2
            Repeater {
                model:search.text.trim()?controller.searchResults:controller.pages
                AbstractButton {
                    required property var modelData
                    required property int index
                    property var pressedResult:null
                    property string pressedQuery:""
                    onPressed:{pressedResult=modelData;pressedQuery=search.text;}
                    onCanceled:pressedResult=null
                    width:parent.width;height:Math.max(34,Theme.sidebarIconSize+14,navigationLabel.implicitHeight+14)
                    objectName:search.text.trim()?"settings-result-"+(modelData.control || modelData.page):
                        "settings-navigation-"+modelData.name
                    Accessible.name:modelData.label || modelData.name
                    onClicked:{const captured=pressedResult || modelData;pressedResult=null;
                        if(pressedQuery.trim())controller.acceptSearch(captured,pressedQuery);
                        else if(!search.text.trim())controller.navigate(captured.name);}
                    background:Rectangle {radius:7;
                        color:(search.text.trim()?index===controller.searchIndex:
                                controller.page===parent.modelData.name)?controller.selectionFill:parent.hovered ||
                            parent.activeFocus?Theme.colors.hover:"transparent"}
                    contentItem:Item {
                        Rectangle {x:7;anchors.verticalCenter:parent.verticalCenter;width:Theme.sidebarIconSize+2;
                            height:width;radius:5;color:modelData.color || Theme.colors.accent;
                            SystemGlyph {anchors.centerIn:parent;name:modelData.icon || "gear";
                                width:Theme.sidebarIconSize-4;height:width;ink:"white"}}
                        PanelLabel {id:navigationLabel;x:Theme.sidebarIconSize+17;
                            anchors.verticalCenter:parent.verticalCenter;width:parent.width-x-5;
                            text:modelData.label || modelData.name;wrapMode:Text.Wrap;elide:Text.ElideNone;
                            color:(search.text.trim()?index===controller.searchIndex:controller.page===modelData.name)?
                                controller.selectionText:Theme.colors.text}
                    }
                }
            }
            PanelLabel {visible:search.text.trim() && controller.searchResults.length===0;text:"No matching settings";
                width:parent.width;wrapMode:Text.WordWrap;color:Theme.colors.muted}
        }
    }
    Row {
        id:pageHeader;x:controller.sidebarWidth+14;y:9;spacing:3;width:parent.width-x-12
        Repeater {
            model:[-1,1]
            AbstractButton {
                required property int modelData
                width:28;height:30;
                enabled:modelData<0?controller.historyIndex>0:controller.historyIndex<controller.history.length-1
                Accessible.name:modelData<0?"Back":"Forward"
                onClicked:controller.back(modelData)
                background:Rectangle {radius:7;color:parent.hovered?Theme.colors.hover:"transparent"}
                contentItem:SystemGlyph {name:parent.modelData<0?"chevron-left":"chevron-right";ink:Theme.colors.text;
                    opacity:parent.enabled?1:0.3}
            }
        }
        PanelLabel {width:parent.width-62;height:Math.max(30,implicitHeight);wrapMode:Text.Wrap;elide:Text.ElideNone;
            verticalAlignment:Text.AlignVCenter;text:controller.page;font.weight:Font.DemiBold;
            font.pixelSize:Theme.textSize(15)}
    }
}
