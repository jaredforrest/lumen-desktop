import QtQuick
import QtQuick.Controls
import QtQuick.Window
import Quickshell
import "FilesTabModel.js" as TabModel
Item {
    id:toolbar
    required property var hostWindow
    readonly property alias tabsItem:documentTabs
    ScrollView {id:favoritesScroll;x:12;y:66;width:toolbar.hostWindow.sidebarWidth-24;height:parent.height-y-14;
        clip:true;ScrollBar.vertical:DesktopScrollBar {}
      Column {width:favoritesScroll.availableWidth;spacing:3
        SidebarGroup {objectName:"files-sidebar-favourites";width:parent.width;title:"Favourites";
            collapsed:toolbar.hostWindow.groupCollapsed("favourites");
            onCollapseRequested:value=>toolbar.hostWindow.collapseSidebar("favourites",value)
          accessory:Component {AbstractButton {width:25;height:23;Accessible.name:"Add current folder to Sidebar";
                  enabled:toolbar.hostWindow.service.path!=="trash:" && !toolbar.hostWindow.sidebarFavorites.some(item=>
                      item.path===toolbar.hostWindow.service.path) && toolbar.hostWindow.sidebarFavorites.length<32;
                  onClicked:toolbar.hostWindow.addSidebar();contentItem:PanelLabel {text:"+";
                      horizontalAlignment:Text.AlignHCenter}background:Rectangle {radius:5;
                      color:parent.hovered?Theme.colors.hover:"transparent"}}}
        Repeater {
            model:toolbar.hostWindow.sidebarFavorites
            AbstractButton {
                required property var modelData
                required property int index
                width:parent.width;height:Math.max(32,Theme.sidebarIconSize+12);enabled:!toolbar.hostWindow.service.busy
                Accessible.name:modelData.name
                Keys.onPressed:event=>{
                    if(event.key===Qt.Key_Menu || (event.key===Qt.Key_F10 && (event.modifiers & Qt.ShiftModifier))){
                        toolbar.hostWindow.sidebarEditIndex=index;toolbar.parent.sidebarActionsItem.x=12;
                        toolbar.parent.sidebarActionsItem.y=Math.max(40,
                            Math.min(toolbar.hostWindow.height-toolbar.parent.sidebarActionsItem.height-12,
                            mapToItem(toolbar.parent,0,0).y));toolbar.parent.sidebarActionsItem.open();
                        event.accepted=true;}else event.accepted=false;}
                onClicked:toolbar.hostWindow.navigate(modelData.path)
                background:Rectangle {radius:6;
                    color:toolbar.hostWindow.service.path===parent.modelData.path?Theme.selection:parent.hovered ||
                        parent.activeFocus?Theme.colors.hover:"transparent"}
                contentItem:Item {
                    SystemGlyph {x:8;anchors.verticalCenter:parent.verticalCenter;width:Theme.sidebarIconSize;
                        height:width;name:modelData.path===Quickshell.env("HOME")?"home":"folder";
                        ink:Theme.colors.accent}
                    PanelLabel {x:Theme.sidebarIconSize+16;width:parent.width-x-2;
                        anchors.verticalCenter:parent.verticalCenter;text:modelData.name;textFormat:Text.PlainText;
                        elide:Text.ElideRight}
                    MouseArea {anchors.fill:parent;acceptedButtons:Qt.RightButton;
                        onClicked:event=>{toolbar.hostWindow.sidebarEditIndex=index;
                            toolbar.parent.sidebarActionsItem.x=12;
                            toolbar.parent.sidebarActionsItem.y=Math.max(40,
                                Math.min(toolbar.hostWindow.height-toolbar.parent.sidebarActionsItem.height-12,
                                mapToItem(toolbar.parent,0,0).y));toolbar.parent.sidebarActionsItem.open();}}
                }
            }
        }
        }
        Item {width:1;height:12}
        SidebarGroup {objectName:"files-sidebar-locations";width:parent.width;title:"Locations";
            collapsed:toolbar.hostWindow.groupCollapsed("locations");
            onCollapseRequested:value=>toolbar.hostWindow.collapseSidebar("locations",value)
        ControlRow {width:parent.width;text:"Network…";onClicked:toolbar.parent.networkPopupItem.open()}
        ControlRow {width:parent.width;text:"Computer";enabled:!toolbar.hostWindow.service.busy;
            onClicked:toolbar.hostWindow.navigate("/")}
        ControlRow {width:parent.width;text:"Trash";selected:toolbar.hostWindow.service.path==="trash:";
            onClicked:toolbar.hostWindow.navigate("trash:")}
        Repeater {model:toolbar.hostWindow.service.volumes
            Row {required property var modelData;width:parent.width
                ControlRow {width:parent.width-26;text:modelData.name;
                    onClicked:toolbar.hostWindow.navigate(modelData.path)}
                ControlRow {width:26;text:"⏏";enabled:modelData.eject;Accessible.name:"Eject "+modelData.name;
                    onClicked:toolbar.hostWindow.service.act("eject",{path:modelData.path})}
            }
        }
        }
      }
    }
    SidebarResizeHandle {id:sidebarResize;objectName:"files-sidebar-resize";x:toolbar.hostWindow.sidebarWidth-4;y:57;
        height:parent.height-y;value:toolbar.hostWindow.sidebarWidth;maximum:toolbar.hostWindow.sidebarMaximum
        onPreviewRequested:value=>toolbar.hostWindow.sidebarDragWidth=value
        onCommitted:value=>{toolbar.hostWindow.service.sidebarWidth=value;toolbar.hostWindow.sidebarDragWidth=-1;}
        onCancelled:toolbar.hostWindow.sidebarDragWidth=-1
    }
    Row {
        x:toolbar.hostWindow.sidebarWidth+10;y:13;spacing:3
        Repeater {
            model:[{icon:"chevron-left",label:"Back",action:"back"},{icon:"chevron-right",label:"Forward",
                    action:"forward"}]
            AbstractButton {
                 id:historyButton;hoverEnabled:true;required property var modelData;width:27;height:30
                enabled:!toolbar.hostWindow.service.busy && (modelData.action==="back"?
                        toolbar.hostWindow.service.historyIndex>0:
                        toolbar.hostWindow.service.historyIndex<toolbar.hostWindow.service.history.length-1)
                Accessible.name:modelData.label
                onClicked:toolbar.hostWindow.service.back(modelData.action==="back"?-1:1)
                background:Rectangle {radius:6;
                    color:parent.hovered || parent.activeFocus?Theme.colors.hover:"transparent"}
                contentItem:Item {SystemGlyph {anchors.centerIn:parent;width:17;height:17;name:modelData.icon;
                        opacity:parent.parent.enabled?1:0.3}}
            }
        }
    }
    PanelLabel {x:toolbar.hostWindow.sidebarWidth+73;y:14;width:Math.max(0,parent.width-x-195);height:29;
        verticalAlignment:Text.AlignVCenter;
        text:toolbar.hostWindow.service.path==="trash:"?"Trash":toolbar.hostWindow.service.path.split("/").filter(
            Boolean).pop() || "Computer";textFormat:Text.PlainText;font.pixelSize:Theme.textRole("subheading");
        font.weight:Font.DemiBold}
    Row {
        anchors.right:parent.right;anchors.rightMargin:14;y:13;spacing:4
        DesktopComboBox {width:112+(Theme.textRole("body")-13)*5;height:Math.max(30,Theme.textRole("body")+14);
            model:["Icons","List","Columns","Gallery"];
            currentIndex:["grid","list","columns","gallery"].indexOf(toolbar.hostWindow.service.viewMode);
            Accessible.name:"Files view";onActivated:index=>toolbar.hostWindow.service.viewMode=["grid","list",
                "columns","gallery"][index]}
        Repeater {
            model:[{icon:"info",label:"Preview",action:"preview"},{icon:"more",label:"File actions",action:"menu"}]
            AbstractButton {
                 id:actionButton;hoverEnabled:true;required property var modelData;width:30;height:30
                Accessible.name:modelData.label
                Accessible.description:modelData.action==="preview" && !toolbar.hostWindow.previewLimits.enabled?
                    "Widen this window to show the preview pane":""
                OwnedToolTip {target:actionButton;
                    suppressed:actionButton.modelData.action!=="preview" || toolbar.hostWindow.previewLimits.enabled;
                    text:"Widen this window to show the preview pane"}
                onClicked:{if(modelData.action==="grid")toolbar.hostWindow.service.viewMode="grid";
                    else if(modelData.action==="list")toolbar.hostWindow.service.viewMode="list";
                    else if(modelData.action==="preview")toolbar.hostWindow.previewOpen=!toolbar.hostWindow.previewOpen;
                    else toolbar.hostWindow.openActionsAt(toolbar.hostWindow.width-230,48);}
                background:Rectangle {radius:7;
                    color:parent.hovered || parent.activeFocus || (parent.modelData.action==="list" &&
                            toolbar.hostWindow.listMode) || (parent.modelData.action==="grid" &&
                            !toolbar.hostWindow.listMode) || (parent.modelData.action==="preview" &&
                            toolbar.hostWindow.previewOpen)?Theme.selection:"transparent"}
                contentItem:Item {SystemGlyph {anchors.centerIn:parent;width:17;height:17;name:modelData.icon}}
            }
        }
    }
    DocumentTabs {id:documentTabs;objectName:"files-tabs";x:toolbar.hostWindow.sidebarWidth+10;y:58;
        width:parent.width-x-10;height:toolbar.hostWindow.tabHeight;visible:toolbar.hostWindow.tabs.length>1;
        tabs:toolbar.hostWindow.tabs;activeId:toolbar.hostWindow.activeTabId
        onSelectRequested:id=>toolbar.hostWindow.switchTab(TabModel.indexOf(toolbar.hostWindow.tabs,id))
        onCloseRequested:id=>toolbar.hostWindow.closeTabId(id)
        onMoveRequested:(id,target)=>toolbar.hostWindow.reorderTab(id,target)
        onNewRequested:toolbar.hostWindow.newTab()
    }
}
