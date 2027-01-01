import QtQuick
import Quickshell
import Quickshell.Io
import Quickshell.Wayland
import "ReferenceDock.js" as ReferenceDock
import "DockModel.js" as DockModel
import "DockInteraction.js" as DockInteraction
import "AppSwitcherModel.js" as SwitcherModel

DesktopApplications {
    id: root
    property var shortNames: ({"lumen-character-viewer":"Emoji & Symbols",
            "codex-desktop":"Codex", "brave-browser":"Brave", "foot":"Terminal",
            "writer":"Writer", "calc":"Calc", "impress":"Impress", "gimp":"GIMP", "org.gnome.Evince":"Preview"})
    property string activeName: active ? (entryFor(active) ? (shortNames[entryFor(active).id] ||
                entryFor(active).name) : nameForAppId(active.appId,active.title)) : "Desktop"
    function nameForAppId(appId,title) {
        const dialog=SwitcherModel.dialogLabel(appId,title);
        if(dialog)return dialog;
        if(["org.remmina.Remmina","remmina"].includes(appId))return "Remote Desktop";
        if(appId==="org.quickshell" && title.startsWith("Files"))return "Files";
        if(appId==="org.quickshell")return ["Files","System Settings","Calendar","Text Tools","Window Overview",
            "Quick Look"].includes(title)?title:"Desktop";
        if (!appId || appId === "Desktop") return "Desktop";
        const entry = entryFor({appId:appId});
        return entry ? (shortNames[entry.id] || entry.name) : appId;
    }
    function dockIcon(entry) {
        if (["xfreerdp","lumen-remote-desktop"].includes(entry.id))
            return Qt.resolvedUrl("dock-icons/lumen-remote-desktop.svg");
        return (DockModel.useNativeIcon(entry.icon) && Quickshell.iconPath(entry.icon,true)) ||
            Qt.resolvedUrl("icons/application.svg");
    }
    property bool hudVisible: false
    property string hudOutput: ""
    Timer {id:hudTimer;interval:1400;onTriggered:root.hudVisible=false}
    function audioKey(action) {
        if(action!=="up" && action!=="down" && action!=="mute")return;
        if(action==="mute")audio.toggleMute();
        else {audio.setVolume(audio.level+(action==="up"?0.05:-0.05));}
        hudOutput=preferredOutput();hudVisible=true;hudTimer.restart();
    }
    property alias audioState: audio
    readonly property string volume: audio.volume
    function setVolume(value) { audio.setVolume(value); }
    function editVolume(editing) { audio.editing = editing; }
    AudioState { id: audio }
    property alias systemState: controls
    SystemState {id:controls}
    // Poll once after the menu bar presents its first frame. Hidden bars
    // and sessions without an output still need the initial status.
    property bool statusStarted: false
    function startStatus() {
        if (statusStarted) return;
        statusStarted = true;
        controls.refresh();
        controls.refreshInternet(false);
        root.vpnState.refresh();
    }
    Timer { interval: 1000; running: !root.statusStarted; onTriggered: root.startStatus() }
    CaptureState {id:captureState}
    property alias capture:captureState
    property alias search: searchState
    SearchState {id:searchState;active:Object.values(root.bars).some(b=>b && b.menu==="Launcher") &&
            !(Theme.searchPreferences.disabledProviders || []).includes("files")}
    property alias notifications:notificationState
    NotificationState {id:notificationState;shell:root}
    function entryFor(w) {
        if (!w || SwitcherModel.dialogLabel(w.appId,w.title)) return null;
        const owned=ownedAssociation(w);
        if(owned)return DesktopEntries.byId(owned.applicationId);
        if((w.appId==="org.quickshell" && w.title==="Remote Desktop") || ["org.remmina.Remmina",
                "remmina"].includes(w.appId))return DesktopEntries.byId("xfreerdp") || DesktopEntries.byId("lumen-remote-desktop");
        if(w.appId==="org.quickshell" && w.title.startsWith("Files"))return DesktopEntries.byId("lumen-files");
        if(w.appId==="org.quickshell" && w.title==="Calendar")return DesktopEntries.byId("lumen-calendar-app");
        if(w.appId==="org.quickshell" && w.title==="System Settings")return DesktopEntries.byId(
            "lumen-system-settings");
        // Transient shell surfaces such as Desktop authentication have no app identity.
        if (w.appId === "org.quickshell") return null;
        // StartupWMClass is often different from the desktop filename.
        const match = entries.find(e => e.startupClass && e.startupClass.toLowerCase() === w.appId.toLowerCase());
        return match || DesktopEntries.heuristicLookup(w.appId);
    }
    function ownedAssociation(w) {
        return ownedToplevelAssociations.find(item=>item.toplevel===w && item.window
            && item.window.visible && item.main && item.main.visible);
    }
    function windowsFor(entry) { return windows.filter(w => { const e = entryFor(w);
                return e && e.id === entry.id; }); }
    function focusOwnedWindow(title){ownedFocus.title=title;ownedFocus.epoch=focusEpoch;ownedFocus.restart();}
    Timer {id:ownedFocus;property string title;property int epoch;
        interval:100;onTriggered:{if(epoch!==root.focusEpoch)return;
            const window=root.windows.find(w=>w.appId==="org.quickshell" && w.title===title);
            if(window)root.focusWindow(window);}}
    function windowAction(window, action) {
        if (!window) return;
        if (action==="close") {window.close();return;}
        if (Theme.nativeWindowActions) Quickshell.execDetached(["lumen-focus-window",window.appId,window.title,
                "--action",action]);
        else if(action==="fullscreen") window.fullscreen=!window.fullscreen;
        else if(action==="minimize") window.minimized=true;
        else if(action==="fill") window.maximized=!window.maximized;
    }
    function focusWindow(window) {
        if (!window) return;
        window.activate();
        focusFallback.targetWindow=window;focusFallback.initialWindow=active || activationHistory[0] || null;
        focusFallback.epoch=focusEpoch;focusFallback.restart();
    }
    readonly property alias focusFallback: fallbackTimer
    Timer {id:fallbackTimer;property var targetWindow;property var initialWindow;property int epoch;interval:160;
        onTriggered:if(epoch===root.focusEpoch && targetWindow && root.windows.includes(targetWindow) &&
            !targetWindow.activated && Quickshell.env("SWAYSOCK"))Quickshell.execDetached(["lumen-focus-window",
            targetWindow.appId,targetWindow.title])}
    function activate(entry, newWindow) {
        const matches = windowsFor(entry);
        if (newWindow || !matches.length) {
            if(entry.id==="lumen-files"){if(newWindow)newFilesWindow("");else openFiles("");return;}
            if(entry.id==="lumen-system-settings"){openSettings("");return;}
            if(entry.id==="lumen-calendar-app"){openCalendar();return;}
        }
        if (!newWindow && matches.length) {
            const ordered=activationHistory.filter(w=>matches.includes(w)).concat(
                matches.filter(w=>!activationHistory.includes(w)));
            if (Quickshell.env("SWAYSOCK")) {
                const command=["lumen-focus-window",ordered[0].appId,"","--activate-titles",
                    JSON.stringify(ordered.map(w=>w.title))];
                if (Theme.preferences.switchToAppSpace===false) command.push("--no-switch-space");
                Quickshell.execDetached(command);
            } else focusWindow(DockInteraction.activationWindow(matches,active,activationHistory));
        } else AppLaunch.runEntry(entry, newWindow);
    }
    function appLabel(entry) { return shortNames[entry.id] || entry.name; }
    function appIcon(entry) {
        const item = referenceDock.find(i => i.entry && i.entry.id === entry.id);
        return item && item.image ? Qt.resolvedUrl("reference-icons/"+item.image) :
            dockIcon(entry);
    }
    function launchApps() { showMenu("Launcher"); }
    readonly property var currentDate: clock.date
    SystemClock { id: clock; precision: Theme.menuBarPreferences.showSeconds ? SystemClock.Seconds : SystemClock.Minutes
    }
    DesktopStatus { id: statusReader; desktop: root }
    IpcHandler {
        function screenSaver(action:string):string {if(action==="preview")root.previewScreenSaver();
            else if(action==="dismiss")root.saverController.dismiss();
            return JSON.stringify({showing:root.saverController.showing,
                reason:root.saverController.reason,permitted:root.saverPreferences.permitted});}
        function showDesktop():string {return root.revealDesktop();}
        function windowLayout():void {root.openWindowLayout();}
        function remoteDesktop():void {root.openRemoteDesktop();}
        function calendar():void {root.openCalendar();}
        target: "desktop"
        function status(): string { return statusReader.status(); }
        function activate(id: string): string { const e=DesktopEntries.byId(id);
            if (!e) return "missing"; root.activate(e,false); return "requested"; }
        function menu(name: string): void { root.showMenu(name); }
        function layout():string {return JSON.stringify(Object.values(root.bars).filter(
                b=>b && typeof b.popupLayout==="function").map(b=>b.popupLayout()));}
        function menuOn(name:string, outputName:string):void {root.showMenu(name,outputName);}
        function audioKey(action:string):void {root.audioKey(action);}
        function controlsStatus(): string { return statusReader.controlsStatus(); }
        function windowLayoutStatus():string {return JSON.stringify(root.windowLayoutMenu.captureStatus());}
        function notificationCentre(action:string):void {
            if(!["open","close","toggle"].includes(action))return;
            const name=root.preferredOutput(),bar=root.bars[name];if(!bar)return;
            if(action==="close" || (action==="toggle" && bar.menu==="Date")){if(bar.menu==="Date")bar.menu="";}
            else if(bar.menu!=="Date")root.showMenu("Date",name);
        }
        function menuLayoutStatus():string {
            return JSON.stringify(Object.values(root.bars).map(b=>b.menuLayoutStatus()));}
        function desktopWidgetStatus(): string { return statusReader.desktopWidgetStatus(); }
        function notificationStatus(): string { return statusReader.notificationStatus(); }
        function toggleFocus():void {notificationState.command({action:"dnd"});}
        function searchStatus(): string { return statusReader.searchStatus(); }
        function files(path:string):void {root.openFiles(path);}
        function filesNew(path:string):void {root.newFilesWindow(path);}
        function textToolsStatus(): string { return statusReader.textToolsStatus(); }
        function textTools():void {root.openTextTools();}
        function recognizeImage(path:string):void {root.claimPopup("");const window=root.quickLook.get();
            if(!window)return;window.show(path,null);window.recognizeOnLoad=true;root.focusOwnedWindow("Quick Look");}
        function folderStackStatus(): string { return statusReader.folderStackStatus(); }
        function focusDock():void {root.requestDockFocus(root.displaySpaces.dockOutput(root.preferredOutput()));}
        function cycleWindow(direction:string):void {
            if(["next","previous"].includes(direction))root.cycleAppWindow(direction);}
        function appSwitcher(action:string):string {root.appSwitcherCommand(action);
            return root.applicationSwitcher.status();}
        function windowGroups():void {root.openGroupSelector();}
        function windowGroupStatus(): string { return statusReader.windowGroupStatus(); }
        function overview(sameApp:bool):void {root.openOverview(sameApp);}
        function quickLookStatus(): string { return statusReader.quickLookStatus(); }
        function overviewStatus(): string { return statusReader.overviewStatus(); }
        function filesStatus(): string { return statusReader.filesStatus(); }
        function settings(page:string):void {root.openSettings(page);}
        function settingsStatus(): string { return statusReader.settingsStatus(); }
        function launcher(): void { root.launchApps(); }
    }
    Variants {
        model: Quickshell.screens
        DesktopOutput {desktop:root}
    }
}
