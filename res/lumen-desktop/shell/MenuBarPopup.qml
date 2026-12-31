import QtQuick
import QtQuick.Controls
import QtQuick.Window
import Quickshell
import Quickshell.Wayland

PanelWindow {
    id: dismiss
    required property var controller
    readonly property var bar: controller
    required property bool fadeRunning
    readonly property var shell: bar.shell
    readonly property var systemPanel: bar.systemPanel
    readonly property alias actions: handler
    BuiltinMenuActions { id: handler; bar: dismiss.bar; builtinItems: dismiss.rows; builtinScroll: dismiss.scroll }
    readonly property alias rows: builtinItems
    readonly property alias scroll: builtinScroll
    readonly property alias popupContentsItem: popupContents
    readonly property alias lazySystemPanelItem: lazySystemPanel
    readonly property alias systemViewportItem: systemViewport
    readonly property alias lazyLauncherItem: lazyLauncher
    readonly property alias lazyPreviewItem: lazyPreview
    readonly property alias builtinPanelItem: builtinPanel
        screen: bar.screen
        visible: bar.menu!=="" || fadeRunning || (shell.popupOwner!=="" &&
                !(shell.popupOwner==="exported" && bar.exported.output===bar.screen) && shell.popupOwner!=="dock:"+
                bar.outputName)
        anchors { top:true; bottom:true; left:true; right:true }
        exclusionMode: ExclusionMode.Ignore
        mask:Region {y:bar.special?0:Theme.barHeight;width:bar.menu!=="" || shell.popupOwner!==""?dismiss.width:0;
            height:dismiss.height-y}
        color: "transparent"
        WlrLayershell.namespace: "lumen-menu-popup"
        WlrLayershell.layer: WlrLayer.Overlay
        WlrLayershell.keyboardFocus: bar.menu!==""?WlrKeyboardFocus.Exclusive:WlrKeyboardFocus.None
        MouseArea { anchors.fill: parent; onClicked: shell.claimPopup("") }
        Item { id:popupContents;anchors.fill:parent;focus:true
            Keys.onEscapePressed:event=>{if(InputOwnership.textOwns(event,popupContents.Window.window))event.accepted=
                    false;else bar.menu="";}
            Keys.onDownPressed:event=>{if(!bar.special){actions.stepBuiltin(1);
                    event.accepted=true;}else event.accepted=false;}
            Keys.onUpPressed:event=>{if(!bar.special){actions.stepBuiltin(-1);
                    event.accepted=true;}else event.accepted=false;}
            Keys.onRightPressed:event=>{if(!bar.special){bar.switchHeading(1);
                    event.accepted=true;}else event.accepted=false;}
            Keys.onLeftPressed:event=>{if(!bar.special){bar.switchHeading(-1);
                    event.accepted=true;}else event.accepted=false;}
            Keys.onReturnPressed:event=>{if(!bar.special){actions.activateSelection();
                    event.accepted=true;}else event.accepted=false;}
            Keys.onSpacePressed:event=>{if(!bar.special){actions.activateSelection();
                    event.accepted=true;}else event.accepted=false;}
            Keys.onTabPressed:event=>{if(!bar.special){actions.stepBuiltin(1);
                    event.accepted=true;}else event.accepted=false;}
            Keys.onBacktabPressed:event=>{if(!bar.special){actions.stepBuiltin(-1);
                    event.accepted=true;}else event.accepted=false;}
            Keys.onPressed:event=>{if(!bar.special && (event.key===Qt.Key_Home || event.key===Qt.Key_End)){
                    actions.edgeBuiltin(event.key===Qt.Key_End);event.accepted=true;}else event.accepted=false;}
        FocusFlickable {
            id:systemViewport
            visible:["Internet","Wi-Fi","Bluetooth","VPN","Sound","Controls","Focus","Date","Calendar","Now Playing",
                "Capture"].includes(bar.systemMenu)
            // Keep the closing animation, but release its interactive area immediately.
            enabled:bar.menu!=="" && bar.menu===bar.systemMenu
            width:systemPanel?systemPanel.width:0;
            height:Math.min(systemPanel?systemPanel.height:0,Math.max(1,parent.height-Theme.barHeight-24))
            x:Math.max(8,parent.width-width-12);y:Theme.barHeight+10
            contentWidth:width;contentHeight:systemPanel?systemPanel.height:0;clip:true;
            boundsBehavior:Flickable.StopAtBounds
            ScrollBar.vertical:DesktopScrollBar {}
            opacity:bar.menu!=="" && bar.menu===bar.systemMenu?1:0
            transform:Translate {x:bar.systemMenu==="Date"?(1-systemViewport.opacity)*20:0}
            Behavior on opacity {NumberAnimation {duration:Theme.preferences.reduceMotion?0:140}}
        }
        // Keep unopened popup graphs out of compilation and construction at login.
        DeferredWindow {
            id:lazySystemPanel;source:Qt.resolvedUrl("SystemPanels.qml");visualParent:systemViewport.contentItem
            initialProperties:({kind:Qt.binding(()=>bar.systemMenu),shell:bar.shell,today:Qt.binding(()=>bar.clockDate),
                    maximumWidth:Qt.binding(()=>Math.max(1,dismiss.width-24))})
            onFailed:message=>bar.shell.reportApplicationError(message)
        }
        Connections {target:lazySystemPanel.item
            function onSettingsRequested(){bar.shell.openSettings(bar.menu==="Sound"?"Sound":bar.menu==="Date"?
                        "Notifications":"");}
            function onPanelRequested(name){bar.menu=name;}
        }
        DeferredWindow {
            id:lazyLauncher;source:Qt.resolvedUrl("AppLauncher.qml");visualParent:popupContents
            initialProperties:({shell:bar.shell,visible:Qt.binding(()=>bar.menu==="Launcher"),x:Qt.binding(()=>(popupContents.width-(lazyLauncher.item?lazyLauncher.item.width:0))/2),y:Qt.binding(()=>Math.max(Theme.barHeight+8,Math.min(popupContents.height*0.16,popupContents.height-(lazyLauncher.item?lazyLauncher.item.height:0)-92)))})
            onFailed:message=>bar.shell.reportApplicationError(message)
        }
        Connections {target:lazyLauncher.item;function onCloseRequested(){bar.menu="";}}
        DeferredWindow {
            id:lazyPreview;source:Qt.resolvedUrl("AppPreview.qml");visualParent:popupContents
            initialProperties:({visible:Qt.binding(()=>bar.menu==="Files"),kind:Qt.binding(()=>bar.menu==="Files"?bar.menu:""),x:Qt.binding(()=>(popupContents.width-(lazyPreview.item?lazyPreview.item.width:0))/2),y:Qt.binding(()=>(popupContents.height-(lazyPreview.item?lazyPreview.item.height:0))/2+(Theme.barHeight-92)/2)})
            onFailed:message=>bar.shell.reportApplicationError(message)
        }
        Connections {target:lazyPreview.item;function onCloseRequested(){bar.menu="";}}
        PanelSurface {
            id:builtinPanel
            Accessible.role:Accessible.PopupMenu
            Accessible.name:bar.menu
            visible:bar.menu!=="" && !bar.special
            x: Math.max(8,Math.min(bar.menuX,parent.width-width-8)); y: Theme.barHeight+1; width: Math.min(parent.width-16,Math.max(220,Math.min(Math.round(360*Theme.textScale),builtinItems.model.reduce((w,n)=>Math.max(w,plainMetrics.advanceWidth(n.label || "")+plainMetrics.advanceWidth(bar.shortcutHint(n))+74),0)))); height: Math.min(items.height+12,parent.height-Theme.barHeight-100)
            radius: Theme.menuRadius; color: Theme.colors.background; border.color: Theme.outline; border.width: 1
            FontMetrics {id:plainMetrics;font.family:Theme.font;font.pixelSize:Theme.textRole("body")}
            MouseArea { anchors.fill: parent }
            Flickable {
                id:builtinScroll;anchors.fill:parent;anchors.margins:6;contentWidth:width;contentHeight:items.height;
                clip:true;boundsBehavior:Flickable.StopAtBounds
            Column {
                id: items; width:parent.width; spacing:1
                Repeater {
                    id:builtinItems
                    onModelChanged:{bar.builtinResetting=true;bar.builtinIndex=-1;bar.builtinSelection=null;Qt.callLater(()=>{if(!bar || !popupContents)return;if(bar.menu && !bar.special)popupContents.forceActiveFocus();bar.builtinResetting=false;});}
                    model: {
                        if(bar.menu==="Overflow")return bar.overflowItems;
                        if(bar.filesFocused){const rows=shell.filesItems(bar.menu);if(rows)return rows;}
                        if (bar.menu.startsWith("Unassigned: ")) return [{
                                label:bar.menu.substring(12) + " is unassigned"},
                            {label:"Open Applications…",action:"apps"}];
                        if (bar.menu === "File") return [{label:"Open Application…",action:"apps"},
                            {label:"New Terminal",action:"terminal"}].concat(bar.menuWindow ?
                                [{label:"Close Window",action:"close"}] : []);
                        // These commands remain disabled until app-exported menus are integrated.
                        if (bar.menu === "Edit") return [{label:"Undo"},{label:"Redo"},{label:"Cut"},{label:"Copy"},
                            {label:"Paste"},{label:"Select All"}];
                        if (bar.menu === "View") return bar.menuWindow ?
                            [{label:bar.menuWindow.fullscreen ? "Exit Full Screen" : "Enter Full Screen",
                                action:"fullscreen"}] : [{label:"Enter Full Screen"}];
                        if (bar.menu === "Go") return [{label:"Applications…",action:"apps"},
                            {label:"Terminal",action:"terminal"}];
                        if (bar.menu === "Window") return (bar.menuWindow ? [{label:"Minimize",action:"minimize"},{label:"Fill / Restore",action:"fill"},{label:bar.menuWindow.fullscreen?"Exit Full Screen":"Enter Full Screen",action:"fullscreen"},{label:"",separator:true}] : []).concat(shell.windows.map(w=>({label:w.title || w.appId,win:w})));
                        if (bar.menu === "Application") return bar.menuWindow ? [{label:"Bring to Front",action:"focus"},{label:"Close Window",action:"close"},{label:"Close All Windows",action:"close-all",enabled:actions.windowGroup(bar.menuWindow).windows.length>0}] : [{label:"Show Applications",action:"apps"}];
                        if (bar.menu === "Sound") return [{label:shell.volume || "Audio unavailable"},
                            {label:"Mute / Unmute",action:"mute"},{label:"Volume Up",action:"up"},
                            {label:"Volume Down",action:"down"},{label:"Sound Settings…",action:"sound"}];
                        if (bar.menu === "Date") return [{label:Qt.formatDateTime(bar.clockDate,"dddd, d MMMM yyyy")},
                            {label:Qt.formatDateTime(bar.clockDate,"h:mm AP")}];
                        if (bar.menu === "Help") return [{label:"Search Desktop Help…",action:"help"},
                            {label:"Reference Board…",action:"reference"}];
                        return [{label:"About This Computer",action:"about"},{label:"System Settings…",action:"settings"},{label:"",separator:true},{label:"Applications…",action:"apps"},...(shell.nativeShowDesktop?[{label:"Show Desktop",action:"show-desktop"}]:[]),{label:"",separator:true},{label:"Sleep…",action:"session:suspend"},{label:"Restart…",action:"session:reboot"},{label:"Shut Down…",action:"session:poweroff"},{label:"",separator:true},{label:"Lock Screen",action:"lock"},{label:"Log Out…",action:"session:logout"}];
                    }
                    AbstractButton {
                        id:builtinRow
                        required property var modelData
                        required property int index
                        property var initialRow:null
                        property var pressedIntent:null
                        Component.onCompleted:initialRow=modelData
                        objectName:"builtin-menu-row-"+index
                        enabled:actions.builtinEnabled(modelData)
                        activeFocusOnTab:enabled
                        Accessible.role:modelData.separator?Accessible.Separator:Accessible.MenuItem
                        Accessible.name:modelData.label || ""
                        Accessible.selected:bar.builtinIndex===index
                        Accessible.onPressAction:trigger()
                        function trigger(){const intent=pressedIntent || actions.captureBuiltin(initialRow);
                            pressedIntent=null;if(intent)actions.activateBuiltin(intent.row,intent);}
                        onPressed:pressedIntent=actions.captureBuiltin(initialRow)
                        onCanceled:pressedIntent=null
                        onClicked:trigger()
                        onActiveFocusChanged:if(activeFocus && !bar.builtinResetting)actions.selectBuiltin(index)
                        onHoveredChanged:if(hovered && enabled){bar.builtinIndex=index;bar.builtinSelection=null;}
                        Keys.onPressed:event=>{
                            switch (event.key) {
                            case Qt.Key_Escape: bar.menu = ""; break;
                            case Qt.Key_Down: case Qt.Key_Tab:
                                actions.stepBuiltin(event.modifiers & Qt.ShiftModifier ? -1 : 1); break;
                            case Qt.Key_Up: case Qt.Key_Backtab: actions.stepBuiltin(-1); break;
                            case Qt.Key_Left: case Qt.Key_Right:
                                bar.switchHeading(event.key === Qt.Key_Right ? 1 : -1); break;
                            case Qt.Key_Home: case Qt.Key_End: actions.edgeBuiltin(event.key === Qt.Key_End); break;
                            case Qt.Key_Return: case Qt.Key_Enter:
                                if (!event.isAutoRepeat) actions.activateSelection();
                                break;
                            default: event.accepted = false; return;
                            }
                            event.accepted = true;
                        }
                        width:items.width;height:modelData.separator?9:Theme.menuRowHeight
                        background:Rectangle {radius:5;
                            color:bar.builtinIndex===builtinRow.index && builtinRow.enabled?Theme.colors.accent:
                                "transparent"}
                        readonly property string shortcutHint:bar.shortcutHint(modelData)
                        Accessible.description:shortcutHint?"Shortcut: "+shortcutHint:""
                        contentItem:Item {
                            SystemGlyph {visible:!builtinRow.modelData.separator && name!=="";x:7;anchors.verticalCenter:parent.verticalCenter;width:14;height:14;name:(builtinRow.modelData.label || "").startsWith("About")?"info":builtinRow.modelData.action==="settings"?"gear":builtinRow.modelData.action==="apps"?"grid":builtinRow.modelData.action==="terminal"?"screen":builtinRow.modelData.action==="lock"?"lock":"";ink:bar.builtinIndex===builtinRow.index && builtinRow.enabled?Theme.colors.selectedText:Theme.colors.text}
                            Text {anchors.left:parent.left;anchors.leftMargin:28;anchors.right:parent.right;anchors.rightMargin:shortcutText.visible?shortcutText.width+20:8;anchors.verticalCenter:parent.verticalCenter;visible:!builtinRow.modelData.separator;text:builtinRow.modelData.label || "";elide:Text.ElideRight;color:builtinRow.enabled?(bar.builtinIndex===builtinRow.index?Theme.colors.selectedText:Theme.colors.text):Theme.colors.muted;font.family:Theme.font;font.pixelSize:Theme.textRole("body")}
                            Text {id:shortcutText;width:Math.min(200,implicitWidth);elide:Text.ElideRight;horizontalAlignment:Text.AlignRight;anchors.right:parent.right;anchors.rightMargin:8;anchors.verticalCenter:parent.verticalCenter;text:builtinRow.shortcutHint;visible:text!=="" && !builtinRow.modelData.separator;color:builtinRow.enabled?(bar.builtinIndex===builtinRow.index?Theme.colors.selectedText:Theme.colors.muted):Theme.colors.muted;font.family:Theme.font;font.pixelSize:Theme.textRole("label")}
                            Rectangle {visible:!!builtinRow.modelData.separator;anchors.centerIn:parent;
                                width:parent.width-12;height:1;color:Theme.colors.border;opacity:0.5}
                        }
                    }
                }
            }
        }
    }
}
}
