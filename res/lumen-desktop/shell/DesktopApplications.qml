import QtQuick
import Quickshell
import Quickshell.Io
import Quickshell.Wayland
import "ReferenceDock.js" as ReferenceDock
import "DockModel.js" as DockModel
import "DockInteraction.js" as DockInteraction
import "AppSwitcherModel.js" as SwitcherModel

DesktopWindows {
    id: root
    ApplicationLifecycleState {id:_applicationLifecycle;onResultReady:result=>{root.applicationCommandError=result.error || "";}onNativeFocusResult:result=>{if(result.error)root.reportApplicationError(result.error);root.nativeFocusResult(result);}}
    signal nativeFocusResult(var result)
    readonly property bool nativeWindowCoverageComplete:applicationLifecycle.nativeCoverageComplete
    readonly property var nativeWindowCaptures:applicationLifecycle.nativeWindows
    readonly property var nativeWindowObservation:applicationLifecycle.nativeObservation
    readonly property var nativeFocusedCapture:applicationLifecycle.nativeFocused
    readonly property bool nativeCommitBlocked:applicationLifecycle.nativeRetiring
    function focusCapturedNative(capture,initialFocus,inventoryWitness){return applicationLifecycle.focusNative(capture,initialFocus,Theme.preferences.switchToAppSpace!==false,inventoryWitness);}
    property string applicationCommandError:""
    onApplicationCommandErrorChanged:if(applicationCommandError)applicationCommandTimer.restart()
    function reportApplicationError(message){applicationCommandError=message;applicationCommandTimer.restart();}
    Timer {id:applicationCommandTimer;interval:8000;onTriggered:root.applicationCommandError=""}
    readonly property var runningApplications:applicationLifecycle.applications.filter(app=>!DockModel.portalHelper(app.appId))
    function runningFor(entry){return !!entry && (root.windowsFor(entry).length>0 || runningApplications.some(app=>{const candidate=root.entryFor({appId:app.appId,title:""});return candidate && candidate.id===entry.id;}));}
    function applicationInstanceKey(entry){let ids=[];for(const app of runningApplications){const candidate=root.entryFor({appId:app.appId,title:""});if(candidate && candidate.id===entry.id)ids=ids.concat(app.instanceIds || []);}return ids.sort().join(":");}
    function quitApplication(entry,expectedInstances){if(expectedInstances!==undefined && expectedInstances!==applicationInstanceKey(entry)){applicationCommandError="The application changed. Select it again before requesting Quit.";return;}const app=runningApplications.find(app=>{const candidate=root.entryFor({appId:app.appId,title:""});return candidate && candidate.id===entry.id;});if(!app || !applicationLifecycle.quit(app.appId,app.instanceIds))applicationCommandError="Use the application’s own Quit command. Cooperative Quit is unavailable.";}
    property var windowCreationOrder:[]
    property var windows: ToplevelManager.toplevels.values
    onWindowsChanged:windowCreationOrder=SwitcherModel.creationOrder(windowCreationOrder,windows)
    function windowIdentity(window){const entry=root.entryFor(window);return entry?entry.id:window.appId;}
    function cycleAppWindow(direction){
        const selected=SwitcherModel.cycleWindow(windowCreationOrder,windows,active,windowIdentity,direction==="previous"?-1:1);
        if(selected)root.focusWindow(selected);
    }
    property var active: ToplevelManager.activeToplevel
    property var activationHistory: []
    property var applicationActivationHistory:[]
    property string applicationHistoryEpoch:""
    property var applicationHistoryInstances:Object.create(null)
    // Live object witnesses cover focus observed before the native observer responds.
    // These references never leave this shell process.
    property var applicationHistoryWindows:Object.create(null)
    function recoverApplicationOrder(){
        if(!applicationLifecycle.available || !applicationLifecycle.sessionEpoch)return;
        const instances=Object.create(null);
        for(const app of runningApplications){
            const entry=root.entryFor({appId:app.appId,title:""}),id=entry?entry.id:app.appId;
            if(!Array.isArray(instances[id]))instances[id]=[];
            for(const instance of app.instanceIds || [])if(!instances[id].includes(instance))instances[id].push(instance);
        }
        const recovered=applicationLifecycle.activationHistory.map(appId=>{const entry=root.entryFor({appId:appId,title:""});return entry?entry.id:appId;});
        const current=active && windows.includes(active)?windowIdentity(active):"";
        const liveLocal=Object.keys(applicationHistoryWindows).filter(id=>(applicationHistoryWindows[id] || []).some(window=>windows.includes(window)));
        applicationActivationHistory=SwitcherModel.recoverApplicationOrder(applicationActivationHistory,recovered,current,{previous:applicationHistoryInstances,current:instances,changedEpoch:!!applicationHistoryEpoch && applicationHistoryEpoch!==applicationLifecycle.sessionEpoch,liveLocal:liveLocal});
        applicationHistoryInstances=instances;applicationHistoryEpoch=applicationLifecycle.sessionEpoch;
    }
    Connections {target:applicationLifecycle
        function onActivationHistoryChanged(){Qt.callLater(root.recoverApplicationOrder);}
        function onApplicationsChanged(){Qt.callLater(root.recoverApplicationOrder);}
        function onSessionEpochChanged(){Qt.callLater(root.recoverApplicationOrder);}
        function onAvailableChanged(){Qt.callLater(root.recoverApplicationOrder);}
    }
    onActiveChanged: {
        if(active && root.focusFallback.running && (active===root.focusFallback.targetWindow || active!==root.focusFallback.initialWindow))root.focusFallback.stop();
        ownedAssociationTimer.restart();
        const witnesses=Object.create(null);
        for(const id of Object.keys(applicationHistoryWindows)){
            const live=applicationHistoryWindows[id].filter(window=>windows.includes(window));
            if(live.length)witnesses[id]=live;
        }
        if(active && windows.includes(active)){
            const id=windowIdentity(active);
            witnesses[id]=[active].concat((witnesses[id] || []).filter(window=>window!==active));
        }
        applicationHistoryWindows=witnesses;
        if (active) {activationHistory=[active].concat(activationHistory.filter(w=>w!==active && windows.includes(w)));const recent=root.entryFor(active);const identity=recent?recent.id:active.appId;if(identity)applicationActivationHistory=[identity].concat(applicationActivationHistory.filter(id=>id!==identity)).slice(0,512);if(recent)recentAppIds=[recent.id].concat(recentAppIds.filter(id=>!DockModel.sameEntry(id,recent.id))).slice(0,12);}
    }
    ApplicationEntriesState { id: _applicationEntries }
    readonly property var entries: applicationEntries.entries
    property var runningExtras: {
        let result = [];
        for (const w of windows) {
            const e = root.entryFor(w);
            if (e && !result.some(x => x.id === e.id)) result.push(e);
        }
        for(const app of runningApplications){const e=root.entryFor({appId:app.appId,title:""});if(e && !result.some(x=>x.id===e.id))result.push(e);}
        return result;
    }
    MinimizedWindowState {id:_minimizedWindows;enabled:Theme.preferences.dockMinimizeDestination==="windows";windows:root.windows;entryForWindow:window=>root.entryFor(window)}
    property var dockApps: referenceDock.filter(item=>item.action!=="minimized-window" && item.entry).map(item=>item.entry)
    property var recentAppIds:[]
    readonly property var recentApps:recentAppIds.map(id=>entries.find(entry=>DockModel.sameEntry(id,entry.id))).filter(Boolean)
    readonly property bool dockPreferencesBusy:settingsState.applying
    readonly property var configuredDockPins:DockModel.configuredPins(ReferenceDock.items,entries,Theme.preferences.dockPins)
    property var referenceDock: DockModel.build(ReferenceDock.items,entries,runningExtras,{pins:Theme.preferences.dockPins,recent:recentApps,showRecent:Theme.preferences.dockRecentApps!==false,folders:Theme.preferences.dockFolders,files:Theme.preferences.dockFiles,minimized:Theme.preferences.dockMinimizeDestination==="windows"?minimizedWindows.items:[]})
    function canConfigureDockEntry(entry){return !DockModel.sameEntry(entry.id,"lumen-files");}
    function isDockPinned(entry){return configuredDockPins.some(id=>DockModel.sameEntry(id,entry.id));}
    function updateDockPin(entry,action){if(!dockPreferencesBusy)settingsState.setPreference("dockPins",DockModel.updatePins(configuredDockPins,entry.id,action));}
    function reorderDockPin(source,target){if(!dockPreferencesBusy)settingsState.setPreference("dockPins",DockModel.movePin(configuredDockPins,source.id,target.id));}
    function updateFolderStack(path,patch){
        const folders=Theme.preferences.dockFolders || [];
        if(folders.some(folder=>folder.path===path))settingsState.setPreference("dockFolders",folders.map(folder=>folder.path===path?Object.assign({},folder,patch):folder));
    }
    function removeDockAlias(item){
        if(dockPreferencesBusy)return;
        if(item.action==="file")settingsState.setPreference("dockFiles",(Theme.preferences.dockFiles || []).filter(path=>path!==item.path));
        else if(item.action==="folder")settingsState.setPreference("dockFolders",(Theme.preferences.dockFolders || []).filter(folder=>folder.path!==item.folder.path));
    }
    function revealDockAlias(item){if(item.action==="folder")openFiles(item.folder.path);else {if(!ensureFilesWindow())return;filesState.nextSelection=item.path;openFiles(item.path.slice(0,item.path.lastIndexOf("/")) || "/");}}
    property string aliasError:""
    function openFileAlias(path){if(fileAliasWorker.running){aliasError="Wait for the current file to open";aliasErrorTimer.restart();return;}aliasError="";fileAliasWorker.command=["lumen-file-alias",path];fileAliasWorker.running=true;}
    Timer {id:aliasErrorTimer;interval:6000;onTriggered:root.aliasError=""}
    Process {id:fileAliasWorker;property bool received:false;onRunningChanged:if(running)received=false
        stdout:StdioCollector {onStreamFinished:{try{const result=JSON.parse(text);fileAliasWorker.received=true;root.aliasError=result.error || "";}catch(error){root.aliasError="The file alias could not be opened";}aliasErrorTimer.restart();}}
        onExited:(code,status)=>{if(!received){root.aliasError="The file alias service is unavailable";aliasErrorTimer.restart();}}
    }
    function dockWindows(item) { if(item.action==="minimized-window")return minimizedWindows.valid(item)?[item.window]:[];if(item.action==="calendar")return windows.filter(w=>w.appId==="org.quickshell" && w.title==="Calendar");if(item.action==="files")return windows.filter(w=>w.appId==="org.quickshell" && w.title.startsWith("Files"));if(item.action==="settings")return windows.filter(w=>w.appId==="org.quickshell" && w.title==="System Settings");return item.entry ? root.windowsFor(item.entry) : []; }
    function dockLabel(item) { if(item.action==="minimized-window")return item.name;return item.entry ? root.appLabel(item.entry) : item.name; }
    function activateDock(item, newWindow, outputName, modifiers) {
        if (!item) return;
        if(item.action==="minimized-window"){if(!minimizedWindows.activate(item)){applicationCommandError="That minimized window is no longer available.";applicationCommandTimer.restart();}return;}
        if (item.entry) {
            if (!activateWithModifiers(item, modifiers)) root.activate(item.entry, newWindow);
            return;
        }
        if (item.action === "file") { openFileAlias(item.path); return; }
        if (item.action === "folder") {
            downloadsStack.get()?.show(item.folder.path,outputName || preferredOutput(),item.folder);
            return;
        }
        if (item.key === "downloads") {
            downloadsStack.get()?.show(Quickshell.env("HOME")+"/Downloads",outputName || preferredOutput());
            return;
        }
        if (item.key === "trash") { openFiles("trash:"); return; }
        if (item.action === "launcher") showMenu("Launcher",outputName);
        if (item.action === "calendar") openCalendar();
        if (["files","settings"].includes(item.action))
            showMenu(item.action === "files" ? "Files" : "Settings",outputName);
    }
    function activateWithModifiers(item, modifiers) {
        if (!modifiers || !(modifiers & Qt.AltModifier) || (modifiers & Qt.GroupSwitchModifier)) return false;
        const matches=root.windowsFor(item.entry);
        const hideOthers=!!(modifiers & Qt.MetaModifier);
        if (matches.length && (hideOthers || matches.includes(active)) && Quickshell.env("SWAYSOCK")) {
            const command=["lumen-focus-window",matches[0].appId,"","--activate-titles",JSON.stringify(matches.map(w=>w.title)),"--app-action",hideOthers?"hide-others":"hide"];
            if (Theme.preferences.switchToAppSpace===false) command.push("--no-switch-space");
            const previous=activationHistory.find(w=>!matches.includes(w) && windows.includes(w));
            if (!hideOthers && previous) command.push("--previous-app",previous.appId,"--previous-title",previous.title);
            Quickshell.execDetached(command);
            return true;
        }
        return false;
    }
    readonly property alias applicationLifecycle: _applicationLifecycle
    readonly property alias minimizedWindows: _minimizedWindows
    readonly property alias applicationEntries: _applicationEntries
}
