import QtQuick
import Quickshell
import Quickshell.Io
import "FilesHistoryModel.js" as HistoryModel
import "FilesReplies.js" as Replies
Item {
    id:root
    signal informationReady(var details)
    signal batchRenameReady(var reply)
    property bool active:false
    property bool ready:false
    property var queued:[]
    property string path:Quickshell.env("HOME")
    property string parentPath:""
    property var rows:[]
    property string rowsPath:""
    property int committedListingId:0
    property bool committedListingComplete:false
    readonly property bool listingComplete:listingCurrent && committedListingComplete
    readonly property bool listingCurrent:ready && !busy && committedListingId>0 && committedListingId===currentId &&
        rowsPath===path
    function prepareTab(value){path=value;rows=[];rowsPath="";breadcrumbs=[];parentPath="";columns=[];
        columnRequests={};}
    property var breadcrumbs:[]
    property bool busy:false
    property bool pendingRefresh:false
    property string error:""
    property string warning:""
    property string operationWarning:""
    readonly property string visibleWarning:[operationWarning,warning].filter(Boolean).join("\n")
    property bool writable:false
    property bool hidden:false
    property var favorites:null
    property int sidebarWidth:190
    property int previewWidth:240
    property var columnWidths:[]
    onPreviewWidthChanged:savePreferences()
    onColumnWidthsChanged:savePreferences()
    property var collapsedSidebarGroups:[]
    onSidebarWidthChanged:savePreferences()
    onCollapsedSidebarGroupsChanged:savePreferences()
    property bool foldersFirst:true
    property string groupBy:"none"
    property string sort:"name"
    property string viewMode:"grid"
    property bool preferencesLoaded:false
    property bool persistViewPreferences:true
    property var columns:[]
    property var columnRequests:({})
    property bool restoringPresentation:false
    function restoreView(value){restoringPresentation=true;viewMode=value;restoringPresentation=false;}
    function savePreferences(){if(preferencesLoaded && persistViewPreferences && !restoringPresentation)send(
            "save-preferences",{preferences:{view:viewMode,sort:sort,descending:descending,hidden:hidden,
                foldersFirst:foldersFirst,groupBy:groupBy,favorites:favorites,sidebarWidth:sidebarWidth,
                previewWidth:previewWidth,columnWidths:columnWidths,collapsedSidebarGroups:collapsedSidebarGroups}});}
    function loadColumns(){
        columnRequests={};columns=[];if(viewMode!=="columns" || path==="trash:")return;
        const ancestors=breadcrumbs.slice(-3);
        columns=ancestors.map(c=>({path:c.path,name:c.name,rows:[],loaded:false}));
        let requests={};ancestors.forEach((c,i)=>{requests[send("column-list",{path:c.path,query:c.path===path?query:"",hidden:hidden,sort:sort,descending:descending,foldersFirst:foldersFirst,groupBy:groupBy})]=i;});columnRequests=requests;
    }
    onViewModeChanged:{savePreferences();loadColumns();}
    onFavoritesChanged:savePreferences()
    onFoldersFirstChanged:savePreferences()
    onGroupByChanged:savePreferences()
    onHiddenChanged:savePreferences()
    onSortChanged:savePreferences()
    onDescendingChanged:savePreferences()
    property bool descending:false
    property string query:""
    property var history:[]
    property int historyIndex:-1
    property var preview:ownedPreview.result
    readonly property bool previewBusy:ownedPreview.busy
    readonly property var previewResourceRetirement:ownedPreview.resourceRetirement
    OwnedPreviewState {id:ownedPreview;active:root.active && root.ready}
    property int sequence:0
    readonly property string requestSession: Date.now().toString(36)+"-"+Math.random().toString(36).slice(2)
    property int currentId:0
    property string nextSelection:""
    property string stagedPath:""
    property string stagedAction:"copy"
    property var stagedPaths:[]
    property var jobs:[]
    property var jobStates:({})
    property real createdAt:Date.now()/1000
    property var volumes:[]
    property bool canUndo:false
    property string undoKind:""
    property string undoLabel:"Undo Last Move"
    readonly property var currentJob:jobs.length?jobs[jobs.length-1]:null
    readonly property bool working:jobs.some(j=>j.state==="running" || j.state==="cancelling")
    property string requestedPath:""
    property int requestedHistory:-1
    signal capturePresentation()
    signal historyReady(var presentation)
    signal selectedPath(string path)
    signal applicationsReady(var applications,string path,var selection)
    property int applicationRequestId:0
    property string applicationRequestPath:""
    property var applicationRequestFacts:[]
    function send(action,data) {
        const id=++sequence;
        if(["job-start","clipboard-paste","drop"].includes(action))data=Object.assign({requestId:requestSession+"-"+id},
            data || {});
        const line=JSON.stringify(Object.assign({id:id,action:action},data || {}))+"\n";
        if(ready)transport.write(line);else {queued=queued.concat([line]);if(!transport.running)transport.running=true;}
        return id;
    }
    function navigate(value,index,preserveError,expectedFacts) {
        if(!busy)capturePresentation();
        busy=true;if(!preserveError)error="";requestedPath=value || path;
        requestedHistory=index===undefined?-1:index;
        const target=requestedHistory>=0?history[requestedHistory]:null;
        if(target && target.presentation)query=target.presentation.query || "";
        currentId=send("list",Object.assign({path:requestedPath,query:query,hidden:hidden,sort:sort,
                    descending:descending,foldersFirst:foldersFirst,groupBy:groupBy},
                expectedFacts?{expectedFacts:expectedFacts.slice()}:{}));
    }
    function refresh(){if(busy){pendingRefresh=true;return;}navigate(path,historyIndex,true);}
    function back(delta){const i=historyIndex+delta;
        if(i>=0 && i<history.length){navigate(HistoryModel.path(history[i]),i);}}
    function cancelApplications(){applicationRequestId=0;applicationRequestPath="";applicationRequestFacts=[];}
    function act(action,data) {
        error="";
        if(["copy","move","trash","restore"].includes(action)){startJob(action,data.paths || [data.path],
                data.destination);return;}
        if(action==="applications"){const row=rows.find(item=>item.path===data.path);if(!row || !row.actionFacts){error="Refresh the selected file before choosing an application";return;}applicationRequestPath=data.path;applicationRequestFacts=row.actionFacts.slice();applicationRequestId=send(action,Object.assign({},data,{facts:row.actionFacts}));return;}
        if(["retire-actions","open-with","set-default","eject","open"].includes(action)){send(action,data);return;}
        busy=true;currentId=send(action,data);
    }
    function startJob(operation,paths,destination,conflict){error="";operationWarning="";
        send("job-start",{operation:operation,paths:paths || [],destination:destination || path,
                conflict:conflict || "skip"});}
    function requestPreview(value,page) {const row=rows.find(item=>item.path===value);
        const token=page!==undefined && preview.sourcePath===value?preview.sourceToken:null;
        ownedPreview.request(value,page,row?row.identity:null,token);}
    function stage(paths,action){stagedPaths=paths;stagedPath=paths[0] || "";stagedAction=action;error="";
        send("clipboard-write",{paths:paths,operation:action});}
    function paste(conflict){error="";send("clipboard-paste",{destination:path,conflict:conflict || "skip"});}
    function drop(urls,destination){error="";send("drop",{uris:urls.join("\n"),destination:destination || path});}
    function cancelJob(){if(currentJob)send("job-cancel",{job:currentJob.id});}
    function undo(){startJob("undo",[]);}
    function jobMessage(job) {
        if (job.state !== "complete" && job.recoveryPath && job.undoMessage)
            return job.undoMessage + "\nRecovery: " + job.recoveryPath;
        return job.errors.join("\n");
    }
    function acceptJobs(data) {
        const previousStates=jobStates;let states=Object.assign({},previousStates),changed=false,terminal=null,
            startup=null;
        for(const job of data.jobs || []){
            if(states[job.id]!==job.state && !["running","cancelling"].includes(job.state)){
                if(previousStates[job.id] || job.started>=createdAt){
                    changed=true;if(!terminal || job.started>=terminal.started)terminal=job;
                }else if(job.state==="interrupted" && (!startup || job.started>=startup.started))startup=job;
            }
            states[job.id]=job.state;
        }
        jobs = data.jobs || [];
        jobStates = states;
        updateJobResult(data, terminal, startup);
        if (changed) refresh();
    }
    function updateJobResult(data, terminal, startup) {
        if (terminal) {
            error = jobMessage(terminal);
            operationWarning = terminal.undoWarning || "";
        } else if (startup) {
            error = jobMessage(startup);
        }
        if (data.historyWarning) error = data.historyWarning;
        updateUndo(data);
    }
    function updateUndo(data) {
        canUndo = !!data.canUndo;
        undoKind = ["copy", "move"].includes(data.undoKind) ? data.undoKind : "";
        undoLabel = typeof data.undoLabel === "string" ? data.undoLabel : "Undo Last Move";
    }
    onActiveChanged:if(active){if(persistViewPreferences && !preferencesLoaded)send("preferences");send("job-status");
        send("volumes");}
    Timer {id:watchRefresh;interval:200;onTriggered:root.refresh()}
    Timer {interval:600;running:root.ready && (root.active || root.working);repeat:true;
        onTriggered:root.send("job-status")}
    Timer {interval:10000;running:root.ready && root.active;repeat:true;onTriggered:root.send("volumes")}
    Process {
        id:transport;stdinEnabled:true
        onStarted:{root.ready=true;for(const line of root.queued)write(line);root.queued=[];}
        command:[Quickshell.env("LUMEN_FILES_BIN") || "lumen-files-rust-wip"]
        stdout:SplitParser {onRead:line=>{
            try {
                const data=JSON.parse(line);
                Replies.accept(root, data, watchRefresh);
            }catch(e){root.committedListingId=0;root.busy=false;root.error="Unable to read Files results: "+e;}
        }}
        onExited:(code,status)=>{root.cancelApplications();root.committedListingId=0;root.ready=false;root.queued=[];
            root.busy=false;root.error="Files disconnected. Refresh to reconnect.";}
    }
}
