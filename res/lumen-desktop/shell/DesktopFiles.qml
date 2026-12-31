import QtQuick
import QtQuick.Controls
import QtQuick.Window
import Quickshell
import Quickshell.Io
import "DesktopLayoutModel.js" as Layout
import "DesktopNavigationModel.js" as Navigation
import "DesktopDragModel.js" as DragModel
import "FileDropModel.js" as FileDrop

// An opt-in owned surface. The surrounding layer chooses its output and mask.
Item {
    id:root
    required property var shell
    property bool active:false
    DesktopLayoutState {id:arrangement;directory:root.directory;rows:root.service.rows;
        listingBusy:root.service.listingComplete!==true;itemWidth:captionMetrics.tileWidth;
        itemHeight:captionMetrics.tileHeight;active:root.active}
    readonly property var displayItems:Layout.build(active?service.rows:[],arrangement.layout,arrangement.expanded,
        {width:stage.width,height:stage.height,now:Date.now(),metrics:{width:captionMetrics.tileWidth,
                height:captionMetrics.tileHeight}})
    DesktopCaptionMetrics {id:captionMetrics;captions:Layout.build(root.active?root.service.rows:[],arrangement.layout,
            arrangement.expanded,{width:stage.width,height:stage.height,now:Date.now()}).map(item=>item.stack?
                item.label+" ("+item.children.length+")":(item.row.link?"↗ ":"")+item.row.name)}
    readonly property bool externalDragActive:active && shell.nativeFileDragActive===true
    readonly property var inputRectangles:externalDragActive || (shell.nativeFileDragAvailable===true &&
            stage.backgroundDrop.containsDrag && dragTail.running) || dragSnapshot.length>0 || nativeDragActive ||
        stage.dropConfirmation.visible || stage.trashConfirmation.visible || stage.editor.visible ||
        stage.actions.visible?[{x:stage.x,y:stage.y,width:stage.width,height:stage.height}]:
        displayItems.filter(item=>!item.overflow).map(item=>({x:stage.x+item.x,y:stage.y+item.y,width:item.width,
                height:item.height}))
    // Native drop completion can precede Qt delivery. Keep an entered target
    // until Qt consumes that drop, with a short bound and no disconnected lease.
    onExternalDragActiveChanged:if(externalDragActive)dragTail.stop();
    else if(stage.backgroundDrop.containsDrag)dragTail.restart()
    Timer {id:dragTail;interval:200}
    readonly property int overflowCount:displayItems.filter(item=>item.overflow).length
    readonly property var desktopLayout:arrangement.layout
    function grouping(mode){currentLayoutKey="";selectedPaths=[];currentPath="";anchorPath="";arrangement.group(mode);}
    function desktopActions(){selectedPaths=[];currentPath="";anchorPath="";stage.actions.open();focusContents();}

    property bool resolveDirectory:true
    property string directory:""
    property string sort:"name"
    property bool descending:false
    property var service:internalFiles
    property string error:""
    property var selectedPaths:[]
    property string currentPath:""
    property string currentLayoutKey:""
    property string anchorPath:""
    property var pendingTrash:[]
    property string pendingRename:""
    property bool nativeDragActive:false
    property string nativeUris:""
    property string nativeToken:""
    property point dragAnchor:Qt.point(0,0)
    property var pendingDropPaths:[]
    property string pendingDropDestination:""
    function beginNativeDrag(){
        if(!dragSnapshot.length || dragSnapshot[0].stack || nativeDragActive)return;
        try {nativeUris=FileDrop.uris(displayItems.filter(item=>dragSnapshot.some(selected=>selected.key===item.key)));
            nativeToken=Date.now()+":"+Math.random();nativeDragActive=true;}
        catch(error){root.error=String(error);}
    }
    function receiveInternalDrop(x,y){
        if(!nativeDragActive || arrangement.layout.grouping!=="none")return false;
        const placement=DragModel.translate(dragSnapshot,x-dragAnchor.x,y-dragAnchor.y,stage.width,stage.height);
        dragSnapshot=[];dragPreview=[];if(placement.length)arrangement.place(placement,stage.width,stage.height);
        return true;
    }
    function endNativeDrag(){nativeDragActive=false;nativeUris="";nativeToken="";cancelDrag();}
    function proposeCopy(urls,destination){
        stage.dropConfirmation.close();pendingDropPaths=[];pendingDropDestination="";
        try {const paths=FileDrop.paths(urls);
            if(typeof destination!=="string" || !destination.startsWith("/") ||
                    /[\u0000-\u001f\u007f]/.test(destination))throw Error("The destination folder is invalid.");
            root.error="";pendingDropPaths=paths;pendingDropDestination=destination;stage.dropConfirmation.open();
            focusContents();Qt.callLater(()=>stage.cancelDrop.forceActiveFocus());return true;}
        catch(error){root.error=String(error);return false;}
    }
    function confirmDrop(){const paths=pendingDropPaths.slice(),destination=pendingDropDestination;pendingDropPaths=[];
        pendingDropDestination="";stage.dropConfirmation.close();
        if(paths.length)service.startJob("copy",paths,destination,"skip");}
    property var dragSnapshot:[]
    property var dragPreview:[]
    function startDrag(key,anchor){stage.dragProxy.x=0;stage.dragProxy.y=0;dragAnchor=anchor || Qt.point(0,0);
        dragSnapshot=DragModel.begin(displayItems,key,selectedPaths,arrangement.layout.grouping);
        if(!dragSnapshot.length && arrangement.layout.grouping!=="none")dragSnapshot=
            displayItems.filter(item=>!item.stack && !item.overflow && (selectedPaths.includes(item.row.path) ||
                item.key===key)).map(item=>({key:item.key,x:item.x,y:item.y,width:item.width,height:item.height,
                stack:false}));dragPreview=[];}
    function previewDrag(){if(arrangement.layout.grouping!=="none" && dragSnapshot.length &&
                !dragSnapshot[0].stack)return;
        dragPreview=DragModel.translate(dragSnapshot,stage.dragProxy.x,stage.dragProxy.y,stage.width,stage.height);}
    function finishDrag(){const placement=dragPreview;dragSnapshot=[];dragPreview=[];
        if(placement.length)arrangement.place(placement,stage.width,stage.height);}
    function cancelDrag(){dragSnapshot=[];dragPreview=[];}
    property bool keyboardActive:false
    readonly property var current:service.rows.find(row=>row.path===currentPath) || null
    readonly property alias inputArea:stage
    readonly property bool dropConfirmationVisible:stage.dropConfirmation.visible
    readonly property bool confirmationVisible:stage.trashConfirmation.visible
    signal keyboardRequested(bool requested)

    function focusContents(){keyboardActive=true;keyboardRequested(true);stage.forceActiveFocus();}
    function leaveKeyboard(){keyboardActive=false;keyboardRequested(false);}
    function choose(index,modifiers){
        const row=service.rows[index];if(!row)return;
        const primary=(modifiers || 0)&(Qt.ControlModifier|Qt.MetaModifier);
        const anchor=service.rows.findIndex(item=>item.path===anchorPath);
        if(((modifiers || 0)&Qt.ShiftModifier) && anchor>=0)selectedPaths=service.rows.slice(Math.min(anchor,index),
            Math.max(anchor,index)+1).map(item=>item.path);
        else if(primary)selectedPaths=selectedPaths.includes(row.path)?selectedPaths.filter(path=>path!==row.path):
            selectedPaths.concat([row.path]);
        else selectedPaths=[row.path];
        if(!((modifiers || 0)&Qt.ShiftModifier))anchorPath=row.path;
        currentPath=row.path;const shown=displayItems.find(item=>!item.stack && item.row.path===row.path);
        currentLayoutKey=shown?shown.key:"";focusContents();
    }
    function step(delta,modifiers){const shown=displayItems.filter(item=>!item.stack && !item.overflow),
        index=shown.findIndex(item=>item.row.path===currentPath);if(!shown.length)return;
        const next=shown[index<0?(delta<0?shown.length-1:0):Math.max(0,Math.min(shown.length-1,index+delta))];
        choose(next.sourceIndex,modifiers || 0);}
    function navigateVisible(direction,modifiers){
        const key=Navigation.neighbour(displayItems,currentLayoutKey,direction);
        const item=displayItems.find(value=>value.key===key && !value.overflow);if(!item)return;
        currentLayoutKey=key;
        if(item.stack){currentPath="";selectedPaths=[];focusContents();}
        else choose(item.sourceIndex,modifiers);
    }
    function activateStack(){const item=displayItems.find(value=>value.key===currentLayoutKey && value.stack &&
                !value.overflow);if(!item)return false;arrangement.toggle(item.key);return true;}
    function quickLookStep(delta){step(delta);if(current)shell.openQuickLook(current.path,root);}
    function openCurrent(){if(!current)return;if(current.directory)shell.openFiles(current.path);
        else service.act("open",{path:current.path});leaveKeyboard();}
    function askTrash(){
        pendingTrash=selectedPaths.filter(path=>service.rows.some(row=>row.path===path));
        if(!pendingTrash.length)return;
        stage.trashConfirmation.open();focusContents();Qt.callLater(()=>stage.cancelTrash.forceActiveFocus());
    }
    function confirmTrash(){
        const paths=pendingTrash.slice();pendingTrash=[];stage.trashConfirmation.close();
        if(paths.length)service.startJob("trash",paths);
    }
    function beginRename(){if(selectedPaths.length!==1 || !current)return;pendingRename=current.path;
        stage.nameField.text=current.name;stage.editor.mode="rename";stage.editor.open();focusContents();
        Qt.callLater(()=>{stage.nameField.forceActiveFocus();stage.nameField.selectAll();});}
    function beginFolder(){pendingRename="";stage.nameField.text="";stage.editor.mode="mkdir";stage.editor.open();
        focusContents();Qt.callLater(()=>stage.nameField.forceActiveFocus());}
    function submitName(){if(!stage.nameField.text)return;
        service.act(stage.editor.mode,{path:stage.editor.mode==="rename"?pendingRename:directory,
                name:stage.nameField.text});stage.editor.close();}
    function context(){if(!current)return;stage.actions.open();focusContents();}
    function activate(){if(!active)return;
        if(resolveDirectory){if(!location.running)location.running=true;}else if(directory &&
                service===internalFiles)service.navigate(directory);}
    onActiveChanged:{if(active)activate();else {endNativeDrag();stage.dropConfirmation.close();selectedPaths=[];
            currentPath="";anchorPath="";stage.trashConfirmation.close();stage.editor.close();stage.actions.close();
            leaveKeyboard();}}
    Component.onCompleted:if(active)activate()
    onSortChanged:if(active && service===internalFiles)service.refresh()
    onDescendingChanged:if(active && service===internalFiles)service.refresh()
    FilesState {id:internalFiles;persistViewPreferences:false;sort:root.sort;descending:root.descending;
        path:root.directory;active:root.active && root.service===internalFiles && !!root.directory}
    Connections {target:root.service
        function onRowsChanged(){root.selectedPaths=root.selectedPaths.filter(path=>
                    root.service.rows.some(row=>row.path===path));
            if(!root.service.rows.some(row=>row.path===root.currentPath))root.currentPath=root.selectedPaths[0] || "";
            if(!root.service.rows.some(row=>row.path===root.anchorPath))root.anchorPath=root.currentPath;}
        function onInformationReady(details){info.show(details);}
    }
    FileInfoWindow {id:info}
    Process {
        id:location
        command:["lumen-desktop-files"]
        stdout:StdioCollector {onStreamFinished:{
            try {const data=JSON.parse(text);if(data.error)throw new Error(data.error);
                root.directory=data.disabled?"":data.path;
                root.error=data.disabled?"Desktop files are disabled in your user-folder configuration.":data.exists?
                    "":"The Desktop folder is unavailable. Open Files to create or select it.";
                if(data.exists && root.active && root.service===internalFiles)root.service.navigate(data.path);}
            catch(error){root.error="Could not locate the Desktop folder: "+error;}
        }}
    }
    DesktopFilesStage {
        id:stage
        desktop:root
        layoutState:arrangement
        metrics:captionMetrics
    }
}
