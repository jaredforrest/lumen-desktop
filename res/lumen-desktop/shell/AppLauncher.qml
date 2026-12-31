import QtQuick
import QtQuick.Controls
import QtQuick.Window
import Quickshell
PanelSurface {
    id: root
    required property var shell
    Keys.onEscapePressed:event=>{if(InputOwnership.textOwns(event,root.Window.window))event.accepted=false;
        else root.closeRequested();}
    signal closeRequested()
    readonly property var disabledProviders: Theme.searchPreferences.disabledProviders || []
    readonly property var providerChoices: ["All","Applications","Files","Actions",
        "Clipboard"].filter(name=>name==="All" || !disabledProviders.includes(name.toLowerCase()))
    function providerEnabled(name){return !disabledProviders.includes(name.toLowerCase());}
    property string provider: "All"
    onDisabledProvidersChanged:{if(provider!=="All" && !providerEnabled(provider))setProvider("All");
        if(!providerEnabled("Files")){service.search("");service.requestPreview("");}}
    property bool gridMode: false
    property bool previewOpen: false
    SearchHistoryState {id:queryHistory;active:root.visible}
    property int historyIndex:-1
    property string historyDraft:""
    function recallHistory(delta){if(!queryHistory.enabled || !queryHistory.queries.length)return;if(historyIndex<0)historyDraft=search.text;historyIndex=Math.max(-1,Math.min(queryHistory.queries.length-1,historyIndex+delta));search.text=historyIndex<0?historyDraft:queryHistory.queries[historyIndex];search.cursorPosition=search.text.length;}
    property int selectedIndex: 0
    readonly property string queryText:search.text
    property string selectedKey:""
    property string selectionQuery:""
    function focusSearch(){if(visible && root.Window.window && root.Window.window.visible)search.forceActiveFocus();}
    function activateResult(key){if(visible && root.Window.window && root.Window.window.visible &&
                showingResults)launchKey(key,false);}
    function resultDescription(item){const text=item.subtitle || "";
        return item.kind==="file"?text.replace(Quickshell.env("HOME"),"~"):text;}
    function resultKey(item){return item?item.kind+":"+(item.path || item.id)+":"+(item.token || ""):"";}
    onSelectedIndexChanged:selectedKey=resultKey(results[selectedIndex])
    readonly property var service: shell.search
    readonly property bool showingResults: provider==="Clipboard" || gridMode || search.text.trim().length>0 ||
        provider==="Actions"
    ClipboardState {id:clipboard;active:root.visible && root.provider==="Clipboard" &&
            root.providerEnabled("Clipboard")}
    readonly property bool splitPreview: previewOpen && width>=740
    readonly property var current: results[selectedIndex] || null
    readonly property var actions: [
        {id:"text-tools",title:"Text Tools",subtitle:"Dictionary, read aloud and shared replacements",glyph:"document",
            enabled:true},
        {id:"overview",title:"Window Overview",subtitle:"Windows, workspaces and displays",glyph:"screen",enabled:true},
        {id:"focus",title:shell.notifications.dnd?"Turn Focus Off":"Turn Focus On",subtitle:shell.notifications.dnd?"Resume notification banners":"Silence notification banners",glyph:"moon",enabled:shell.notifications.available},
        {id:"mute",title:shell.audioState.muted?"Unmute Sound":"Mute Sound",subtitle:"Change the current sound output",
            glyph:"speaker",enabled:shell.audioState.available},
        {id:"up",title:"Increase Volume",subtitle:"Raise volume by 5%",glyph:"speaker",
            enabled:shell.audioState.available},
        {id:"down",title:"Decrease Volume",subtitle:"Lower volume by 5%",glyph:"speaker-low",
            enabled:shell.audioState.available},
        {id:"emoji",title:"Emoji & Symbols",subtitle:"Open the Character Viewer",glyph:"grid",enabled:true},
        {id:"capture",title:"Take a Screenshot",subtitle:"Open screenshot capture options",glyph:"capture",
            enabled:true},
        {id:"controls",title:"Open Control Centre",subtitle:"Sound, connectivity and display controls",glyph:"controls",
            enabled:true},
        {id:"calendar",title:"Open Calendar",subtitle:"Show calendar and notifications",glyph:"calendar",enabled:true},
        {id:"lock",title:"Lock Screen",subtitle:"Lock this desktop session",glyph:"lock",enabled:true}
    ]
    property var results: {
        const query=search.text.toLowerCase().trim(),words=query.split(/\s+/).filter(Boolean);
        const match=text=>words.every(w=>text.toLowerCase().includes(w));
        let apps=providerEnabled("Applications")?shell.entries.filter(e=>!e.noDisplay &&
                match(shell.appLabel(e)+" "+e.id+" "+(e.genericName || "")))
            .sort((a,b)=>Number(shell.appLabel(b).toLowerCase().startsWith(query))-Number(shell.appLabel(a).toLowerCase().startsWith(query)) || shell.appLabel(a).localeCompare(shell.appLabel(b)))
            .map(e=>({kind:"app",id:e.id,title:shell.appLabel(e),subtitle:e.genericName || "Application",entry:e})):[];
        let menuRows=[];
        const exported=shell.exportedMenu;
        function collect(node,parents){
            if(!node.visible || !node.enabled)return;
            const title=exported.label(node.label),parts=parents.concat(title?[title]:[]);
            if(!node.submenu && !node.separator && title && match(parts.join(" ")))menuRows.push({kind:"menu-command",id:node.id,token:exported.state.token,title:title,subtitle:parts.join(" › "),glyph:"list"});
            for(const child of node.children || [])collect(child,parts);
        }
        if(providerEnabled("Actions") && exported.state.menu)for(const child of exported.state.menu.children)collect(
            child,[]);
        let actionRows=providerEnabled("Actions")?actions.filter(a=>a.enabled && match(a.title+" "+a.subtitle)).map(a=>
                Object.assign({kind:"action"},a)):[];
        if(provider==="Clipboard")return clipboard.entries.map(e=>({kind:"clipboard",id:e.id,title:e.text,
                    subtitle:"Clipboard history · Select to copy",glyph:"document"}));
        if(provider==="Applications")return apps;
        if(provider==="Files")return providerEnabled("Files")?service.files:[];
        if(provider==="Actions")return actionRows.concat(menuRows);
        if(!query)return [];
        return apps.slice(0,6).concat(providerEnabled("Files")?service.files.slice(0,12):[],actionRows.slice(0,5),
            menuRows.slice(0,8));
    }
    FontMetrics {id:resultTitleMetrics;font.family:Theme.font;font.pixelSize:Theme.textSize(14)}
    FontMetrics {id:resultSubtitleMetrics;font.family:Theme.font;font.pixelSize:Theme.textRole("caption")}
    readonly property int listRowHeight:Math.max(50,Math.ceil(resultTitleMetrics.height+resultSubtitleMetrics.height+
                21))
    readonly property int gridRowHeight:Math.max(100,Math.ceil(83+Theme.textSize(11)))
    readonly property int clipboardControlsHeight:provider==="Clipboard" && clipboard.enabled?Math.max(34,
        clipboardControls.implicitHeight+4):0
    width:Math.min(previewOpen?920:660,parent ? parent.width-32 : 660)
    height:footer.y+footer.height+12
    radius:22
    onVisibleChanged: if(!visible){if(provider!=="Clipboard" && search.text.trim())queryHistory.request("record",
            search.text);}else {
        provider="All";historyIndex=-1;historyDraft="";search.text="";selectedIndex=0;gridMode=false;previewOpen=false;
        service.search("");search.forceActiveFocus();
    }
    onCurrentChanged: if(visible && previewOpen)service.requestPreview(current && current.kind==="file"?current.path:"",
        current?current.token:"")
    onPreviewOpenChanged:if(visible)service.requestPreview(previewOpen && current && current.kind==="file"?current.path:"",current?current.token:"")
    onResultsChanged: {
        // Read the same source as results; queryText can notify after this handler.
        const changedQuery=selectionQuery!==search.text;
        selectionQuery=search.text;
        const previous=changedQuery?"":selectedKey;
        const index=results.findIndex(item=>resultKey(item)===previous);
        selectedIndex=index>=0?index:previous?-1:changedQuery?0:selectedIndex<0?-1:0;
        selectedKey=resultKey(results[selectedIndex]);
    }
    Connections {target:root.service;function onOpened(){if(root.visible)root.closeRequested();}function onBrowseRequested(path){if(root.visible){root.closeRequested();root.shell.openFiles(path);}}}
    function status() {return {query:search.text,provider:provider,count:results.length,selected:selectedIndex,kind:current?current.kind:"",preview:previewOpen,previewType:service.preview.type || "",grid:gridMode};}
    function setProvider(name) {if(!providerChoices.includes(name))return;provider=name;gridMode=false;selectedKey="";selectedIndex=0;search.forceActiveFocus();if(name==="Clipboard"){previewOpen=false;clipboard.search(search.text);}else if(providerEnabled("Files") && (name==="Files" || name==="All"))service.search(search.text);}
    function cycleProvider() {const choices=providerChoices;setProvider(choices[(choices.indexOf(provider)+1)%choices.length]);}
    function activatePreviewKey(key,parent){if(key && key===resultKey(current))launchKey(key,parent);}
    function launchKey(key,parent){const index=results.findIndex(item=>resultKey(item)===key);if(index>=0)launch(index,parent);}
    function launch(index, parent) {
        if(index<0 || index>=results.length || service.opening)return;
        const item=results[index];
        if(item.kind==="clipboard"){if(!clipboard.busy)clipboard.copy(item.id);return;}
        if(item.kind==="file"){service.open(item.path,!!parent,item.token,!!(parent || item.folder));return;}
        if(item.kind==="menu-command"){
            closeRequested();root.shell.exportedMenu.activateCaptured(item.token,item.id);return;
        }
        closeRequested();
        activation.item=item;activation.restart();
    }
    Timer {id:activation;property var item;interval:100;onTriggered: {
        if(item.kind==="app"){root.shell.activate(item.entry,true);return;}
        switch(item.id) {
        case "text-tools":root.shell.openTextTools();break;
        case "overview":root.shell.openOverview(false);break;
        case "focus":root.shell.notifications.command({action:"dnd"});break;
        case "mute":root.shell.audioKey("mute");break;
        case "up":root.shell.audioKey("up");break;
        case "down":root.shell.audioKey("down");break;
        case "controls":root.shell.showMenu("Controls");break;
        case "calendar":root.shell.showMenu("Date");break;
        case "emoji":AppLaunch.run(["lumen-character-viewer"]);break;
        case "capture":AppLaunch.run(["lumen-conveniences","capture"]);break;
        case "lock":AppLaunch.run(["lumen-lock"]);break;
        }
    }}
    function moveSelection(delta) {
        selectedIndex=Math.max(0,Math.min(results.length-1,selectedIndex+delta));
        resultsView.reveal(selectedIndex);
    }
    function fileIcon(item) {
        if(item.folder)return "folder";
        if((item.mime || "").startsWith("image/"))return "image-x-generic";
        if(item.mime==="application/pdf")return "application-pdf";
        return "text-x-generic";
    }
    function icon(item) {return item.kind==="app"?shell.appIcon(item.entry):Quickshell.iconPath(fileIcon(item),true) || Qt.resolvedUrl("icons/application.svg");}
    function metadata(item) {
        if(!item || item.kind!=="file")return "";
        const size=item.folder?"Folder":item.size<1024?item.size+" bytes":item.size<1048576?(item.size/1024).toFixed(1)+" KB":(item.size/1048576).toFixed(1)+" MB";
        return size+" · "+new Date(item.mtime*1000).toLocaleDateString();
    }
    LauncherSearch {
        id: searchArea
        launcher: root
        clipboard: root.clipboardState
    }
    readonly property alias clipboardState: clipboard
    readonly property alias search: searchArea.field
    LauncherFilters {
        id: filters
        launcher: root
        y: searchArea.height
    }
    Item {
        id:resultArea;y:filters.y+filters.height;width:parent.width
        height:Math.min(Math.max(40,(root.parent?root.parent.height:1000)-32-searchArea.height-filters.height-footer.height-root.clipboardControlsHeight-12),Math.max(100,(root.parent?root.parent.height:1000)-Theme.barHeight-230),!root.showingResults?0:root.previewOpen?330:root.provider==="Clipboard" && !clipboard.enabled?140:root.results.length===0?90:root.gridMode?Math.min(300,Math.ceil(root.results.length/5)*root.gridRowHeight):Math.min(330,root.results.length*root.listRowHeight))
        LauncherResults {
            id: resultsView
            launcher: root
            clipboard: root.clipboardState
        }
        LauncherPreview { launcher: root }
    }
    Row {
        id:clipboardControls
        visible:root.provider==="Clipboard" && clipboard.enabled
        x:20;y:resultArea.y+resultArea.height;spacing:8
        DialogButton {text:"Clear History";enabled:!clipboard.busy;onClicked:clipboard.clear()}
        DialogButton {text:"Disable History";enabled:!clipboard.busy;onClicked:clipboard.disable()}
    }
    Item {
        id:footer;y:resultArea.y+resultArea.height+root.clipboardControlsHeight;width:parent.width;height:Math.max(40,footerHint.y+footerHint.implicitHeight+5)
        Rectangle {x:16;width:parent.width-32;height:1;color:Theme.hairline}
        PanelLabel {id:footerStatus;x:22;y:7;width:parent.width-44;wrapMode:Text.WordWrap;text:(root.provider==="Clipboard"?(clipboard.error || clipboard.message || (clipboard.busy?"Loading clipboard history…":clipboard.enabled?"Select a result to copy. Paste explicitly in the destination.":"Clipboard history requires your consent.")):"") || root.service.error || (root.service.opening?"Opening…":root.service.scanning?"Indexing files · "+root.service.indexed.toLocaleString()+" found":root.service.limited?"Index limit reached · Some files are not included":root.service.unreadable?"Some folders could not be read":root.showingResults?root.results.length+(root.service.more?"+":"")+(root.results.length===1?" result":" results"):"Search apps, files and actions");textFormat:Text.PlainText;font.pixelSize:Theme.textSize(10);color:Theme.colors.muted}
        PanelLabel {id:footerHint;x:22;y:Math.max(23,footerStatus.y+footerStatus.implicitHeight+4);width:parent.width-44;wrapMode:Text.WordWrap;text:root.provider==="Clipboard"?"↑↓ to select   Return to copy   Tab for controls   Escape to close":"↑↓ to select   Return to open   Ctrl+Tab for categories   Escape to close";font.pixelSize:Theme.textSize(10);color:Theme.colors.muted}
    }
}
