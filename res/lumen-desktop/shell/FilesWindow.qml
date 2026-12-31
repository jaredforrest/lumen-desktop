import QtQuick
import QtQuick.Controls
import QtQuick.Window
import Quickshell
FilesWindowBase {
    id:root
    readonly property bool contextMenuOpen:browser.dialogs.actionsItem.visible
    readonly property var contextMenuRect:({x:browser.dialogs.actionsAnchorItem.x+browser.dialogs.actionsItem.x,
            y:browser.dialogs.actionsAnchorItem.y+browser.dialogs.actionsItem.y,width:browser.dialogs.actionsItem.width,
            height:browser.dialogs.actionsItem.height,windowWidth:width,windowHeight:height})
    function openActionsAt(x,y){browser.dialogs.actionsAnchorItem.x=x;browser.dialogs.actionsAnchorItem.y=y;
        browser.dialogs.actionsItem.x=0;browser.dialogs.actionsItem.y=0;browser.dialogs.actionsItem.open();}
    function openSelectionActions(){
        const view=service.viewMode==="list"?browser.views.listItem:root.galleryMode?browser.views.galleryStripItem:
            browser.views.gridItem;
        const item=root.columnsMode?browser.views.columnViewItem.currentItem():view.itemAtIndex(selected);
        const point=item?item.mapToItem(browser,Math.min(100,item.width/2),Math.min(18,item.height/2)):
            Qt.point(sidebarWidth+40,100);
        openActionsAt(Math.max(8,Math.min(browser.width-12,point.x)),Math.max(8,Math.min(browser.height-12,point.y)));
    }
    function groupCollapsed(name){return Array.isArray(service.collapsedSidebarGroups) &&
            service.collapsedSidebarGroups.includes(name);}
    function collapseSidebar(name,value){let groups=Array.isArray(service.collapsedSidebarGroups)?
            service.collapsedSidebarGroups.slice():[];groups=groups.filter(group=>group!==name);
        if(value)groups.push(name);service.collapsedSidebarGroups=groups;}
    WindowGeometry {id:windowGeometry;ownerWindow:root;containerId:root.swayContainer}
    function fitScreen() {
        if(!visible || !screen || !Quickshell.env("SWAYSOCK"))return;
        windowGeometry.fitWorkspace(32,150);
    }

    Timer {id:fitTimer;interval:100;onTriggered:root.fitScreen()}
    Connections {target:root.shell.exportedMenu;function onStateChanged(){const state=root.shell.exportedMenu.state;
            if(state.appName==="org.quickshell" && state.title===root.title)root.swayContainer=state.windowId;}}
    onScreenChanged:Qt.callLater(root.fitScreen)
    Connections {target:root.screen;function onWidthChanged(){fitTimer.restart();}
        function onHeightChanged(){fitTimer.restart();}}
    function openPath(path,expectedFacts) {
        if(shell.claimPopup)shell.claimPopup("");
        if(minimized && Quickshell.env("SWAYSOCK")){
            Quickshell.execDetached(["swaymsg",'[con_id='+swayContainer+'] move workspace current, focus']);
            minimized=false;
        }
        const wasVisible=visible;visible=true;
        navigate(path || service.path,expectedFacts);
        if(!wasVisible)fitTimer.restart();
        activationTimer.epoch=shell.focusEpoch;activationTimer.restart();
        Qt.callLater(()=>{if(browser.Window.window){
                    if(browser.Window.window.visibility===Window.Minimized)browser.Window.window.showNormal();
                    browser.Window.window.requestActivate();}browser.forceActiveFocus();});
    }
    function dispatch(action) {
        if(browser.Window.window)browser.Window.window.requestActivate();
        browser.forceActiveFocus();
        if (!dispatchEdit(action)) dispatchNavigation(action);
    }
    function dispatchEdit(action) {
        switch (action) {
        case "open": openCurrent(); break;
        case "copy": stage("copy"); break;
        case "cut": stage("move"); break;
        case "paste": service.paste(); break;
        case "duplicate": duplicateSelected(); break;
        case "undo": service.undo(); break;
        case "new-window": shell.newFilesWindow(service.path); break;
        case "new-tab": newTab(); break;
        case "grid":
        case "list":
        case "columns":
        case "gallery": service.viewMode = action; break;
        default: return false;
        }
        return true;
    }
    function dispatchNavigation(action) {
        if (action === "info" && current) {
            service.send("info", {path:current.path});
            return;
        }
        if (action === "make-link" && current) {
            service.act("make-link", {path:current.path});
            return;
        }
        switch (action) {
        case "tags": editTags(); break;
        case "view-options": browser.dialogs.viewOptionsItem.open(); break;
        case "preview": previewOpen = !previewOpen; break;
        case "hidden":
            service.hidden = !service.hidden;
            service.refresh();
            break;
        case "refresh": service.refresh(); break;
        default: dispatchFolder(action);
        }
    }
    function dispatchFolder(action) {
        if(action==="back" || action==="forward")service.back(action==="back"?-1:1);
        else if(action==="up")navigate(service.parentPath);
        else if(action==="home")navigate(Quickshell.env("HOME"));
        else dialogFor(action);
    }
    function navigate(path,expectedFacts){captureHistory();restoringTabId="";browser.filterDelayItem.stop();
        presentationTransition=true;browser.filterItem.text="";service.query="";
        service.navigate(path,undefined,false,expectedFacts);presentationTransition=false;}
    function focusContents(){if(shell.claimPopup)shell.claimPopup("");
        if(browser.Window.window)browser.Window.window.requestActivate();browser.forceActiveFocus();
        activationTimer.epoch=shell.focusEpoch;activationTimer.restart();}
    Timer {id:activationTimer;property int epoch;interval:100;onTriggered:{if(epoch!==root.shell.focusEpoch)return;
            const window=root.shell.windows.find(w=>w.appId==="org.quickshell" && w.title===root.title);
            if(window)root.shell.focusWindow(window);}}
    function quickLookStep(delta){step(delta,false);if(current)shell.openQuickLook(current.path,root);}
    function openCurrent(){if(!current || service.busy)return;if(current.directory)navigate(current.path);
        else service.act("open",{path:current.path});}
    function step(delta,extend){choose(Math.max(0,Math.min(service.rows.length-1,selected+delta)),extend?Qt.ShiftModifier:0);if(listMode)browser.views.listItem.positionViewAtIndex(selected,ListView.Contain);else if(galleryMode)browser.views.galleryStripItem.positionViewAtIndex(selected,ListView.Contain);else if(columnsMode)browser.views.columnViewItem.ensureVisible(current?current.path:"");else browser.views.gridItem.positionViewAtIndex(selected,GridView.Contain);}
    function stage(action){if(selectedPaths.length)service.stage(selectedPaths,action);}
    function prepareDeletion(mode){
        if(service.path!=="trash:" || service.working || service.busy)return;
        const items=mode==="selected"?selectedPaths.map(path=>{const row=service.rows.find(item=>item.path===path);
                return {path:path,identity:row?row.identity:null};}):[];
        trashService.prepare(mode,items);
    }
    function dialogFor(action){
        if(service.busy || (action==="rename" && service.working))return;
        if(["rename","trash"].includes(action) && !current)return;
        if(action==="rename" && selectedPaths.length>1){const captured=selectedPaths.map(path=>service.rows.find(row=>row.path===path)).filter(Boolean);if(captured.length!==selectedPaths.length){service.error="The selection changed. Select the items again.";return;}browser.batchRenameItem.begin(captured);return;}
        browser.editorItem.action=action;browser.editorItem.target=current?current.path:"";
        browser.editorItem.label=selectedPaths.length>1?selectedPaths.length+" selected items":current?current.name:"";
        browser.entryItem.text=action==="rename"?current.name:action==="goto"?service.path:"";
        browser.editorItem.open();Qt.callLater(()=>{if(action==="trash")browser.cancelEditorItem.forceActiveFocus();
                else {browser.entryItem.forceActiveFocus();browser.entryItem.selectAll();}});
    }
    function submit(){
        const action=browser.editorItem.action;browser.editorItem.close();
        if(action==="goto")navigate(browser.entryItem.text);
        else if(action==="mkdir")service.act("mkdir",{path:service.path,name:browser.entryItem.text});
        else if(action==="rename")service.act("rename",{path:browser.editorItem.target,name:browser.entryItem.text});
        else if(action==="trash")service.act("trash",{paths:selectedPaths.slice()});
    }
    function displayCrumbs(){const rows=service.breadcrumbs,home=Quickshell.env("HOME"),index=rows.findIndex(r=>r.path===home);return (index>=0?rows.slice(index):rows).map(r=>({path:r.path,name:r.path===home?"Home":r.path==="/"?"Computer":r.name}));}
    function sizeText(item){if(item.directory)return "—";const n=item.size;
        return n<1024?n+" B":n<1048576?(n/1024).toFixed(1)+" KB":n<1073741824?(n/1048576).toFixed(1)+" MB":
            (n/1073741824).toFixed(1)+" GB";}
    function stepAction(delta) {
        const rows = browser.dialogs.actionRowsItem;
        const viewport = browser.dialogs.actionsItem.contentItem;
        let current = -1;
        for (let i = 0; i < rows.count; i++)
            if (rows.itemAt(i).activeFocus) current = i;
        for (let n = 1; n <= rows.count; n++) {
            const index = (current + n * delta + rows.count * 2) % rows.count;
            const item = rows.itemAt(index);
            if (!item.enabled) continue;
            item.forceActiveFocus();
            viewport.contentY = Math.max(0, Math.min(viewport.contentHeight - viewport.height,
                    item.y - viewport.height / 2));
            return;
        }
    }
    function sortBy(key){if(service.sort===key)service.descending=!service.descending;
        else {service.sort=key;service.descending=key==="modified";}service.refresh();}
    onCurrentChanged:{
        const item=root.current;
        if(root.service.applicationRequestId>0 && (!item || item.path!==root.service.applicationRequestPath ||
                    JSON.stringify(item.actionFacts)!==JSON.stringify(root.service.applicationRequestFacts)))root
            .service.cancelApplications();
        if(root.applicationsSelection && (!item || item.path!==root.applicationsPath || JSON.stringify(
            item.actionFacts)!==JSON.stringify(root.applicationsSelection.facts)))browser.dialogs.openWithItem.close();
        if(previewOpen || galleryMode)schedulePreview();
    }
    onGalleryModeChanged:schedulePreview()
    onPreviewOpenChanged:schedulePreview()
    Connections {target:root.service
        function onCapturePresentation(){root.captureHistory();}
        function onHistoryReady(saved){root.restorePresentation(saved);}
        function onInformationReady(details){root.information=details;informationWindow.show(details);}
        function onApplicationsReady(apps,path,selection){if(!root.current || root.current.path!==path || JSON.stringify(root.current.actionFacts)!==JSON.stringify(selection.facts)){root.service.act("retire-actions",{capabilities:[selection.capability]});return;}root.applications=apps;root.applicationsPath=path;root.applicationsSelection=selection;browser.dialogs.openWithItem.open();}
        function onSelectedPath(path) {
            if (path === "@history") root.restoringTabId = "";
            else if (root.restoringTabId === root.activeTabId) root.restoreSelection();
            else if (path === "@preserve") root.retainSelection();
            else {
                root.selectedPaths = path ? [path] : [];
                root.selected = root.service.rows.findIndex(r => r.path === path);
            }
            root.saveTab();
        }
    }
    function retainSelection() {
        root.selectedPaths = root.selectedPaths.filter(p => root.service.rows.some(r => r.path === p));
    }
    function restoreSelection() {
            const tab=root.tabs[root.activeTab];root.restoringTabId="";
            root.selectedPaths=(tab.selectedPaths || []).filter(value=>root.service.rows.some(row=>row.path===value));
            root.selected=root.service.rows.findIndex(row=>row.path===tab.selectedPath);
            if(root.selected<0)root.selected=root.service.rows.findIndex(row=>root.selectedPaths.includes(row.path));
            root.selectionAnchor=root.selected;
    }
    Connections {target:browser.Window.window;
        function onActiveChanged(){if(browser.Window.window.active)root.shell.activeFiles(root);}}
}
