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
    BuiltinMenuRows {id:commandsModel; bar:dismiss.bar; actions:handler}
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
            initialProperties:({shell:bar.shell,visible:Qt.binding(()=>bar.menu==="Launcher"),
                    x:Qt.binding(()=>(popupContents.width-(lazyLauncher.item?lazyLauncher.item.width:0))/2),
                    y:Qt.binding(()=>Math.max(Theme.barHeight+8,Math.min(popupContents.height*0.16,
                    popupContents.height-(lazyLauncher.item?lazyLauncher.item.height:0)-92)))})
            onFailed:message=>bar.shell.reportApplicationError(message)
        }
        Connections {target:lazyLauncher.item;function onCloseRequested(){bar.menu="";}}
        DeferredWindow {
            id:lazyPreview;source:Qt.resolvedUrl("AppPreview.qml");visualParent:popupContents
            initialProperties:({visible:Qt.binding(()=>bar.menu==="Files"),kind:Qt.binding(()=>bar.menu==="Files"?
                    bar.menu:""),x:Qt.binding(()=>(popupContents.width-(lazyPreview.item?lazyPreview.item.width:
                    0))/2),y:Qt.binding(()=>(popupContents.height-(lazyPreview.item?lazyPreview.item.height:0))/2+(
                    Theme.barHeight-92)/2)})
            onFailed:message=>bar.shell.reportApplicationError(message)
        }
        Connections {target:lazyPreview.item;function onCloseRequested(){bar.menu="";}}
        PanelSurface {
            id:builtinPanel
            Accessible.role:Accessible.PopupMenu
            Accessible.name:bar.menu
            visible:bar.menu!=="" && !bar.special
            x: Math.max(8,Math.min(bar.menuX,parent.width-width-8)); y: Theme.barHeight+1;
            width: Math.min(parent.width-16,Math.max(220,Math.min(Math.round(360*Theme.textScale),
                    builtinItems.model.reduce((w,n)=>Math.max(w,
                    plainMetrics.advanceWidth(n.label || "")+plainMetrics.advanceWidth(bar.shortcutHint(n))+74),0))));
            height: Math.min(items.height+12,parent.height-Theme.barHeight-100)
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
                    onModelChanged:{bar.builtinResetting=true;bar.builtinIndex=-1;
                        bar.builtinSelection=null;Qt.callLater(()=>{if(!bar || !popupContents)return;
                            if(bar.menu && !bar.special)popupContents.forceActiveFocus();bar.builtinResetting=false;});}
                    model: commandsModel.rows()
                    BuiltinMenuRow {bar:dismiss.bar; actions:handler}
                }
            }
        }
    }
}
}
