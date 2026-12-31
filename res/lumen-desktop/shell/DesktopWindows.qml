import QtQuick
import Quickshell
import Quickshell.Io
import Quickshell.Wayland

ShellRoot {
    id: root
    ScreenSaverState {id:_saverPreferences;active:true}
    property alias screenSaverPreferences:_saverPreferences
    ScreenSaverController {id:_saverController;state:saverPreferences}
    function previewScreenSaver(){claimPopup("");return saverController.start(true);}
    signal requestMenu(string name, string outputName)
    signal requestDockFocus(string outputName)
    signal dismissPopups(string owner)
    MenuVisibilityState {id:menuVisibilityState}
    property alias menuVisibility:menuVisibilityState
    ShortcutState {id:shortcutState}
    property string previousShortcutLayoutGeneration:""
    Connections {
        target:shortcutState
        function onLayoutGenerationChanged(){
            const next=shortcutState.layoutGeneration;
            if(next!==root.previousShortcutLayoutGeneration && applicationSwitcher.visible)root.appSwitcherCommand(
                "cancel");
            root.previousShortcutLayoutGeneration=next;
        }
    }
    DisplaySpacesState {id:displaySpaceState}
    property alias displaySpaces:displaySpaceState
    property alias shortcuts:shortcutState
    property var bars: ({})
    property string popupOwner: ""
    property alias exportedMenu: exported
    NativeFileDragState {id:nativeFileDragState}
    readonly property bool nativeFileDragActive:nativeFileDragState.active
    readonly property bool nativeFileDragAvailable:nativeFileDragState.available
    property var widgetSurfaces:({})
    property alias widgets:_widgetState
    WidgetState {id:_widgetState}
    GlobalMenu { id:exported; shell:root; holdDisplay:root.popupOwner!=="" && root.popupOwner!=="exported" }
    property int focusEpoch:0
    function claimPopup(owner) { TooltipCoordinator.dismiss(); ++focusEpoch;popupOwner=owner; dismissPopups(owner); }
    Connections {target:Quickshell; function onScreensChanged() {
        const names=Quickshell.screens.map(s=>s.name);
        if((root.popupOwner.startsWith("bar:") || root.popupOwner.startsWith("dock:")) &&
                !names.includes(root.popupOwner.substring(root.popupOwner.indexOf(":")+1)))root.claimPopup("");
        if(exported.path.length && (!exported.output || !names.includes(exported.output.name)))root.claimPopup("");
    }}
    function preferredOutput() { return exported.state.outputName || (Quickshell.screens.length?
                Quickshell.screens[0].name:""); }
    function showMenu(name, outputName) { if(name==="Settings"){openSettings("");return;}
        if(name==="Files"){openFiles("");return;} requestMenu(name,outputName || preferredOutput()); }
    DeferredWindow {id:_remoteDesktopWindow;source:Qt.resolvedUrl("RemoteDesktopWindow.qml");
        initialProperties:({shell:root});onFailed:message=>root.reportApplicationError(message)}
    function openRemoteDesktop(){remoteDesktopWindow.get()?.show();root.focusOwnedWindow("Remote Desktop");}
    WindowLayoutMenu {id:_windowLayoutMenu;shell:root}
    DeferredWindow {id:windowPairPicker;source:Qt.resolvedUrl("WindowPairPicker.qml");initialProperties:({shell:root});
        onFailed:message=>root.reportApplicationError(message)}
    function pairWindow(id,side){windowPairPicker.get()?.open(id,side);}
    readonly property bool nativeShowDesktop:windowLayoutMenu.showDesktopSupported
    function revealDesktop() {
        if(!nativeShowDesktop)return "unsupported";
        claimPopup("");
        Quickshell.execDetached(["swaymsg","lumen_window show-desktop"]);
        return "requested";
    }
    function openWindowLayout() {
        const state=exported.latestState || exported.state;
        const id=state.windowId;
        if(!Number.isSafeInteger(id) || id<=0)return;
        const output=Quickshell.screens.find(s=>s.name===preferredOutput()) || Quickshell.screens[0];
        if(!output)return;
        windowLayoutMenu.event(JSON.stringify({lumen_layout:1,id:id,x:output.x+Math.min(180,output.width/2),
                    y:output.y+Theme.barHeight}));
        windowLayoutMenu.open();
    }
    SessionOptions {id:sessionOptions;lifecycle:root.applicationLifecycle}
    DeferredWindow {id:_helpWindow;source:Qt.resolvedUrl("HelpWindow.qml");initialProperties:({shell:root});
        onFailed:message=>root.reportApplicationError(message)}
    function sessionAction(action){claimPopup("");sessionOptions.show(action);root.focusOwnedWindow("Session Options");}
    function openHelp(){claimPopup("");helpWindow.get()?.show();root.focusOwnedWindow("Desktop Help");}
    DeferredWindow {id:_downloadsStack;source:Qt.resolvedUrl("FolderStack.qml");initialProperties:({shell:root});
        onFailed:message=>root.reportApplicationError(message)}
    OwnedWindowContext {id:ownedWindowContext}
    property alias ownedContext:ownedWindowContext
    property var ownedToplevelAssociations:[]
    function observeOwnedToplevel(){
        const context=ownedWindowContext;
        const key=context.keyWindow;
        if(!key || !context.mainWindow || !root.active || root.active.appId!=="org.quickshell" ||
                root.active.title!==key.title)return;
        const keyActive=context.keyRole==="main"?key.selectionActive:key.keyActive;
        if(!keyActive)return;
        ownedToplevelAssociations=ownedToplevelAssociations.filter(item=>root.windows.includes(item.toplevel) &&
                item.toplevel!==root.active && item.window && item.window.visible).concat(
            [{toplevel:root.active,window:key,main:context.mainWindow,applicationId:context.applicationId}]);
    }
    Timer {id:_ownedAssociationTimer;interval:0;onTriggered:root.observeOwnedToplevel()}
    Connections {target:ownedWindowContext;function onRevisionChanged(){ownedAssociationTimer.restart();}}

    DeferredWindow {id:_quickLook;source:Qt.resolvedUrl("QuickLookWindow.qml");initialProperties:({});
        onFailed:message=>root.reportApplicationError(message)}
    readonly property var quickLookWindow:quickLook.item
    function openQuickLook(path,owner){quickLook.get()?.show(path,owner);}
    DeferredWindow {id:_textTools;source:Qt.resolvedUrl("TextToolsWindow.qml");initialProperties:({shell:root});
        onFailed:message=>root.reportApplicationError(message)}
    readonly property var textToolsWindow:textTools.item
    AppSwitcher {id:_applicationSwitcher;shell:root}
    DeferredWindow {id:forceQuitDialog;source:Qt.resolvedUrl("ForceQuitDialog.qml");initialProperties:({shell:root});
        onFailed:message=>root.reportApplicationError(message)}
    function canForceQuit(entry){const matches=root.windowsFor(entry);
        return matches.length>0 && matches.every(window=>window.appId!=="org.quickshell");}
    function forceQuit(entry){forceQuitDialog.get()?.show(root.appLabel(entry),
            root.windowsFor(entry).map(window=>({appId:window.appId,title:window.title || ""})));}
    WindowGroupState {id:_windowGroupState}
    readonly property var windowGroupPresentation:windowGroupState.state
    readonly property string windowGroupPresentationError:windowGroupState.presentationError
    function retryGroupPresentation(){windowGroupState.retryPresentation();}
    GroupMembershipDrag {id:membershipDrag;shell:root;service:windowGroupState}
    property alias groupMembershipDrag:membershipDrag
    signal requestGroupSelector(string name)
    property var groupSurfaces:({})
    function openGroupSelector(){const name=windowGroupState.state.focusedOutput || "";
        if(name)requestGroupSelector(name);}
    DeferredWindow {id:_overview;source:Qt.resolvedUrl("WindowOverview.qml");initialProperties:({shell:root});
        onFailed:message=>root.reportApplicationError(message)}
    readonly property var overviewWindow:overview.item
    function openTextTools(){textTools.get()?.show();root.focusOwnedWindow("Text Tools");}
    function appSwitcherCommand(action){applicationSwitcher.command(action);}
    function dragOverview(id){if(Number.isSafeInteger(id) && id>0)overview.get()?.showForWindow(id);}
    function openOverview(sameApp){const window=overview.get();if(!window)return;window.show(sameApp && root.active?(root.active.appId==="org.quickshell"?(root.active.title.startsWith("Files")?"Files":root.active.title):root.active.appId):"");if(window.visible)root.focusOwnedWindow("Window Overview");}
    DeferredWindow {id:_calendarWindow;source:Qt.resolvedUrl("CalendarWindow.qml");initialProperties:({shell:root});
        onFailed:message=>root.reportApplicationError(message)}
    function openCalendar(){calendarWindow.get()?.open();}
    function openCalendarAt(day,event){calendarWindow.get()?.openAt(day,event);}
    function openSettings(page) { claimPopup("");settingsWindow.get()?.openPage(page);
        root.focusOwnedWindow("System Settings"); }
    property alias vpn:_vpnState
    VpnState {id:_vpnState}
    SettingsState {id:_settingsState;active:!!settingsWindow.item && settingsWindow.item.visible}
    DeferredWindow {id:_settingsWindow;source:Qt.resolvedUrl("SettingsWindow.qml");
        initialProperties:({shell:root,service:settingsState});onFailed:message=>root.reportApplicationError(message)}
    function ensureFilesWindow(){if(!filesWindow)filesWindow=primaryFiles.get()?.window;return filesWindow;}
    function openFiles(path,expectedFacts) {claimPopup("");ensureFilesWindow()?.openPath(path,expectedFacts);}
    property var filesWindow:null
    readonly property var filesState:filesWindow?filesWindow.service:null
    property var filesInstances:[]
    DeferredWindow {id:_primaryFiles;source:Qt.resolvedUrl("FilesInstance.qml");initialProperties:({shell:root});
        onFailed:message=>root.reportApplicationError(message)}
    property var filesFactory:null
    function newFilesWindow(path){
        let instance=filesInstances.find(i=>!i.window.visible && !i.window.minimized);
        if(!instance){
            if(!filesFactory)filesFactory=Qt.createComponent(Qt.resolvedUrl("FilesInstance.qml"));
            if(filesFactory.status!==Component.Ready){root.reportApplicationError("Files could not be opened.");return;}
            instance=filesFactory.createObject(root,{shell:root});
            if(!instance){root.reportApplicationError("Files could not be opened.");return;}
            instance.window.windowNumber=filesInstances.length+2;filesInstances=filesInstances.concat([instance]);
        }
        filesWindow=instance.window;filesWindow.openPath(path || filesState.path);
    }
    function activeFiles(window){filesWindow=window;}

    function filesItems(menu) {
        if(!filesWindow)return null;
        const selected=!!filesWindow && !!filesWindow.current,ready=!filesState.busy;
        const item=(label,action,enabled=true)=>({label:label,action:enabled && ready?"files:"+action:""});
        if(menu==="File")return [item("Open","open",selected),item("Get Info","info",selected),
            item("New Window","new-window"),item("New Tab","new-tab"),item("New Folder…","mkdir",filesState.writable),
            item("Rename…","rename",selected),item("Move to Trash…","trash",selected)];
        if(menu==="Edit")return [item("Cut","cut",selected),item("Copy","copy",selected),
            item("Paste","paste",filesState.writable),item(filesState.undoLabel || "Undo Last Move","undo",
                filesState.canUndo)];
        if(menu==="View")return [item("as Icons","grid"),item("as List","list"),item(filesWindow && filesWindow.previewOpen?"Hide Preview":"Show Preview","preview"),item(filesState.hidden?"Hide Hidden Files":"Show Hidden Files","hidden"),item("Refresh","refresh")];
        if(menu==="Go")return [item("Back","back",filesState.historyIndex>0),item("Forward","forward",filesState.historyIndex<filesState.history.length-1),item("Enclosing Folder","up"),item("Home","home"),item("Go to Folder…","goto")];
        return null;
    }
    function filesAction(action){const target=filesWindow;claimPopup("");filesActionTimer.targetWindow=target;
        filesActionTimer.action=action;filesActionTimer.epoch=focusEpoch;filesActionTimer.restart();}
    Timer {id:filesActionTimer;property var targetWindow:null;property string action;property int epoch;interval:100;
        onTriggered:if(epoch===root.focusEpoch && targetWindow && targetWindow.visible)targetWindow.dispatch(action)}
    readonly property alias saverPreferences: _saverPreferences
    readonly property alias saverController: _saverController
    readonly property alias widgetState: _widgetState
    readonly property alias remoteDesktopWindow: _remoteDesktopWindow
    readonly property alias windowLayoutMenu: _windowLayoutMenu
    readonly property alias helpWindow: _helpWindow
    readonly property alias downloadsStack: _downloadsStack
    readonly property alias ownedAssociationTimer: _ownedAssociationTimer
    readonly property alias quickLook: _quickLook
    readonly property alias textTools: _textTools
    readonly property alias applicationSwitcher: _applicationSwitcher
    readonly property alias windowGroupState: _windowGroupState
    readonly property alias overview: _overview
    readonly property alias calendarWindow: _calendarWindow
    readonly property alias vpnState: _vpnState
    readonly property alias settingsState: _settingsState
    readonly property alias settingsWindow: _settingsWindow
    readonly property alias primaryFiles: _primaryFiles
}
