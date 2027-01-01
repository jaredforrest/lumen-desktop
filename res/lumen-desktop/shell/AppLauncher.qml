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
    function recallHistory(delta){if(!queryHistory.enabled || !queryHistory.queries.length)return;
        if(historyIndex<0)historyDraft=search.text;historyIndex=Math.max(-1,Math.min(queryHistory.queries.length-1,
            historyIndex+delta));search.text=historyIndex<0?historyDraft:queryHistory.queries[historyIndex];
        search.cursorPosition=search.text.length;}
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
    LauncherQuery { id: queryModel; launcher: root; clipboard: root.clipboardState }
    readonly property alias actions: queryModel.actions
    property alias results: queryModel.results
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
    onPreviewOpenChanged:if(visible)service.requestPreview(
        previewOpen && current && current.kind==="file"?current.path:"",current?current.token:"")
    onResultsChanged: {
        // Read the same source as results; queryText can notify after this handler.
        const changedQuery=selectionQuery!==search.text;
        selectionQuery=search.text;
        const previous=changedQuery?"":selectedKey;
        const index=results.findIndex(item=>resultKey(item)===previous);
        selectedIndex=index>=0?index:previous?-1:changedQuery?0:selectedIndex<0?-1:0;
        selectedKey=resultKey(results[selectedIndex]);
    }
    Connections {target:root.service;function onOpened(){if(root.visible)root.closeRequested();
        }function onBrowseRequested(path){if(root.visible){root.closeRequested();root.shell.openFiles(path);}}}
    function status() {return {query:search.text,provider:provider,count:results.length,selected:selectedIndex,
            kind:current?current.kind:"",preview:previewOpen,previewType:service.preview.type || "",grid:gridMode};}
    function setProvider(name) {if(!providerChoices.includes(name))return;provider=name;
        gridMode=false;selectedKey="";selectedIndex=0;search.forceActiveFocus();
        if(name==="Clipboard"){previewOpen=false;clipboard.search(search.text);
        }else if(providerEnabled("Files") && (name==="Files" || name==="All"))service.search(search.text);}
    function cycleProvider() {const choices=providerChoices;
        setProvider(choices[(choices.indexOf(provider)+1)%choices.length]);}
    function activatePreviewKey(key,parent){if(key && key===resultKey(current))launchKey(key,parent);}
    function launchKey(key,parent){const index=results.findIndex(item=>resultKey(item)===key);
        if(index>=0)launch(index,parent);}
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
    function icon(item) {return item.kind==="app"?shell.appIcon(item.entry):Quickshell.iconPath(fileIcon(item),
            true) || Qt.resolvedUrl("icons/application.svg");}
    function metadata(item) {
        if(!item || item.kind!=="file")return "";
        const size=item.folder?"Folder":item.size<1024?item.size+" bytes":item.size<1048576?(
            item.size/1024).toFixed(1)+" KB":(item.size/1048576).toFixed(1)+" MB";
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
        height:Math.min(Math.max(40,(root.parent?root.parent.height:
                1000)-32-searchArea.height-filters.height-footer.height-root.clipboardControlsHeight-12),
            Math.max(100,(root.parent?root.parent.height:1000)-Theme.barHeight-230),
            !root.showingResults?0:root.previewOpen?330:root.provider==="Clipboard" &&
                !clipboard.enabled?140:root.results.length===0?90:root.gridMode?Math.min(300,Math.ceil(
                root.results.length/5)*root.gridRowHeight):Math.min(330,root.results.length*root.listRowHeight))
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
        id:footer;y:resultArea.y+resultArea.height+root.clipboardControlsHeight;
        width:parent.width;height:Math.max(40,footerHint.y+footerHint.implicitHeight+5)
        Rectangle {x:16;width:parent.width-32;height:1;color:Theme.hairline}
        PanelLabel {id:footerStatus;x:22;y:7;width:parent.width-44;wrapMode:Text.WordWrap;
            text:(root.provider==="Clipboard"?(clipboard.error || clipboard.message || (
                clipboard.busy?"Loading clipboard history…":clipboard.enabled?
                "Select a result to copy. Paste explicitly in the destination.":
                "Clipboard history requires your consent.")):"") || root.service.error || (root.service.opening?
                "Opening…":root.service.scanning?"Indexing files · "+root.service.indexed.toLocaleString()+" found":
                root.service.limited?"Index limit reached · Some files are not included":root.service.unreadable?
                "Some folders could not be read":root.showingResults?root.results.length+(root.service.more?"+":"")+(
                root.results.length===1?" result":" results"):"Search apps, files and actions");
            textFormat:Text.PlainText;font.pixelSize:Theme.textSize(10);color:Theme.colors.muted}
        PanelLabel {id:footerHint;x:22;y:Math.max(23,footerStatus.y+footerStatus.implicitHeight+4);
            width:parent.width-44;wrapMode:Text.WordWrap;
            text:root.provider==="Clipboard"?"↑↓ to select   Return to copy   Tab for controls   Escape to close":
                "↑↓ to select   Return to open   Ctrl+Tab for categories   Escape to close";
            font.pixelSize:Theme.textSize(10);color:Theme.colors.muted}
    }
}
