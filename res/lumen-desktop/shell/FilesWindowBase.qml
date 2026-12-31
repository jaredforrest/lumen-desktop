import QtQuick
import QtQuick.Controls
import QtQuick.Window
import Quickshell
import "FilesTabModel.js" as TabModel
import "FilesHistoryModel.js" as HistoryModel
import "FileLayoutModel.js" as LayoutModel
FloatingWindow {
    id:root
    readonly property bool selectionActive:content.Window.window?content.Window.window.active:false
    readonly property color selectionFill:selectionActive?Theme.colors.accent:Theme.selection
    readonly property color selectionText:selectionActive?Theme.colors.selectedText:Theme.colors.text
    required property var shell
    required property var service
    NetworkLocationsState {id:networkLocations;active:content.networkPopupItem.visible}
    TrashActionsState {id:trashActions;active:root.visible && root.service.path==="trash:";
        onChanged:root.service.refresh()}
    property int windowNumber:1
    title:"Files"+(windowNumber>1?" "+windowNumber:"")+" — "+(service.path==="trash:"?"Trash":
            service.path.split("/").pop() || "Computer")
    visible:false
    implicitWidth:900;implicitHeight:600
    minimumSize:Qt.size(480,320)
    readonly property int labelRowHeight:31+Theme.textRole("label")-12
    readonly property int footerHeight:20+Theme.textRole("metadata")-11
    readonly property bool compactMetadata:width-sidebarWidth<480*Theme.textScale
    color:"transparent"
    surfaceFormat.opaque:false
    property bool minimized:false
    property var swayContainer:0
    readonly property bool listMode:service.viewMode==="list"
    readonly property bool galleryMode:service.viewMode==="gallery"
    readonly property bool columnsMode:service.viewMode==="columns"
    property int selected:-1
    property var selectedPaths:[]
    property var bandPreviewPaths:null
    readonly property real selectionGutter:12
    readonly property bool bandPermitted:visible && selectionActive && !service.busy &&
        (!shell.screenSaverPreferences || shell.screenSaverPreferences.permitted)
    readonly property string bandContext:JSON.stringify([service.path,activeTabId,service.viewMode,service.query,
            service.sort,service.descending,service.hidden,service.groupBy,service.foldersFirst,screen?screen.name:""])
    function cancelPendingPresentation(){if(restoringPresentationState){++presentationRevision;
            restoringPresentationState=false;pendingPresentation=null;}}
    function commitBand(value){if(!value)return;cancelPendingPresentation();bandPreviewPaths=null;
        selectedPaths=value.paths;selected=value.current;selectionAnchor=value.anchor;content.forceActiveFocus();
        saveTab();}
    function cancelBand(reason){bandPreviewPaths=null;
        if(reason==="escape" && selectionActive)content.forceActiveFocus();}
    property int selectionAnchor:-1
    property int tabSerial:1
    property var tabs:[TabModel.create("tab-1",Quickshell.env("HOME"))]
    readonly property string activeTabId:(tabs[activeTab] || {}).id || ""
    property string restoringTabId:""
    property int activeTab:0
    readonly property int tabHeight:tabs.length>1?Math.ceil(content.header.tabsItem.implicitHeight):0
    property string tagsTarget:""
    property var tagsIdentity:({})
    property bool tagsSupported:false
    property string tagsError:""
    property string applicationsPath:""
    property var applicationsSelection:null
    property var selectedTags:[]
    readonly property var colourTags:[{id:"red",label:"Red",color:"#e54b4b"},{id:"orange",label:"Orange",color:"#e79735"},{id:"yellow",label:"Yellow",color:"#d6b82f"},{id:"green",label:"Green",color:"#50a86b"},{id:"blue",label:"Blue",color:"#438ed6"},{id:"purple",label:"Purple",color:"#9b6ac6"},{id:"grey",label:"Grey",color:"#929298"}]
    function editTags(){if(!current)return;tagsTarget=current.path;tagsIdentity=current.identity;
        tagsSupported=current.tagsSupported;tagsError=current.tagsError;
        selectedTags=(current.tags || []).map(tag=>tag.id);content.dialogs.tagsEditorItem.open();}
    property var applications:[]
    property bool dragging:false
    property var information:({})
    FileInfoWindow {id:infoWindow;owner:root}
    property alias informationWindow:infoWindow
    function observeOwnedFocus(){if(!shell.ownedContext)return;
        if(selectionActive){shell.ownedContext.focus(root,root,"lumen-files","main");
            shell.activeFiles(root);}else shell.ownedContext.leave(root);}
    onSelectionActiveChanged:observeOwnedFocus()
    Component.onDestruction:if(shell.ownedContext)shell.ownedContext.close(root)
    property var dragUris:[]
    function beginDrag(){if(dragUris.length)dragging=true;}
    function dragRow(row){
        if(dragging || !row || typeof row.path!=="string" || !row.path.startsWith("/"))return;
        const index=service.rows.findIndex(item=>item.path===row.path);
        if(index>=0){if(!isSelected(index))choose(index,0);dragUris=selectedUris();}
        else dragUris=["file://"+row.path.split("/").map(encodeURIComponent).join("/")];
        Qt.callLater(beginDrag);
    }
    property bool presentationTransition:false
    property bool restoringPresentationState:false
    property var pendingPresentation:null
    property int presentationRevision:0
    function viewSnapshot(view,horizontal){
        const value=horizontal?view.contentX:view.contentY;
        const index=view.indexAt(horizontal?value+1:1,horizontal?1:value+1);
        const item=index>=0?view.itemAtIndex(index):null;
        return {offset:value,anchor:HistoryModel.ref(service.rows[index]),
            delta:item?Math.max(0,value-(horizontal?item.x:item.y)):0};
    }
    function historyPresentation(){return {view:service.viewMode,query:service.query,selection:selectedPaths.map(path=>service.rows.find(row=>row.path===path)),current:current,anchor:service.rows[selectionAnchor],scroll:{list:viewSnapshot(content.views.listItem,false),grid:viewSnapshot(content.views.gridItem,false),gallery:viewSnapshot(content.views.galleryStripItem,true),columns:content.views.columnViewItem.snapshot()}};}
    function captureHistory(){
        if(presentationTransition || restoringPresentationState || service.busy || restoringTabId===activeTabId ||
                service.rowsPath!==service.path)return;
        service.history=HistoryModel.save(service.history,service.historyIndex,historyPresentation());
    }
    function restoreScroll(view,value,horizontal){
        value=value || {};const index=HistoryModel.locate(service.rows,value.anchor);
        if(index>=0)view.positionViewAtIndex(index,ListView.Beginning);
        const offset=index>=0?(horizontal?view.contentX:view.contentY)+(value.delta || 0):value.offset || 0;
        if(horizontal)view.contentX=Math.max(0,Math.min(offset,view.contentWidth-view.width));
        else view.contentY=Math.max(0,Math.min(offset,view.contentHeight-view.height));
    }
    function restorePresentation(saved){
        // QML signals can wrap nested arrays as list values instead of JavaScript arrays.
        saved=HistoryModel.clone(saved);
        pendingPresentation=saved;restoringPresentationState=true;const revision=++presentationRevision;
        const pendingFilterText=content.filterDelayItem.running?content.filterItem.text:null;
        if(saved){if(saved.selectionOverflow)service.warning="The previous selection exceeded the navigation history limit and was cleared. Select the items again.";service.restoreView(saved.view);content.filterItem.text=service.query;const selectedState=HistoryModel.reconcile(saved,service.rows);if(!saved.selectionOverflow && ((saved.selection || []).length>selectedState.paths.length || (saved.current && selectedState.selected<0)))service.warning="Some selected or focused items changed or could not be followed. Select them again.";selectedPaths=selectedState.paths;selected=selectedState.selected;selectionAnchor=selectedState.anchor;}
        else {selectedPaths=[];selected=-1;selectionAnchor=-1;}
        if(pendingFilterText!==null){content.filterItem.text=pendingFilterText;service.query=pendingFilterText;
            content.filterDelayItem.restart();}
        Qt.callLater(()=>{if(revision!==presentationRevision)return;if(service.busy){restoringPresentationState=false;return;}const scroll=(saved || {}).scroll || {};restoreScroll(content.views.listItem,scroll.list,false);restoreScroll(content.views.gridItem,scroll.grid,false);restoreScroll(content.views.galleryStripItem,scroll.gallery,true);content.views.columnViewItem.restoreSnapshot(scroll.columns || {});});
    }
    function newTab(){saveTab();const current=tabs[activeTab];
        const tab=TabModel.create("tab-"+(++tabSerial),current?current.path:service.path);tab.viewMode=service.viewMode;
        tabs=tabs.concat([tab]);switchTab(tabs.length-1);}
    function saveTab(){
        if(!activeTabId || (restoringTabId===activeTabId && service.busy))return;
        captureHistory();
        tabs=TabModel.save(tabs,activeTabId,{path:service.path,history:service.history,
                historyIndex:service.historyIndex,selectedPaths:selectedPaths,selectedPath:current?current.path:"",
                selectionAnchor:selectionAnchor,query:content.filterItem.text,viewMode:service.viewMode});
    }
    function restoreTab(){
        const tab=tabs[activeTab];if(!tab)return;
        restoringTabId=tab.id;content.filterDelayItem.stop();selected=-1;selectedPaths=[];selectionAnchor=-1;
        service.prepareTab(tab.path);service.history=HistoryModel.clone(tab.history);
        service.historyIndex=tab.historyIndex;service.restoreView(tab.viewMode || "grid");service.query=tab.query || "";
        content.filterItem.text=service.query;
        service.navigate(tab.path,tab.historyIndex);
    }
    function switchTab(index){if(index===activeTab || index<0 || index>=tabs.length)return;saveTab();activeTab=index;
        restoreTab();}
    function reorderTab(id,target){const active=activeTabId;saveTab();tabs=TabModel.reorder(tabs,id,target);
        activeTab=TabModel.indexOf(tabs,active);}
    function closeTabId(id){
        if(TabModel.indexOf(tabs,id)<0)return;
        if(tabs.length<2){visible=false;return;}
        const active=activeTabId;saveTab();const next=TabModel.remove(tabs,id,active);tabs=next.tabs;
        activeTab=TabModel.indexOf(tabs,next.activeId);
        if(active!==next.activeId)restoreTab();
    }
    function closeTab(){closeTabId(activeTabId);}
    function duplicateSelected(){if(service.writable && service.path!=="trash:" && selectedPaths.length &&
                !service.working)service.startJob("copy",selectedPaths,service.path,"keep-both");}
    function selectedUris(){return selectedPaths.map(p=>"file://"+p.split("/").map(encodeURIComponent).join("/"));}
    function isSelected(index){const paths=bandPreviewPaths===null?selectedPaths:bandPreviewPaths;
        return !!(service.rows[index] && paths.includes(service.rows[index].path));}
    function selectAll(){cancelPendingPresentation();selectedPaths=service.rows.map(r=>r.path);
        selected=service.rows.length?0:-1;}
    onVisibleChanged:{service.active=visible;if(!visible){previewDelay.stop();
            service.requestPreview("");}else if(previewOpen || galleryMode)schedulePreview();
        if(!visible && shell.ownedContext)shell.ownedContext.close(root)}

    readonly property var defaultFavorites:[{name:"Home",path:Quickshell.env("HOME")},{name:"Desktop",path:Quickshell.env("HOME")+"/Desktop"},{name:"Documents",path:Quickshell.env("HOME")+"/Documents"},{name:"Downloads",path:Quickshell.env("HOME")+"/Downloads"},{name:"Pictures",path:Quickshell.env("HOME")+"/Pictures"},{name:"Music",path:Quickshell.env("HOME")+"/Music"},{name:"Videos",path:Quickshell.env("HOME")+"/Videos"},{name:"Data",path:Quickshell.env("HOME")+"/data"}]
    readonly property var sidebarFavorites:service.favorites===null?defaultFavorites:service.favorites
    property int sidebarEditIndex:-1
    function editSidebar(action){let items=sidebarFavorites.slice();const index=sidebarEditIndex;if(index<0 || index>=items.length)return;if(action==="remove")items.splice(index,1);else {const target=index+(action==="up"?-1:1);if(target<0 || target>=items.length)return;const swap=items[index];items[index]=items[target];items[target]=swap;}service.favorites=items;content.sidebarActionsItem.close();}
    function addSidebar(){if(service.path==="trash:" || sidebarFavorites.some(item=>item.path===service.path) || sidebarFavorites.length>=32)return;service.favorites=sidebarFavorites.concat([{name:service.path.split("/").filter(Boolean).pop() || "Computer",path:service.path}]);}
    property bool previewOpen:false
    property int previewDragWidth:-1
    readonly property var previewLimits:LayoutModel.previewLimits(width-sidebarWidth-24,Theme.textScale)
    readonly property bool previewVisible:previewOpen && previewLimits.enabled
    readonly property string previewMessage:previewOpen && !previewLimits.enabled?
        "Preview hidden: widen this window to keep both panes usable.":""
    readonly property int previewWidth:LayoutModel.previewWidth(previewDragWidth>=0?previewDragWidth:
            service.previewWidth,width-sidebarWidth-24,Theme.textScale)
    readonly property var current:service.rows[selected] || null
    property int sidebarDragWidth:-1
    readonly property int sidebarMaximum:LayoutModel.sidebarMaximum(width)
    readonly property int sidebarWidth:LayoutModel.sidebarWidth(sidebarDragWidth>=0?sidebarDragWidth:
            service.sidebarWidth,width)
    function choose(index,modifiers){
        const row=service.rows[index];if(!row)return;cancelPendingPresentation();
        if((modifiers || 0)&Qt.ShiftModifier){const from=selectionAnchor<0?index:selectionAnchor;
            selectedPaths=service.rows.slice(Math.min(from,index),Math.max(from,index)+1).map(r=>r.path);}
        else if((modifiers || 0)&Qt.ControlModifier){selectedPaths=selectedPaths.includes(row.path)?
                selectedPaths.filter(p=>p!==row.path):selectedPaths.concat([row.path]);selectionAnchor=index;}
        else {selectedPaths=[row.path];selectionAnchor=index;}
        selected=index;content.forceActiveFocus();
    }
    function schedulePreview(){service.requestPreview("");previewDelay.stop();
        if(visible && current && (previewOpen || galleryMode))previewDelay.restart();}
    Timer {id:previewDelay;interval:140;onTriggered:root.service.requestPreview(root.current?root.current.path:"")}
    Rectangle {id:windowMask;width:root.width;height:root.height;radius:Theme.nativeWindowFrame?0:12;
        layer.enabled:!Theme.nativeWindowFrame && GraphicsInfo.api !== GraphicsInfo.Software;visible:false}

    readonly property alias browser:content
    readonly property alias trashService:trashActions
    readonly property alias locations:networkLocations
    FilesContent {id:content;hostWindow:root;mask:windowMask}
}
