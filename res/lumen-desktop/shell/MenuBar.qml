import QtQuick
import QtQuick.Controls
import QtQuick.Window
import Quickshell
import Quickshell.Wayland
import "MenuLayout.js" as MenuLayout
import "ClockFormat.js" as ClockFormat
import "MenuVisibilityPolicy.js" as MenuVisibilityPolicy

PanelWindow {
    id: bar
    property var exported: shell.exportedMenu
    property string outputName:""
    readonly property bool outputFullscreen:!!shell.menuVisibility && shell.menuVisibility.available &&
        shell.menuVisibility.outputs[outputName]===true
    readonly property bool automaticHide:MenuVisibilityPolicy.automatic(Theme.menuBarPreferences,outputFullscreen)
    readonly property bool automaticFullscreen:outputFullscreen && automaticHide
    property bool edgeRevealed:false
    readonly property bool chromeShown:!automaticHide || edgeRevealed || menu!==""
    visible:chromeShown
    onAutomaticHideChanged:{edgeRevealed=false;revealHide.stop();}
    HoverHandler {id:barHover;onHoveredChanged:{if(hovered)revealHide.stop();else revealHide.restart();}}
    Timer {id:revealHide;interval:500;
        onTriggered:if(bar.automaticHide && !barHover.hovered && bar.menu==="")bar.edgeRevealed=false}
    Connections {target:bar;function onMenuChanged(){if(bar.menu!=="")revealHide.stop();
            else if(bar.automaticHide && !barHover.hovered)revealHide.restart();}}
    PanelWindow {
        id:revealEdge;screen:bar.screen;visible:bar.automaticHide && !bar.chromeShown
        anchors {top:true;left:true;right:true}implicitHeight:1;exclusiveZone:0;color:"transparent"
        WlrLayershell.namespace:"lumen-menu-reveal";WlrLayershell.layer:WlrLayer.Overlay;
        WlrLayershell.keyboardFocus:WlrKeyboardFocus.None
        MouseArea {anchors.fill:parent;hoverEnabled:true;acceptedButtons:Qt.NoButton;
            onEntered:{bar.edgeRevealed=true;revealHide.restart();}}
    }
    required property var shell
    required property date clockDate
    // Label and headings must use the same committed focus/menu snapshot.
    property bool usesBridge: Quickshell.env("SWAYSOCK") !== ""
    readonly property bool ownedFilesContext:!!shell.ownedContext && !!shell.ownedContext.keyWindow &&
        !!shell.ownedContext.mainWindow && shell.ownedContext.applicationId==="lumen-files"
    property string displayName: ownedFilesContext ? "Files" : usesBridge ? shell.nameForAppId(exported.state.contextAppName || exported.state.appName,exported.state.title) : shell.activeName
    property bool filesFocused:ownedFilesContext || (usesBridge ? exported.state.appName==="org.quickshell" &&
            exported.state.title.startsWith("Files") : !!shell.active && shell.active.title.startsWith("Files"))
    property bool desktopFocused: usesBridge ? exported.state.windowId === 0 : !shell.active
    property bool special: ["Internet","Wi-Fi","Bluetooth","VPN","Sound","Controls","Focus","Date","Calendar",
        "Now Playing","Files","Settings","Launcher","Capture"].includes(menu)
    FontMetrics {id:headingMetrics;font.family:Theme.font;font.pixelSize:Theme.textRole("body")}
    readonly property var menuHeadings: {
        if(exported.state.supported && exported.state.menu)return exported.state.menu.children.filter(n=>n.visible).map(
            n=>({label:exported.label(n.label),exportId:n.id,enabled:n.enabled}));
        return (desktopFocused || filesFocused?["File","Edit","View","Go","Window","Help"]:["Window"]).map(name=>
                ({label:name,heading:name,enabled:true}));
    }
    readonly property var hiddenStatus:statusIcons.layout.overflow.map(id=>({label:statusIcons.labels[id],
                action:id==="search"?"apps":"status:"+(id==="sound"?"Sound":"Controls")}))
    SettingsState {id:barSettings}
    readonly property real menuBudget:Math.max(0,(captureIndicator.visible?captureIndicator.x:statusIcons.x)-28)
    readonly property int visibleHeadingCount:MenuLayout.fit(menuHeadings.map(n=>headingMetrics.advanceWidth(n.label)+20),menuBudget-brandButton.width-applicationButton.width-(fullscreenExitButton.visible?fullscreenExitButton.width:0),38,hiddenStatus.length>0)
    readonly property var overflowItems:menuHeadings.slice(visibleHeadingCount).map(n=>({label:n.label,exportId:n.exportId,action:n.enabled?(n.heading?"heading:"+n.heading:"export-menu"):undefined})).concat(hiddenStatus)
    function menuLayoutStatus(){return {width:width,menuEnd:headings.x+headings.width,statusStart:captureIndicator.visible?captureIndicator.x:statusIcons.x,clockWidth:clockButton.width,visible:visibleHeadingCount,headings:menuHeadings.length,overflow:overflowItems.length,overflowLabels:overflowItems.map(n=>n.label)};}
    function shortcutHint(row){return row && row.enabled!==false && shell.shortcuts?
            shell.shortcuts.menuHint(row.action || ""):"";}
    property int builtinIndex:-1
    property var builtinSelection:null
    property bool builtinResetting:false
    property int builtinSession:0
    property var menuWindow:null
    property var menuFilesWindow:null
    property int menuFocusEpoch:0
    property var menuExportState:null
    readonly property var systemPanel:lazySystemPanel.item
    readonly property var launcherPanel:lazyLauncher.item
    readonly property var previewPanel:lazyPreview.item
    function launcherStatus() {return lazyLauncher.get()?.status() || null;}
    function stepBuiltin(delta) { dismiss.actions.stepBuiltin(delta); }
    property string systemMenu:""
    Timer {id:menuFade;interval:Theme.preferences.reduceMotion?0:150;onTriggered:bar.systemMenu=""}
    property string menu: ""
    Component.onCompleted:{outputName=screen.name;shell.bars[outputName]=bar}
    Component.onDestruction:delete shell.bars[bar.outputName]
    function exportX(id) {for(let i=0;i<exportedHeadings.count;i++){const b=exportedHeadings.itemAt(i);if(b.modelData.exportId===id)return b.mapToItem(bar.contentItem,0,0).x;}return overflowButton.mapToItem(bar.contentItem,0,0).x;}
    function headingRing(){return [{heading:"Desktop",x:brandButton.mapToItem(bar.contentItem,0,0).x},{heading:"Application",x:applicationButton.mapToItem(bar.contentItem,0,0).x}].concat(menuHeadings.filter(n=>n.enabled).map(n=>Object.assign({},n,{x:n.exportId!==undefined?exportX(n.exportId):headingX(n.heading)})));}
    function headingX(name){for(let i=0;i<exportedHeadings.count;i++){const b=exportedHeadings.itemAt(i);if(b.modelData.heading===name)return b.mapToItem(bar.contentItem,0,0).x;}return overflowButton.mapToItem(bar.contentItem,0,0).x;}
    function headingContext(){return {window:menuWindow,hasWindow:!!menuWindow,files:menuFilesWindow,
            epoch:menuFocusEpoch,appName:menuAppName,exportState:menuExportState};}
    function validHeadingContext(context){return !(!context || (context.hasWindow && (!context.window || !shell.windows.includes(context.window))) || (context.exportState && context.exportState.supported && (context.exportState.token!==exported.latestState.token || context.exportState.revision!==exported.latestState.revision)));}
    function switchHeading(delta,exportId){
        const ring=headingRing(),i=ring.findIndex(n=>exportId!==undefined?n.exportId===exportId:n.heading===menu);
        if(i<0 || !ring.length)return;
        const context=exportId!==undefined?exported.invokingContext:headingContext();
        if(!validHeadingContext(context)){menu="";exported.path=[];return;}
        const target=ring[(i+delta+ring.length)%ring.length];
        if(target.exportId!==undefined){menu="";exported.openMenu(target.exportId,target.x,screen,context);
            Qt.callLater(()=>{if(exported.path[0]===target.exportId)exported.step(1);});return;}
        exported.path=[];shell.claimPopup("bar:"+outputName);
        menuWindow=context.window;selectedWindow=context.window;menuFilesWindow=context.files;menuFocusEpoch=context.epoch;menuAppName=context.appName;menuExportState=context.exportState;
        menuX=target.x;menu=target.heading;Qt.callLater(()=>bar.stepBuiltin(1));
    }
    function popupLayout() {
        const p=special?(menu==="Launcher"?launcherPanel:["Files","Settings"].includes(menu)?previewPanel:systemViewport):builtinPanel;
        return {screen:bar.outputName,menu:menu,selectedIndex:builtinIndex,width:dismiss.width,height:dismiss.height,x:p.x+p.width*(1-p.scale)/2*(p===previewPanel?1:0),y:p.y+p.height*(1-p.scale)/2*(p===previewPanel?1:0),panelWidth:p.width*p.scale,panelHeight:p.height*p.scale,contentHeight:systemPanel?systemPanel.height:0,scrollY:systemViewport.contentY,scale:systemViewport.scale,calendar:menu==="Date"?systemPanel.dateStatus():null};
    }
    property real menuX: 12
    property var selectedWindow: null
    property string menuAppName: ""
    function toggle(name, x) {
        if(name==="Settings"){shell.openSettings("");return;}if(name==="Files"){shell.openFiles("");return;}
        const closing=menu===name;
        const opening=menu==="";const target=opening?shell.active:menuWindow;
        if(menu === "") menuAppName=bar.displayName;
        shell.claimPopup("bar:"+bar.outputName);
        if(opening){menuWindow=target;selectedWindow=target;menuFilesWindow=shell.filesWindow || null;menuExportState=exported.state;}
        menuFocusEpoch=shell.focusEpoch || 0;
        menuX=x; menu=closing?"":name;
    }
    onMenuChanged: {builtinSession++;builtinSelection=null;if(["Internet","Wi-Fi","Bluetooth","VPN","Sound","Controls","Focus","Date","Calendar","Now Playing","Capture"].includes(menu)){menuFade.stop();systemMenu=menu;lazySystemPanel.get();systemViewport.contentY=0;}else menuFade.restart();if(menu==="Launcher"){lazyLauncher.get();Qt.callLater(()=>launcherPanel?.focusSearch());}if(["Files","Settings"].includes(menu))lazyPreview.get();builtinIndex=-1;Qt.callLater(()=>{if(bar && popupContents && bar.menu && bar.menu!=="Launcher")popupContents.forceActiveFocus();});if(menu==="" && shell.popupOwner==="bar:"+bar.outputName)shell.popupOwner="";}
    Connections {target:shell; function onDismissPopups(owner) {if(owner!=="bar:"+bar.outputName)bar.menu="";} }
    Connections { target: shell; function onRequestMenu(name, outputName) { if(outputName!==bar.outputName)return; bar.toggle(name,["Date","Calendar","Sound","Controls"].includes(name)?bar.width-380:16); } }
    anchors { top: true; left: true; right: true }
    implicitHeight: Theme.barHeight
    exclusiveZone:bar.outputFullscreen || bar.automaticHide?0:Theme.barHeight
    WlrLayershell.layer:bar.outputFullscreen || bar.automaticHide?WlrLayer.Overlay:WlrLayer.Top
    WlrLayershell.keyboardFocus:WlrKeyboardFocus.None
    color: !Theme.black && Theme.compositorEffects && !Theme.preferences.reduceTransparency ? (Theme.dark ? "#d028282b" : "#d8f2f2f4") : Theme.colors.background
    WlrLayershell.namespace: "lumen-menu"
    Rectangle { anchors.fill: parent; color: "transparent" }
    Row {
        id:headings;x:16;anchors.verticalCenter:parent.verticalCenter;spacing:0
        MenuButton {id:brandButton;text:"";iconName:"lumen";strong:true;selected:bar.menu==="Desktop";onClicked:bar.toggle("Desktop",mapToItem(bar.contentItem,0,0).x)}
        AbstractButton {
            id:fullscreenExitButton
            objectName:"fullscreen-exit"
            visible:bar.outputFullscreen
            property string pressedOutput:""
            implicitWidth:exitLabel.implicitWidth+40
            implicitHeight:24
            Accessible.name:"Exit Full Screen"
            Accessible.description:bar.shortcutHint({action:"fullscreen"})
            function exitOutput(name) {
                if(!bar.outputFullscreen || name!==bar.outputName)return;
                Quickshell.execDetached(["lumen-focus-window","--exit-fullscreen",name]);
            }
            onPressed:pressedOutput=bar.outputName
            onCanceled:pressedOutput=""
            onClicked:{const name=pressedOutput;pressedOutput="";exitOutput(name);}
            Accessible.onPressAction:exitOutput(bar.outputName)
            background:Rectangle {radius:6;color:parent.hovered || parent.down?Theme.colors.hover:"transparent";border.width:parent.activeFocus?1:0;border.color:Theme.colors.accent}
            contentItem:Item {
                Rectangle {x:8;anchors.verticalCenter:parent.verticalCenter;width:12;height:12;radius:6;color:"#28c840"
                    Text {anchors.centerIn:parent;text:"↙";color:"#17321d";font.pixelSize:10}
                }
                Text {id:exitLabel;x:26;anchors.verticalCenter:parent.verticalCenter;text:"Exit Full Screen";color:Theme.colors.text;font.family:Theme.font;font.pixelSize:13}
            }
        }
        MenuButton {id:applicationButton;width:Math.min(implicitWidth,Math.max(60,Math.min(160,bar.menuBudget*0.4)));text:bar.menu!==""?bar.menuAppName:bar.displayName;strong:true;selected:bar.menu==="Application";onClicked:{bar.selectedWindow=shell.active;bar.toggle("Application",mapToItem(bar.contentItem,0,0).x);}}
        Repeater {
            id:exportedHeadings;model:bar.menuHeadings.slice(0,bar.visibleHeadingCount)
            MenuButton {required property var modelData;text:modelData.label;enabled:modelData.enabled;opacity:enabled?1:0.45
                selected:modelData.heading?bar.menu===modelData.heading:exported.path.length>0 && exported.path[0]===modelData.exportId && exported.output===bar.screen
                onEntered:if(modelData.exportId!==undefined && exported.path.length && exported.path[0]!==modelData.exportId)exported.openMenu(modelData.exportId,mapToItem(bar.contentItem,0,0).x,bar.screen)
                onClicked:{bar.selectedWindow=shell.active;if(modelData.heading)bar.toggle(modelData.heading,mapToItem(bar.contentItem,0,0).x);else{const context=bar.menu?bar.headingContext():undefined;bar.menu="";if(context && !bar.validHeadingContext(context))return;exported.openMenu(modelData.exportId,mapToItem(bar.contentItem,0,0).x,bar.screen,context);}}
            }
        }
        MenuButton {id:overflowButton;visible:bar.overflowItems.length>0;text:"»";selected:bar.menu==="Overflow";Accessible.name:"More menus and status controls";onClicked:{bar.selectedWindow=shell.active;bar.toggle("Overflow",mapToItem(bar.contentItem,0,0).x);}}
    }
    CaptureIndicator {
        id:captureIndicator;state:bar.shell.capture || null
        anchors.right:statusIcons.left;anchors.verticalCenter:parent.verticalCenter
        width:28;selected:bar.menu==="Capture"
        onClicked:bar.toggle("Capture",bar.width-370)
    }
    StatusStrip {
        id:statusIcons
        anchors.right:parent.right;anchors.rightMargin:clockButton.width+12;anchors.verticalCenter:parent.verticalCenter
        order:Theme.menuBarPreferences.order
        internet:shell.systemState?shell.systemState.internet:null
        budget:Math.max(38,Math.min(222,bar.width-clockButton.width-220-(captureIndicator.visible?28:0)))
        power:shell.systemState && shell.systemState.power ? shell.systemState.power : null
        soundIcon:shell.volume.includes("MUTED")?"muted":"sound"
        available:({battery:!!(shell.systemState && shell.systemState.power && shell.systemState.power.available && shell.systemState.power.present),sound:true,focus:!!shell.notifications.dnd,search:true,controls:true})
        onActivated:id=>{if(id==="search")shell.launchApps();else bar.toggle(id==="sound"?"Sound":"Controls",bar.width-370);}
        onReordered:order=>barSettings.setMenuBarPreference("order",order)
    }
    MenuButton {
        anchors.right: parent.right; anchors.rightMargin: 12; anchors.verticalCenter: parent.verticalCenter
        id:clockButton;width:Math.min(implicitWidth,Math.max(80,bar.width*0.35)); textSize: 13; selected:bar.menu==="Date"
        text:ClockFormat.text(bar.clockDate,Qt.locale(Theme.menuBarPreferences.locale || ""),Theme.menuBarPreferences,Theme.utcOffsetSeconds)
        Accessible.name:text+", open notifications and calendar"
        onClicked: bar.toggle("Date", bar.width-370)
    }
    // A separate layer surface allows Escape/outside-click dismissal without
    // stealing keyboard focus during normal bar use.
    MenuBarPopup {id:dismiss; controller:bar; fadeRunning:menuFade.running}
    readonly property var popupContents: dismiss.popupContentsItem
    readonly property var lazySystemPanel: dismiss.lazySystemPanelItem
    readonly property var systemViewport: dismiss.systemViewportItem
    readonly property var lazyLauncher: dismiss.lazyLauncherItem
    readonly property var lazyPreview: dismiss.lazyPreviewItem
    readonly property var builtinPanel: dismiss.builtinPanelItem
}
