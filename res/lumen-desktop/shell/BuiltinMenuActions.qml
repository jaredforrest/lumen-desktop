import QtQuick

QtObject {
    required property var bar
    required property var builtinItems
    required property var builtinScroll
    readonly property var shell: bar.shell
    function builtinEnabled(row){return !!row && !row.separator && row.enabled!==false && !!(row.action || row.win);}
    function sameBuiltin(a,b){return !!a && !!b && a.action===b.action && a.win===b.win && a.exportId===b.exportId &&
            a.label===b.label;}
    function windowGroup(target){
        if(!target)return {windows:[],records:[]};
        if(target.appId!=="org.quickshell")return {windows:shell.windows.filter(w=>w.appId===target.appId).slice(),
            records:[]};
        const records=shell.ownedToplevelAssociations || [];
        const owner=records.find(item=>item.toplevel===target && item.window && item.window.visible && item.main &&
                item.main.visible);
        if(!owner)return {windows:[],records:[]};
        const members=records.filter(item=>item.applicationId===owner.applicationId &&
                shell.windows.includes(item.toplevel) && item.window && item.window.visible && item.main &&
                item.main.visible);
        return {windows:members.map(item=>item.toplevel),records:members};
    }
    function captureBuiltin(row){
        if(!bar.menu || bar.special || !builtinEnabled(row))return null;
        const target=row.win || bar.menuWindow,group=windowGroup(target);
        return {session:bar.builtinSession,menu:bar.menu,row:row,target:target,appId:target?target.appId:"",
            windows:group.windows,owners:group.records.map(record=>({record:record,applicationId:record.applicationId,
                    toplevel:record.toplevel,window:record.window,main:record.main})),files:bar.menuFilesWindow,
            epoch:bar.menuFocusEpoch,exportState:bar.menuExportState};
    }
    function ownerIsCurrent(owner) {
        const record = owner.record;
        return (shell.ownedToplevelAssociations || []).includes(record)
            && record.applicationId === owner.applicationId
            && record.toplevel === owner.toplevel && record.window === owner.window
            && record.main === owner.main && owner.window && owner.window.visible
            && owner.main && owner.main.visible && shell.windows.includes(owner.toplevel);
    }

    function validWindow(intent) {
        if (!intent.target || !shell.windows.includes(intent.target) || intent.target.appId !== intent.appId)
            return false;
        if (intent.row.action !== "close-all") return true;
        if (intent.windows.some(w => w && shell.windows.includes(w) && w.appId !== intent.appId)) return false;
        if (intent.appId !== "org.quickshell") return true;
        return intent.owners.length > 0 && intent.owners.every(owner => ownerIsCurrent(owner));
    }

    function validBuiltin(intent) {
        if (!bar.menu || bar.special || !intent || intent.session !== bar.builtinSession || intent.menu !== bar.menu)
            return false;
        if (!builtinItems.model.some(row => builtinEnabled(row) && sameBuiltin(row, intent.row))) return false;
        const action = intent.row.action;
        if (intent.row.win || ["focus", "fullscreen", "minimize", "fill", "close", "close-all"].includes(action))
            return validWindow(intent);
        if (action && action.startsWith("files:"))
            return !!intent.files && shell.filesWindow === intent.files && shell.focusEpoch === intent.epoch;
        if (action === "export-menu") return bar.exported.state === intent.exportState;
        return true;
    }
    function selectBuiltin(index){
        const row=builtinItems.model[index];bar.builtinIndex=index;bar.builtinSelection=captureBuiltin(row);
        const item=builtinItems.itemAt(index);if(item && item.enabled){item.forceActiveFocus();const y=item.y;
            builtinScroll.contentY=Math.max(0,Math.min(builtinScroll.contentHeight-builtinScroll.height,
                    y-builtinScroll.height/2));}
    }
    function stepBuiltin(delta) {
        const rows=builtinItems.model;
        for(let n=1;n<=rows.length;n++) {
            const start=bar.builtinIndex<0?(delta>0?-1:0):bar.builtinIndex;
            const i=(start+n*delta+rows.length*2)%rows.length;
            if(builtinEnabled(rows[i])){selectBuiltin(i);return;}
        }
    }
    function edgeBuiltin(last){bar.builtinIndex=-1;stepBuiltin(last?-1:1);}
    function activateSelection(){const intent=bar.builtinSelection;bar.builtinSelection=null;
        if(intent)activateBuiltin(intent.row,intent);}
    function activateBuiltin(modelData,captured) {
        const intent=captured || captureBuiltin(modelData);if(!validBuiltin(intent))return;
        const a=intent.row.action;modelData=intent.row;const target=intent.target;
        if(a==="export-menu"){const context=bar.headingContext();bar.menu="";
            if(!bar.validHeadingContext(context))return;
            bar.exported.openMenu(modelData.exportId,Math.min(bar.menuX,bar.width-220),bar.screen,context);return;}
        if(a && a.startsWith("heading:")){bar.menu=a.substring(8);return;}
        if(a && a.startsWith("status:")){bar.menu=a.substring(7);return;}
        dispatch(intent);
        if(a==="apps") bar.menu="Launcher";
        else if(a==="settings" || a==="about"){bar.menu="";shell.openSettings(a==="about"?"General":"");}
        else if(a || modelData.win) bar.menu="";
    }
    function dispatch(intent) {
        const action = intent.row.action, target = intent.target;
        if (action && action.startsWith("files:")) { shell.filesAction(action.substring(6)); return; }
        if (intent.row.win || action === "focus") { shell.focusWindow(target); return; }
        if (["fullscreen", "minimize", "fill"].includes(action)) { shell.windowAction(target, action); return; }
        if (action === "close") { target.close(); return; }
        if (action === "close-all") {
            intent.windows.filter(w => w && shell.windows.includes(w)).forEach(w => w.close());
            return;
        }
        dispatchDesktop(action);
    }
    function dispatchDesktop(action) {
        switch (action) {
        case "terminal": AppLaunch.run(["foot"]); break;
        case "sound": AppLaunch.run(["pavucontrol"]); break;
        case "lock": AppLaunch.run(["lumen-lock"]); break;
        case "help": shell.openHelp(); break;
        case "show-desktop": shell.revealDesktop(); break;
        case "reference": AppLaunch.run(["xdg-open", "http://127.0.0.1:8768/"]); break;
        case "mute": case "up": case "down": shell.audioKey(action); break;
        default:
            if (action && action.startsWith("session:")) shell.sessionAction(action.substring(8));
        }
    }
}
