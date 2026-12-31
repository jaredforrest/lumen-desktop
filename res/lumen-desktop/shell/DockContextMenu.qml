import QtQuick
import QtQuick.Controls
import Quickshell
import Quickshell.Wayland

PanelWindow {
    id: popup
    required property var controller
    required property var hideDelay
    readonly property var shell: controller.shell
    readonly property string outputName: controller.outputName
    property var contextEntry: null
    property var contextAlias:null
    property real contextX: 0
    property real contextY:0
    property int contextIndex:-1
    property var contextSelection:null
    property var contextWindowSnapshot:[]
    property string contextInstanceSnapshot:""
    property int contextGeneration:0
    function contextValid(){if(!contextEntry)return true;
        if(typeof shell.applicationInstanceKey==="function" && shell.applicationInstanceKey(
                contextEntry)!==contextInstanceSnapshot)return false;const live=shell.windowsFor(contextEntry);
        return live.length===contextWindowSnapshot.length && contextWindowSnapshot.every(w=>w && live.includes(w));}
    Connections {target:shell;ignoreUnknownSignals:true;
        function onWindowsChanged(){if(popup.contextEntry && !popup.contextValid())popup.closeContext();}
        function onRunningApplicationsChanged(){if(popup.contextEntry && !popup.contextValid())popup.closeContext();}}
    function closeContext(){contextGeneration++;contextEntry=null;contextAlias=null;contextSelection=null;}
    function captureContext(row,generation){return {generation:generation===undefined?contextGeneration:generation,
            row:row,entry:contextEntry,appId:contextEntry?contextEntry.id:"",
            instanceKey:contextEntry && typeof shell.applicationInstanceKey==="function"?
                shell.applicationInstanceKey(contextEntry):"",alias:contextAlias,
            aliasKey:contextAlias?contextAlias.key:"",windows:contextEntry?shell.windowsFor(contextEntry).slice():[]};}
    function contextSelected(row){return !!contextSelection && (row.action==="window"?
                contextSelection.row.action==="window" && row.win===contextSelection.row.win:
                row.action===contextSelection.row.action);}
    function selectContext(index){contextIndex=index;const row=contextItems.model[index];
        contextSelection=row?captureContext(row):null;}
    function openContext(item,index){
        if(item.action==="minimized-window")return;
        contextGeneration++;contextIndex=-1;contextSelection=null;
        contextWindowSnapshot=item.entry?shell.windowsFor(item.entry).slice():[];
        contextInstanceSnapshot=item.entry && typeof shell.applicationInstanceKey==="function"?
            shell.applicationInstanceKey(item.entry):"";
        controller.keyboardMode=false;contextEntry=item.entry || null;contextAlias=item.entry?null:item;
        contextY=((controller.screen?controller.screen.height:1000)-controller.height)/2+12+(index+0.5)*controller.slot;
        contextX=((controller.screen?controller.screen.width:1440)-controller.width)/2+12+(index+0.5)*controller.slot;
    }
    onContextAliasChanged:{contextIndex=-1;contextSelection=null;if(contextAlias)shell.claimPopup("dock:"+outputName);
        else if(!contextEntry){if(shell.popupOwner==="dock:"+outputName)shell.popupOwner="";hideDelay.restart();}}
    function stepContext(delta) {
        if(!contextValid()){closeContext();return;}
        const count=contextItems.count;if(!count)return;
        let next=contextIndex;
        for(let i=0;i<count;i++){next=next<0?(delta>0?0:count-1):(next+delta+count)%count;
            if(contextItems.model[next].enabled!==false)break;}
        if(contextItems.model[next].enabled===false)return;
        selectContext(next);
        contextScroll.contentY=Math.max(0,Math.min(contextScroll.contentHeight-contextScroll.height,
                next*(Theme.menuRowHeight+2)-contextScroll.height/2));
        const item=contextItems.itemAt(next);if(item)item.forceActiveFocus();
    }
    function activateContext(row,captured) {
        if(!row || row.enabled===false)return;
        const intent=captured || captureContext(row),entry=intent.entry,alias=intent.alias;
        if (!matchesIntent(intent)) return;
        if (entry && !contextValid()) { closeContext(); return; }
        if (!validTarget(row, intent)) return;
        closeContext();
        if (alias) activateAlias(row, alias);
        else if (entry) activateEntry(row, entry, intent);
    }
    function matchesIntent(intent) {
        const entry = intent.entry, alias = intent.alias;
        return intent.generation === contextGeneration && entry === contextEntry && alias === contextAlias
            && (!entry || entry.id === intent.appId) && (!alias || alias.key === intent.aliasKey);
    }
    function validTarget(row, intent) {
        const entry = intent.entry;
        const currentInstances=entry && typeof shell.applicationInstanceKey==="function"?
            shell.applicationInstanceKey(entry):"";
        if(row.action==="quit" && !intent.instanceKey)return false;
        if(["quit","force-quit"].includes(row.action) && currentInstances!==intent.instanceKey)return false;
        if(row.action==="force-quit" && (intent.windows.length!==shell.windowsFor(entry).length ||
                    intent.windows.some(w=>!shell.windowsFor(entry).includes(w))))return false;
        return true;
    }
    function activateAlias(row, alias) {
        switch (row.action) {
        case "alias-open": shell.activateDock(alias, false, outputName); break;
        case "alias-reveal": shell.revealDockAlias(alias); break;
        case "alias-remove": shell.removeDockAlias(alias); break;
        }
    }
    function activateEntry(row, entry, intent) {
        const live = shell.windowsFor(entry);
        switch (row.action) {
        case "window":
            if (row.win && live.includes(row.win)) shell.focusWindow(row.win);
            break;
        case "new": shell.activate(entry, true); break;
        case "force-quit": shell.forceQuit(entry); break;
        case "quit": shell.quitApplication(entry, intent.instanceKey); break;
        case "pin": case "remove": case "earlier": case "later":
            shell.updateDockPin(entry, row.action); break;
        case "close":
            intent.windows.filter(w => w && live.includes(w)).forEach(w => w.close());
            break;
        }
    }
    onContextEntryChanged: {
        contextIndex=-1;contextSelection=null;
        contextWindowSnapshot=contextEntry?shell.windowsFor(contextEntry).slice():[];
        contextInstanceSnapshot=contextEntry && typeof shell.applicationInstanceKey==="function"?
            shell.applicationInstanceKey(contextEntry):"";
        if(contextEntry)shell.claimPopup("dock:"+outputName);
        else {if(shell.popupOwner==="dock:"+outputName)shell.popupOwner="";hideDelay.restart();}
    }

        screen:controller.screen;
        visible:controller.displayAllowed && (popup.contextEntry!==null || popup.contextAlias!==null)
        anchors {top:true;bottom:true;left:true;right:true}
        exclusionMode:ExclusionMode.Ignore; color:"transparent"
        WlrLayershell.layer:WlrLayer.Overlay; WlrLayershell.namespace:"lumen-dock-popup"
        WlrLayershell.keyboardFocus:WlrKeyboardFocus.Exclusive
        MouseArea {anchors.fill:parent;onClicked:{popup.contextEntry=null;popup.contextAlias=null;}}
        Item {anchors.fill:parent;focus:true
            Shortcut {sequence:"Escape";enabled:popup.contextEntry!==null || popup.contextAlias!==null;
                onActivated:popup.closeContext()}
            Shortcut {sequence:"Down";enabled:popup.contextEntry!==null || popup.contextAlias!==null;
                onActivated:popup.stepContext(1)}
            Shortcut {sequence:"Up";enabled:popup.contextEntry!==null || popup.contextAlias!==null;
                onActivated:popup.stepContext(-1)}
            Shortcut {sequence:"Return";enabled:popup.contextEntry!==null || popup.contextAlias!==null;
                onActivated:if(popup.contextSelection)popup.activateContext(popup.contextSelection.row,
                    popup.contextSelection)}
        }
        PanelSurface {
            id:contextPanel
            Accessible.role:Accessible.PopupMenu;
            Accessible.name:"Dock options for "+(popup.contextEntry?popup.contextEntry.name:popup.contextAlias?
                    popup.contextAlias.name:"item")
            FontMetrics {id:contextMetrics;font.family:Theme.font;font.pixelSize:13}
            x:controller.vertical?(controller.position==="left"?controller.shelfThickness+20:
                    parent.width-width-controller.shelfThickness-20):Math.max(8,
                Math.min(parent.width-width-8,popup.contextX-width/2));
            y:controller.vertical?Math.max(Theme.barHeight+8,Math.min(parent.height-height-8,popup.contextY-height/2)):
                Math.max(Theme.barHeight+8,parent.height-height-controller.shelfThickness-18)
            width:Math.max(220,Math.min(380,contextItems.model.reduce((w,n)=>Math.max(w,
                        contextMetrics.advanceWidth(n.label)+36),0)));
            height:Math.min(contextColumn.height+16,parent.height-Theme.barHeight-108);radius:Theme.menuRadius;
            color:Theme.colors.background;border.color:Theme.outline
            MouseArea {anchors.fill:parent}
            Flickable {
                id:contextScroll;anchors.fill:parent;anchors.margins:8;contentWidth:width;
                contentHeight:contextColumn.height;clip:true;boundsBehavior:Flickable.StopAtBounds
            Column {
                id:contextColumn;spacing:2
                Repeater {
                    id:contextItems
                    model:popup.contextAlias?[{label:"Open",action:"alias-open"},{label:"Show in Files",action:"alias-reveal"},{label:"Remove from Dock",action:"alias-remove",enabled:!shell.dockPreferencesBusy}]:popup.contextEntry ? [{label:"Open New",action:"new"}].concat(shell.windowsFor(popup.contextEntry).map(w=>({label:(w.minimized?"Minimized — ":"")+(w.title || "Window"),action:"window",win:w}))).concat(!shell.canConfigureDockEntry(popup.contextEntry)?[]:shell.dockPreferencesBusy?[{label:"Saving Dock settings…",enabled:false}]:shell.isDockPinned(popup.contextEntry)?[{label:"Remove from Dock",action:"remove"},{label:"Move Earlier",action:"earlier"},{label:"Move Later",action:"later"}]:[{label:"Keep in Dock",action:"pin"}]).concat([{label:"Close Windows",action:"close",enabled:shell.windowsFor(popup.contextEntry).length>0},{label:"Request Quit",action:"quit",enabled:controller.applicationRunning(popup.contextEntry) && typeof shell.applicationInstanceKey==="function" && !!shell.applicationInstanceKey(popup.contextEntry)}]).concat(shell.canForceQuit(popup.contextEntry)?[{label:"Force Quit…",action:"force-quit"}]:[]) : []
                    AbstractButton {
                        id:contextButton;required property var modelData
                        required property int index
                        property var pressedContext:null
                        property int menuGeneration:0
                        Component.onCompleted:menuGeneration=popup.contextGeneration
                        width:contextPanel.width-16;height:Theme.menuRowHeight;enabled:modelData.enabled!==false
                        leftPadding:10;rightPadding:10;topPadding:0;bottomPadding:0;opacity:enabled?1:.45
                        Accessible.role:Accessible.MenuItem;Accessible.name:modelData.label;
                        Accessible.selected:popup.contextSelected(modelData)
                        onActiveFocusChanged:if(activeFocus){if(popup.contextValid())popup.selectContext(index);
                            else popup.closeContext();}
                        onHoveredChanged:if(hovered)popup.selectContext(index)
                        onPressed:pressedContext=popup.captureContext(modelData,menuGeneration)
                        onCanceled:pressedContext=null
                        onClicked:{const intent=pressedContext || popup.captureContext(modelData,menuGeneration);
                            pressedContext=null;popup.activateContext(intent.row,intent);}
                        contentItem:Text {verticalAlignment:Text.AlignVCenter;textFormat:Text.PlainText;
                            text:contextButton.modelData.label;elide:Text.ElideRight;
                            color:popup.contextSelected(contextButton.modelData)?Theme.colors.selectedText:
                                Theme.colors.text;font.family:Theme.font;font.pixelSize:13;Accessible.ignored:true}
                        background:Rectangle {radius:5;
                            color:popup.contextSelected(contextButton.modelData)?Theme.colors.accent:"transparent"}
                    }
                }
            }
        }
    }
}
