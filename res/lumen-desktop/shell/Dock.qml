import QtQuick
import QtQuick.Controls
import QtQuick.Effects
import Quickshell
import Quickshell.Wayland
import Quickshell.Io


PanelWindow {
    id: dock
    WallpaperSettingsState {id:wallpaperState;active:GraphicsInfo.api !== GraphicsInfo.Software && !Theme.compositorEffects && !Theme.black && !Theme.preferences.reduceTransparency}
    readonly property string position:Theme.preferences.dockPosition || "bottom"
    readonly property bool vertical:position!=="bottom"
    readonly property bool autoHide:Theme.preferences.dockAutoHide===true
    property bool revealed:true
    readonly property real requestedSize:Theme.preferences.dockSize || 48
    readonly property real panelThickness:requestedSize+80
    readonly property real shelfThickness:iconSize+26
    property string outputName:""
    Component.onCompleted:{outputName=screen.name;if(autoHide)hideTimer.restart();}
    required property var shell
    readonly property bool displayAllowed:!shell.displaySpaces || shell.displaySpaces.dockVisible(outputName)
    visible:displayAllowed
    onDisplayAllowedChanged:if(!displayAllowed){cancelDrag();leaveKeyboard();contextEntry=null;contextAlias=null;
        hovered=-1;}
    TooltipState {id:tooltipLifecycle;eligible:dock.displayAllowed && dock.hovered>=0 && (!dock.autoHide || dock.revealed) && !dock.dragging && !dock.contextEntry && !dock.contextAlias && !dock.pressedKey && (!shell.popupOwner || shell.popupOwner==="dock:"+dock.outputName);identity:dock.hovered>=0 && shell.referenceDock[dock.hovered]?String(shell.referenceDock[dock.hovered].key):""}
    property int hovered: -1
    property bool keyboardMode:false
    property int keyboardIndex:0
    property string keyboardKey:""
    onKeyboardIndexChanged:if(keyboardMode)keyboardKey=String((shell.referenceDock[keyboardIndex] || {}).key || "")
    function leaveKeyboard(){keyboardMode=false;hovered=-1;pointerSlot=-1;
        if(shell.popupOwner==="dock:"+outputName)shell.claimPopup("");}
    Connections {target:shell;function onRequestDockFocus(name){if(dock.displayAllowed && shell.referenceDock.length && (shell.displaySpaces?shell.displaySpaces.dockOutput(name):name)===dock.outputName){shell.claimPopup("dock:"+dock.outputName);dock.keyboardIndex=Math.max(0,Math.min(dock.keyboardIndex,shell.referenceDock.length-1));dock.keyboardMode=true;dock.hovered=dock.keyboardIndex;dock.pointerSlot=dock.keyboardIndex;keyboard.forceActiveFocus();}}}
    property real pointerSlot: -1
    property string pressedKey: ""
    property real pressX:0
    property real pressY:0
    property var pressIntent:null
    function cancelDrag(){pressedKey="";pressIntent=null;dragging=false;dragCompleted=true;}
    function removableDrag(){const item=dragIntentValid()?pressIntent.item:null;return item && (["file","folder"].includes(item.action) || (item.action!=="minimized-window" && item.entry && shell.canConfigureDockEntry(item.entry) && shell.isDockPinned(item.entry)));}
    function dragIntentValid(){return pressIntent && pressIntent.items===shell.referenceDock &&
            !shell.dockPreferencesBusy && shell.referenceDock.includes(pressIntent.item);}
    Connections {target:shell;function onDockPreferencesBusyChanged(){
            if(shell.dockPreferencesBusy && dock.pressIntent)dock.cancelDrag();}function onReferenceDockChanged(){
        if(dock.pressIntent && !dock.dragIntentValid())dock.cancelDrag();
        if(dock.keyboardMode){
            const index=shell.referenceDock.findIndex(item=>String(item.key)===dock.keyboardKey);
            if(index<0)dock.leaveKeyboard();
            else {dock.keyboardIndex=index;dock.hovered=index;dock.pointerSlot=index;}
        }else {dock.hovered=-1;dock.pointerSlot=-1;}
    }}
    property bool dragging:false
    property bool dragCompleted:false
    property string dropError:""
    function refuseBusyDrop(){dropError="Wait for the current file drop to finish";dropErrorTimer.restart();}
    function dropFiles(entry,urls){
        if(dropWorker.running){refuseBusyDrop();return false;}
        const list=Array.from(urls).map(url=>url.toString()),payload=JSON.stringify(list);
        if(list.length>100 || payload.length>65536){dropError="Drop at most 100 files with shorter paths";
            dropErrorTimer.restart();return false;}
        dropError="";dropWorker.command=["lumen-dock-drop",entry.id,payload];dropWorker.running=true;return true;
    }
    Process {id:dropWorker;stdout:StdioCollector {onStreamFinished:{try{const result=JSON.parse(text);dock.dropError=result.error || "";}catch(e){dock.dropError="The application could not open this drop";}dropErrorTimer.restart();}}}
    Timer {id:dropErrorTimer;interval:6000;onTriggered:dock.dropError=""}
    function trackPointer(x, y) {
        if (keyboardMode) leaveKeyboard();
        const position = (x - 12) / slot;
        if (y < 0 || y >= surface.height-28 || position < 0 || position >= shell.referenceDock.length) {
            hovered = -1; pointerSlot = -1;
            return;
        }
        hovered = dock.position==="right"?shell.referenceDock.length-1-Math.floor(position):Math.floor(position);
        pointerSlot = dock.position==="right"?shell.referenceDock.length-0.5-position:position-0.5;
    }
    function clearPointer() { if (!keyboardMode) { hovered = -1; pointerSlot = -1; } }
    readonly property real artworkScale: iconSize/68
    property alias contextEntry: contextMenu.contextEntry
    property alias contextAlias: contextMenu.contextAlias
    readonly property alias contextIndex: contextMenu.contextIndex
    readonly property alias contextSelection: contextMenu.contextSelection
    function openContext(item, index) { contextMenu.openContext(item, index); }
    function closeContext() { contextMenu.closeContext(); }
    function applicationRunning(entry){return typeof shell.runningFor==="function"?shell.runningFor(entry):
            shell.windowsFor(entry).length>0;}

    Connections {target:shell; function onDismissPopups(owner) {if(owner!=="dock:"+dock.outputName){dock.cancelDrag();dock.closeContext();dock.keyboardMode=false;dock.hovered=-1;dock.pointerSlot=-1;tooltipLifecycle.dismiss();hideTimer.restart();}} }
    readonly property real slot: (surface.width-24)/Math.max(1,shell.referenceDock.length)
    readonly property real iconSize: Math.max(12,Math.min(requestedSize,slot-8))
    anchors { bottom:!dock.vertical;left:dock.position==="left";right:dock.position==="right" }
    margins.bottom: !vertical && !autoHide?7:0
    margins.left: position==="left" && !autoHide?7:0
    margins.right: position==="right" && !autoHide?7:0
    implicitWidth: vertical?panelThickness:Math.min((screen?screen.width:1440)-48,shell.referenceDock.length*(requestedSize+10)+24)
    implicitHeight: vertical?Math.min((screen?screen.height:1000)-64,shell.referenceDock.length*(requestedSize+10)+24):panelThickness
    exclusiveZone: autoHide?0:shelfThickness+7
    Timer {id:hideTimer;interval:500;onTriggered:if(dock.autoHide && !dock.keyboardMode && !dock.contextEntry && !dock.contextAlias && !dock.dragging)dock.revealed=false}
    onAutoHideChanged:{revealed=true;if(autoHide)hideTimer.restart();}
    onKeyboardModeChanged:if(keyboardMode){keyboardKey=String((shell.referenceDock[keyboardIndex] || {}).key || "");revealed=true;hideTimer.stop();}else keyboardKey=""
    color: "transparent"
    WlrLayershell.namespace: "lumen-dock"
    WlrLayershell.keyboardFocus:(keyboardMode || dragging)?WlrKeyboardFocus.Exclusive:WlrKeyboardFocus.None
    DockKeyboard {id:keyboard; controller:dock; tooltip:tooltipLifecycle}
    // Keep the shelf/icon hit region stable while moving between neighbours.
    mask: Region {
        x:dock.vertical?(dock.position==="left"?0:(dock.autoHide && !dock.revealed?dock.width-6:0)):0
        y:dock.vertical?0:(dock.autoHide && !dock.revealed?dock.height-6:28)
        width:dock.vertical && dock.autoHide && !dock.revealed?6:dock.width
        height:!dock.vertical && dock.autoHide && !dock.revealed?6:dock.height-(dock.vertical?0:28)
    }
    MouseArea {anchors.fill:parent;z:100;visible:dock.autoHide && !dock.revealed;hoverEnabled:true
        onEntered:{dock.revealed=true;hideTimer.stop();}
        onPositionChanged:{dock.revealed=true;hideTimer.stop();}
    }
    Item {id:surface;width:dock.vertical?dock.height:dock.width;height:dock.vertical?dock.width:dock.height;anchors.centerIn:parent
        rotation:dock.position==="left"?90:dock.position==="right"?-90:0
        opacity:!dock.autoHide || dock.revealed?1:0
        Behavior on opacity {NumberAnimation {duration:Theme.preferences.reduceMotion?0:140}}

    // In Sway only, sample the selected wallpaper to soften its detail under
    // the shelf. This is wallpaper-only blur, not blur of other applications.
    Loader {
        id: wallpaperBlur
        anchors.bottom: parent.bottom; width:parent.width; height:dock.shelfThickness
        active: GraphicsInfo.api !== GraphicsInfo.Software && !dock.vertical && !Theme.black && !Theme.preferences.reduceTransparency && !Theme.compositorEffects
        visible: active
        sourceComponent: Item {
        Image { id:backdrop; width:(dock.screen?dock.screen.width:1440); height:(dock.screen?dock.screen.height:1000); source:{const row=wallpaperState.outputs.find(item=>dock.screen && item.name===dock.screen.name);return row && row.image && !row.fallback?"file://"+encodeURI(row.image).replace(/#/g,"%23").replace(/\?/g,"%3F"):Qt.resolvedUrl("wallpaper.png");} fillMode:Image.PreserveAspectCrop; visible:false }
        ShaderEffectSource { id:slice; sourceItem:backdrop; sourceRect:Qt.rect(((dock.screen?dock.screen.width:1440)-dock.width)/2,(dock.screen?dock.screen.height:1000)-dock.shelfThickness-7,surface.width,dock.shelfThickness); width:surface.width; height:dock.shelfThickness; visible:false }
        Rectangle { id:roundedMask; width:surface.width; height:dock.shelfThickness; radius:22; layer.enabled:GraphicsInfo.api !== GraphicsInfo.Software; visible:false }
        MultiEffect { anchors.fill:parent; source:slice; blurEnabled:true; blurMax:32; blur:0.7; maskEnabled:true; maskSource:roundedMask; autoPaddingEnabled:false }
        }
    }
    Rectangle {
        anchors.bottom:parent.bottom; width:parent.width; height:dock.shelfThickness; radius:22
        color:Theme.black || Theme.preferences.reduceTransparency?Theme.colors.background:Theme.compositorEffects ? (Theme.dark?"#b8323236":"#c8dedee3") : (Theme.dark?"#e6323236":"#e6dedee3")
        border.color:Theme.outline; border.width:1
    }
    Item {
        width: parent.width; anchors.bottom:parent.bottom; height:dock.shelfThickness
        Repeater {
            model:shell.referenceDock.length
            Item {
                id: tile
                readonly property var itemData: shell.referenceDock[index] || ({key:"",canvas:0,name:"",entry:null})
                required property int index
                x:12+(dock.position==="right"?shell.referenceDock.length-1-index:index)*dock.slot; width:dock.slot; height:dock.shelfThickness
                readonly property var appWindows: shell.dockWindows(itemData)
                Rectangle {visible:tile.itemData.separatorBefore===true || (tile.itemData.key==="downloads" && tile.itemData.separatorBefore===undefined);x:-5;y:15;width:1;height:42;color:Theme.outline}
                readonly property real magnification: !Theme.preferences.dockMagnification || dock.hovered<0 ? 0 : Math.max(0,1-Math.abs(index-dock.pointerSlot)*0.48)
                Rectangle {anchors.fill:parent;anchors.margins:2;radius:10;color:"transparent";border.width:2;border.color:Theme.colors.accent;visible:dock.keyboardMode && dock.keyboardIndex===tile.index}
                AppIcon {
                    id: icon
                    fallbackName:tile.itemData.entry ? tile.itemData.entry.name : ""
                    rotation:-surface.rotation;anchors.horizontalCenter:parent.horizontalCenter; anchors.bottom:parent.bottom; anchors.bottomMargin:13
                    width:tile.itemData.canvas*dock.artworkScale+18*tile.magnification; height:width
                    iconSource:(tile.itemData.key==="downloads" || tile.itemData.action==="folder") ? Qt.resolvedUrl("icons/folder.svg") : tile.itemData.action==="file"?Quickshell.iconPath("text-x-generic",true): tile.itemData.image ? Qt.resolvedUrl("reference-icons/"+tile.itemData.image) : (tile.itemData.entry ? shell.dockIcon(tile.itemData.entry) : Qt.resolvedUrl("icons/application.svg"))
                    calendarDate:shell.currentDate

                    Behavior on width { NumberAnimation { duration:Theme.preferences.reduceMotion?0:150; easing.type:Easing.OutCubic } }
                }
                Rectangle {visible:tile.itemData.action==="minimized-window";x:icon.x+icon.width-18;y:icon.y+icon.height-16;width:18;height:14;radius:3;color:Theme.colors.background;border.color:Theme.colors.text;border.width:1;Accessible.ignored:true
                    Rectangle {x:2;y:3;width:14;height:1;color:Theme.colors.text}
                }
                Rectangle { anchors.horizontalCenter:parent.horizontalCenter; y:dock.shelfThickness-8; width:4; height:4; radius:2; color:Theme.colors.text; visible:tile.itemData.action!=="minimized-window" && Theme.preferences.dockIndicators!==false && (tile.appWindows.length>0 || (!!tile.itemData.entry && dock.applicationRunning(tile.itemData.entry))) }
                DropArea {anchors.fill:parent;keys:["text/uri-list"]
                    enabled:tile.itemData.action!=="minimized-window" && !!tile.itemData.entry && !dock.dragging
                    onEntered:drag=>{if(dropWorker.running){dock.refuseBusyDrop();drag.accepted=false;}else if(!drag.hasUrls || !(drag.supportedActions & Qt.CopyAction))drag.accepted=false;}
                    onDropped:drop=>{if(drop.hasUrls && tile.itemData.entry && dock.dropFiles(tile.itemData.entry,drop.urls))drop.accept(Qt.CopyAction);else drop.accepted=false;}
                }
                Accessible.role:Accessible.Button; Accessible.name:shell.dockLabel(itemData) || itemData.key || ""
                Accessible.onPressAction:shell.activateDock(itemData,false,dock.outputName)
            }
        }
    }
    Rectangle {visible:dock.dragging && dock.hovered<0 && dock.removableDrag();anchors.horizontalCenter:parent.horizontalCenter;y:0;width:removeLabel.implicitWidth+20;height:removeLabel.implicitHeight+8;radius:10;color:Theme.colors.background;border.color:Theme.outline;border.width:1
        PanelLabel {id:removeLabel;anchors.centerIn:parent;text:"Remove from Dock";font.pixelSize:Theme.textSize(12);color:Theme.colors.text}
    }
    Rectangle {visible:dock.dragging && dock.hovered>=0;x:12+(dock.position==="right"?shell.referenceDock.length-1-dock.hovered:dock.hovered)*dock.slot;y:54;width:2;height:60;radius:1;color:Theme.colors.accent}
    PanelSurface {visible:!!(dock.dropError || shell.aliasError || shell.applicationCommandError);x:Math.max(0,(dock.width-width)/2);y:0;width:Math.min(420,dock.width);height:44
        PanelLabel {anchors.fill:parent;anchors.margins:8;text:shell.applicationCommandError || dock.dropError || shell.aliasError || "";wrapMode:Text.WordWrap;font.pixelSize:11;color:Theme.colors.text}
    }
    // A single stable hit area avoids pointer-grab and region transitions between tiles.
    DockPointerArea {id:pointerArea; controller:dock; keys:keyboard; tipState:tooltipLifecycle; hideDelay:hideTimer}

    }
    PanelWindow {
        screen:dock.screen;visible:dock.displayAllowed && dock.hovered>=0 && tooltipLifecycle.shown
        anchors {top:true;bottom:true;left:true;right:true}
        exclusionMode:ExclusionMode.Ignore;color:"transparent";mask:Region {}
        WlrLayershell.layer:WlrLayer.Overlay;WlrLayershell.namespace:"lumen-dock-tooltip"
        WlrLayershell.keyboardFocus:WlrKeyboardFocus.None
        TooltipSurface {
            id:tip;maximumWidth:Math.min(360,parent.width-16);maximumHeight:parent.height-16
            text:dock.hovered>=0 && shell.referenceDock[dock.hovered]?shell.dockLabel(shell.referenceDock[dock.hovered]):""
            x:Math.max(8,Math.min(parent.width-width-8,dock.vertical?(dock.position==="left"?dock.shelfThickness+24:parent.width-dock.shelfThickness-width-24):((parent.width-dock.width)/2+12+(dock.hovered+0.5)*dock.slot-width/2)))
            y:Math.max(8,Math.min(parent.height-height-8,dock.vertical?((parent.height-dock.height)/2+12+(dock.hovered+0.5)*dock.slot-height/2):parent.height-dock.shelfThickness-height-18))
        }
    }
    DockContextMenu {id:contextMenu; controller:dock; hideDelay:hideTimer}
}
