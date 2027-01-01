import QtQuick
import QtQuick.Controls
import QtQuick.Window
import Quickshell
import Quickshell.Io
FloatingWindow {
    id:root
    required property var shell
    title:"Window Overview";visible:false;color:"transparent"
    implicitWidth:880;implicitHeight:560;minimumSize:Qt.size(560,480)
    FontMetrics {id:titleMetrics;font.family:Theme.font;font.pixelSize:Theme.textRole("label")}
    FontMetrics {id:metadataMetrics;font.family:Theme.font;font.pixelSize:Theme.textRole("metadata")}
    FontMetrics {id:captionMetrics;font.family:Theme.font;font.pixelSize:Theme.textRole("caption")}
    readonly property real cardHeight:Math.max(100,13+Math.max(38,Math.ceil(titleMetrics.height*2)+8)+10+
            Math.ceil(metadataMetrics.height)+Math.max(22,Math.ceil(captionMetrics.height)+8)+3)
    property var windows:[]
    property var workspaces:[]
    property var outputs:[]
    property var windowGroups:null
    readonly property var currentWindowGroup:windowGroups && current?windowGroups.groups.find(g=>
            g.members.some(m=>m.id===current.id && m.pid===current.pid)) || null:null
    function captureGroupAction(action,groupId){if(!windowGroups)return null;
        const data={action:"window-groups",groupAction:action,groupId:groupId,groupRevision:windowGroups.revision,
            sessionEpoch:sessionEpoch};if(current){data.id=current.id;data.pid=current.pid;}return data;}
    function groupAction(action,groupId){const data=captureGroupAction(action,groupId);if(data)send(data);}
    property bool autoReorder:true
    property bool removalSupported:false
    property int revision:0
    property string sessionEpoch:""
    property var transferSnapshot:null
    DesktopWindowDrag {id:desktopWindowDrag;owner:root;onCommitsChanged:if(root.visible)root.send({
            action:"status"});onErrorChanged:if(error)root.error=error;
        onBegan:{if(root.shell.groupMembershipDrag)root.shell.groupMembershipDrag.cancel();}}
    function captureDesktopWindow(window){
        if(!transferSnapshot || !window || !window.transfer || busy || content.strip.editing)return null;
        const destinations=workspaces.filter(d=>d.available && d.transfer && (
                d.transfer.workspace===null || d.transfer.workspace!==window.transfer.workspace)).map(d=>d.transfer);
        return {source:window.transfer,snapshot:transferSnapshot,revision:revision,
            sessionEpoch:sessionEpoch,destinations:destinations};
    }
    onRevisionChanged:if(desktopWindowDrag.active && !desktopWindowDrag.valid())desktopWindowDrag.cancel()
    onSessionEpochChanged:if(desktopWindowDrag.active && !desktopWindowDrag.valid())desktopWindowDrag.cancel()
    property string managedDesktopId:""
    onManagedDesktopIdChanged:content.strip.selectedId=managedDesktopId
    property var removalCapture:null
    readonly property var managedDesktop:workspaces.find(item=>item.logicalId===managedDesktopId) || null
    readonly property var removalDestinations:removalCapture?workspaces.filter(item=>item.available &&
            item.outputId===removalCapture.source.outputId && item.logicalId!==removalCapture.source.logicalId):[]
    function captureGroupWindow(window){
        const drag=shell.groupMembershipDrag;
        if(!drag || drag.state.membershipSupported!==true || !window || window.groupSource!==true || !windowGroups ||
                windowGroups.revision!==drag.state.revision || sessionEpoch!==drag.state.epoch)return null;
        const group=windowGroups.groups.find(g=>g.members.some(m=>m.id===window.id && m.pid===window.pid));
        const output=group?(drag.state.outputs || []).find(o=>o.workspace===group.workspace && !o.suspended):null;
        if(!group || !output)return null;
        return {id:window.id,pid:window.pid,sourceGroup:group.id,workspace:group.workspace,
            output:output.name,epoch:sessionEpoch,revision:windowGroups.revision};
    }
    Connections {target:root;function onVisibleChanged(){
            if(!root.visible && root.shell.groupMembershipDrag)root.shell.groupMembershipDrag.cancel();}}
    Connections {target:root.shell.groupMembershipDrag || null;function onCommitsChanged(){
            if(root.visible)root.send({action:"status"});}function onErrorChanged(){
            if(root.shell.groupMembershipDrag.error)root.error=root.shell.groupMembershipDrag.error;}}
    function beginRemoval(){if(!managedDesktop || busy)return;
        removalCapture={source:Object.assign({},managedDesktop),revision:revision,sessionEpoch:sessionEpoch
        };content.removal.destination.currentIndex=0;content.removal.open();}

    property var assignments:({})
    readonly property var assignmentChoices:{
        const choices=[{label:"No assignment",kind:"none",target:null
            },{label:"All desktops on current display",kind:"all",target:null}].concat(workspaces.map(w=>({
                label:"Always on "+(w.label || "Desktop "+w.name),kind:"desktop",target:w.logicalId
                })),outputs.map(o=>({label:"Always on "+o.label,kind:"display",target:o.logicalId})));
        const saved=current?assignments[current.application]:null;
        if(saved && !choices.some(item=>item.kind===saved.kind && item.target===saved.target_id))choices.push({
                label:"Saved assignment · target unavailable",kind:saved.kind,target:saved.target_id});
        return choices;
    }
    readonly property bool overviewActive:content.Window.window?content.Window.window.active:false
    onOverviewActiveChanged:if(!overviewActive){content.strip.cancel();desktopWindowDrag.cancel();}
    property string appFilter:""
    property bool managementExpanded:false
    property string error:""
    property int selected:0
    property double draggedId:0
    onVisibleChanged:{if(visible)fit();else {draggedId=0;activation.stop();
            content.strip.cancel();desktopWindowDrag.cancel();content.removal.close();content.groups.close();}}
    function syncAssignment(){const saved=current?assignments[current.application]:null;
        content.assignmentBox.currentIndex=saved?Math.max(0,
            assignmentChoices.findIndex(item=>item.kind===saved.kind && item.target===saved.target_id)):0;}
    onCurrentChanged:syncAssignment()
    onAssignmentsChanged:syncAssignment()
    function fit(){if(screen){implicitWidth=Math.max(400,Math.min(880,screen.width-32));
            implicitHeight=Math.max(480,Math.min(560,screen.height-130));}}
    readonly property bool busy:worker.running
    property var request:({})
    readonly property var matches:windows.filter(w=>(!appFilter || w.group===appFilter) && (
            w.title+" "+w.app+" "+w.workspace).toLowerCase().includes(content.searchField.text.toLowerCase()))
    readonly property var current:matches[selected] || null
    function show(app) {
        activation.stop();
        draggedId = 0;
        if (visible) {
            visible = false;
            return;
        }
        appFilter = app || "";
        content.searchField.text = "";
        selected = 0;
        shell.claimPopup("");
        visible = true;
        send({
            action: "status"
        });
        Qt.callLater(() => {
            if (content.Window.window)
                content.Window.window.requestActivate();
            content.searchField.forceActiveFocus();
        });
    }
    function showForWindow(id) {
        if (!Number.isSafeInteger(id) || id <= 0)
            return;
        activation.stop();
        appFilter = "";
        content.searchField.text = "";
        draggedId = id;
        selected = -1;
        shell.claimPopup("");
        visible = true;
        send({
            action: "status"
        });
        Qt.callLater(() => {
            if (content.Window.window)
                content.Window.window.requestActivate();
        });
    }
    function send(data) {
        if (desktopWindowDrag.active) {
            desktopWindowDrag.cancel();
            if (data.action !== "status")
                return;
        }
        if (worker.running)
            return;
        request = data;
        error = "";
        worker.running = true;
    }
    function activate() {
        if (!busy && current) {
            visible = false;
            activation.data = {
                action: "focus",
                id: current.id,
                pid: current.pid
            };
            activation.restart();
        }
    }
    function step(delta){draggedId=0;selected=Math.max(0,Math.min(matches.length-1,selected+delta));
        content.cards.positionViewAtIndex(selected,GridView.Contain);}
    Timer {id:activation;property var data;interval:100;onTriggered:{if(root.busy)restart();else root.send(data);}}
    OverviewContent {
        id: content
        overview: root
        desktopWindowDrag: root.dragSession
        activation: root.activationTimer
        titleHeight: titleMetrics.height
    }
    readonly property alias dragSession: desktopWindowDrag
    readonly property alias activationTimer: activation
    Timer {interval:2000;running:root.visible && !desktopWindowDrag.active && !content.strip.editing &&
            !content.removal.opened && !content.groups.opened && !(root.shell.groupMembershipDrag &&
            root.shell.groupMembershipDrag.active);repeat:true;onTriggered:root.send({action:"status"})}
    Process {id:worker;stdinEnabled:true
        command:["lumen-window-overview"]
        onStarted:write(JSON.stringify(root.request)+"\n")
        stdout:StdioCollector {onStreamFinished:{try{const data=JSON.parse(text);root.error=data.error || "";
                if(data.created)root.managedDesktopId=data.created.logicalId;if(data.windows){
                const selectedId=root.draggedId || (root.current?root.current.id:0);root.windows=data.windows;
                root.windowGroups=data.windowGroups || null;root.transferSnapshot=data.transferSnapshot || null;
                const index=root.matches.findIndex(w=>w.id===selectedId);root.selected=root.draggedId?index:Math.max(0,
                index);if(root.draggedId && index<0)root.error="The dragged window is no longer available";
                root.workspaces=data.workspaces;root.outputs=data.outputs;
                root.removalSupported=!!(data.capabilities || {}).desktop_removal;
                root.revision=data.revision;root.sessionEpoch=data.sessionEpoch;
                    if(!root.workspaces.some(item=>item.logicalId===root.managedDesktopId)){
                        const chosen=root.workspaces.find(item=>item.focused) || root.workspaces[0];
                        root.managedDesktopId=chosen?chosen.logicalId:"";}
                    content.desktopChoice.currentIndex=Math.max(0,
                        content.desktopChoice.model.findIndex(item=>item.logicalId===root.managedDesktopId));
                    root.autoReorder=data.autoReorder;root.assignments=data.assignments;
                    root.selected=Math.min(root.selected,Math.max(0,root.matches.length-1));
                    }}catch(e){root.error="Unable to read desktop windows";}}}
        onExited:if(root.request.action!=="status" && root.visible)Qt.callLater(()=>root.send({action:"status"}))
    }
}
