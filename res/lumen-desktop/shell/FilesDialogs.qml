import QtQuick
import QtQuick.Controls
import QtQuick.Window
import Quickshell
import "FileShareIntent.js" as FileShareIntent
Item {
    id:popups
    required property var hostWindow
    readonly property alias tagsEditorItem: tagsEditor
    readonly property alias openWithItem: openWith
    readonly property alias viewOptionsItem: viewOptions
    readonly property alias actionsItem: actions
    readonly property alias actionsAnchorItem: actionsAnchor
    readonly property alias actionRowsItem: actionRows
    Popup {id:tagsEditor;width:Math.min(330,popups.hostWindow.width-40);
        height:Math.min(430,popups.hostWindow.height-40);x:(popups.hostWindow.width-width)/2;
        y:(popups.hostWindow.height-height)/2;modal:true;focus:true;padding:16
        background:Rectangle {radius:12;color:Theme.colors.background;border.color:Theme.outline}
        contentItem:ScrollView {id:tagsEditorScroll;clip:true;ScrollBar.vertical:DesktopScrollBar {}
          Column {width:tagsEditorScroll.availableWidth;spacing:7
            PanelLabel {text:"Colour Tags";font.weight:Font.DemiBold}
            PanelLabel {width:parent.width;wrapMode:Text.WordWrap;
                text:popups.hostWindow.tagsError?popups.hostWindow.tagsError:
                    "Stored in file metadata; filter with tag:red or another colour. Links are not followed.";
                font.pixelSize:Theme.textRole("metadata");color:Theme.colors.muted}
            Repeater {model:popups.hostWindow.colourTags
                CheckBox {required property var modelData;text:modelData.label;
                    checked:popups.hostWindow.selectedTags.includes(modelData.id);
                    enabled:popups.hostWindow.tagsSupported;palette.windowText:Theme.colors.text
                    onToggled:popups.hostWindow.selectedTags=checked?popups.hostWindow.selectedTags.concat(
                        [modelData.id]):popups.hostWindow.selectedTags.filter(tag=>tag!==modelData.id)
                    indicator:Rectangle {width:16;height:16;radius:8;color:parent.modelData.color;
                        border.color:parent.checked?Theme.colors.text:"transparent";border.width:2}
                    contentItem:PanelLabel {text:parent.text;leftPadding:24;verticalAlignment:Text.AlignVCenter}
                }
            }
            Row {spacing:8
                DialogButton {width:100;text:"Cancel";onClicked:tagsEditor.close()}
                DialogButton {width:100;text:"Apply";primary:true;enabled:popups.hostWindow.tagsSupported;
                    onClicked:{tagsEditor.close();
                        popups.hostWindow.service.act("set-tags",{path:popups.hostWindow.tagsTarget,
                            identity:popups.hostWindow.tagsIdentity,tags:popups.hostWindow.selectedTags});}}
            }
        } }
    }
    Popup {id:viewOptions;width:Math.min(340,popups.hostWindow.width-40);
        height:Math.min(380,popups.hostWindow.height-40);x:(popups.hostWindow.width-width)/2;
        y:(popups.hostWindow.height-height)/2;modal:true;focus:true;padding:16
        background:Rectangle {radius:12;color:Theme.colors.background;border.color:Theme.outline}
        contentItem:ScrollView {id:viewOptionsScroll;clip:true;ScrollBar.vertical:DesktopScrollBar {}
          Column {width:viewOptionsScroll.availableWidth;spacing:10
            PanelLabel {text:"View Options";font.weight:Font.DemiBold}
            PanelLabel {width:parent.width;text:"Preferences are saved as defaults for Files windows.";
                wrapMode:Text.WordWrap;font.pixelSize:Theme.textRole("metadata");color:Theme.colors.muted}
            DesktopComboBox {width:parent.width;model:["Name","Modified","Size","Kind"];
                currentIndex:["name","modified","size","kind"].indexOf(popups.hostWindow.service.sort);
                Accessible.name:"Sort files";
                onActivated:index=>{popups.hostWindow.service.sort=["name","modified","size","kind"][index];
                    popups.hostWindow.service.refresh();}}
            SettingsToggle {width:parent.width;text:"Descending order";checked:popups.hostWindow.service.descending;
                onClicked:{popups.hostWindow.service.descending=checked;popups.hostWindow.service.refresh();}}
            SettingsToggle {width:parent.width;text:"Keep folders on top";
                checked:popups.hostWindow.service.foldersFirst;
                onClicked:{popups.hostWindow.service.foldersFirst=checked;popups.hostWindow.service.refresh();}}
            DesktopComboBox {width:parent.width;model:["No groups","Group by kind (list view)"];
                currentIndex:popups.hostWindow.service.groupBy==="kind"?1:0;Accessible.name:"Group files";
                onActivated:index=>{popups.hostWindow.service.groupBy=index===1?"kind":"none";
                    if(index===1)popups.hostWindow.service.viewMode="list";popups.hostWindow.service.refresh();}}
            DialogButton {width:100;text:"Done";onClicked:viewOptions.close()}
        } }
    }
    Popup {id:openWith;
        onClosed:{if(popups.hostWindow.applicationsSelection)popups.hostWindow.service.act("retire-actions",
                {capabilities:[popups.hostWindow.applicationsSelection.capability]});
            popups.hostWindow.applicationsSelection=null;}width:Math.min(360,popups.hostWindow.width-40);
        height:Math.min(380,popups.hostWindow.height-80);x:(popups.hostWindow.width-width)/2;
        y:(popups.hostWindow.height-height)/2;modal:true;focus:true;padding:12
        background:Rectangle {radius:12;color:Theme.colors.background;border.color:Theme.outline}
        contentItem:ListView {clip:true;model:popups.hostWindow.applications;ScrollBar.vertical:DesktopScrollBar {}
            delegate:Row {required property var modelData;width:ListView.view.width;height:38
                CapturedActionButton {width:parent.width-100;text:modelData.name+(modelData.default?" (default)":"");
                    selection:popups.hostWindow.applicationsSelection?Object.assign({},
                        popups.hostWindow.applicationsSelection,{application:modelData.id}):null;
                    onActivatedIntent:captured=>{popups.hostWindow.applicationsSelection=null;openWith.close();
                        popups.hostWindow.service.act("open-with",{capability:captured.capability,
                            choice:captured.choice,application:captured.application});}}
                CapturedActionButton {width:100;height:30;text:"Set Default";
                    selection:popups.hostWindow.applicationsSelection?Object.assign({},
                        popups.hostWindow.applicationsSelection,{application:modelData.id}):null;
                    enabled:!modelData.default;Accessible.name:"Use "+modelData.name+" for this file type";
                    onActivatedIntent:captured=>{popups.hostWindow.applicationsSelection=null;openWith.close();
                        popups.hostWindow.service.act("set-default",{capability:captured.capability,
                            choice:captured.choice,application:captured.application});}}
            }
            PanelLabel {visible:popups.hostWindow.applications.length===0;
                text:"No applications registered for this file";width:parent.width;wrapMode:Text.WordWrap}
        }
    }
    FileShareDialog {id:shareDialog;intentCurrent:value=>FileShareIntent.current(value,
            {path:popups.hostWindow.service.path,tab:popups.hostWindow.activeTabId},popups.hostWindow.selectedPaths,
            popups.hostWindow.service.rows)}
    TrashConfirmation {state:popups.hostWindow.trashService}
    TrashResults {id:trashResults;state:popups.hostWindow.trashService}
    Connections {target:popups.hostWindow.trashService;
        function onErrorChanged(){if(popups.hostWindow.trashService.error)trashResults.open();}
        function onBusyChanged(){if(popups.hostWindow.trashService.busy)trashResults.open();}}
    Item {id:actionsAnchor;width:1;height:1}
    Popup {
        id:actions
        parent:actionsAnchor
        popupType:Popup.Window
        objectName:"files-actions-menu"
        property var sharingIntent:null
        onOpened:{sharingIntent=FileShareIntent.capture({path:popups.hostWindow.service.path,
                    tab:popups.hostWindow.activeTabId},popups.hostWindow.selectedPaths,popups.hostWindow.service.rows);}
        onClosed:sharingIntent=null
        focus:true;width:220;height:Math.min(550,popups.hostWindow.height-70);padding:6;clip:true
        background:Rectangle {radius:10;color:Theme.colors.background;border.color:Theme.outline}
        contentItem:Flickable {contentHeight:actionColumn.height;clip:true;focus:true
          Keys.onDownPressed:popups.hostWindow.stepAction(1)
          Keys.onUpPressed:popups.hostWindow.stepAction(-1)
          ScrollBar.vertical:DesktopScrollBar {}
          Column {id:actionColumn;width:208
            Repeater {id:actionRows
                model:[{label:"Open",action:"open",enabled:!!popups.hostWindow.current},{label:"Open With…",action:"open-with",enabled:!!popups.hostWindow.current && !popups.hostWindow.current.directory},{label:"Share…",action:"share",enabled:popups.hostWindow.selectedPaths.length>0 && popups.hostWindow.selectedPaths.every(p=>popups.hostWindow.service.rows.some(r=>r.path===p && !r.directory)) && popups.hostWindow.service.path!=="trash:"},{label:NearbySharingState.label+" Receiving…",action:"nearby-open",enabled:NearbySharingState.available},{separator:true,label:""},{label:"New Tab",action:"new-tab",enabled:true},{label:"New Window",action:"new-window",enabled:true},{label:"New Folder…",action:"mkdir",enabled:popups.hostWindow.service.writable},{label:"Rename…",action:"rename",enabled:popups.hostWindow.selectedPaths.length>0 && popups.hostWindow.service.path!=="trash:" && !popups.hostWindow.service.working},{separator:true,label:""},{label:"Copy",action:"copy",enabled:!!popups.hostWindow.current},{label:"Cut",action:"move",enabled:!!popups.hostWindow.current},{label:"View Options…",action:"view-options",enabled:true},{label:"Colour Tags…",action:"tags",enabled:popups.hostWindow.selectedPaths.length===1 && popups.hostWindow.service.path!=="trash:"},{label:"Make Symbolic Link",action:"make-link",enabled:popups.hostWindow.selectedPaths.length===1 && popups.hostWindow.service.path!=="trash:" && popups.hostWindow.service.writable},{label:"Duplicate",action:"duplicate",enabled:popups.hostWindow.selectedPaths.length>0 && popups.hostWindow.service.writable && popups.hostWindow.service.path!=="trash:" && !popups.hostWindow.service.working},{label:"Paste",action:"paste",enabled:popups.hostWindow.service.writable},{label:"Paste Keeping Both",action:"paste-both",enabled:popups.hostWindow.service.writable},{label:popups.hostWindow.service.undoLabel || "Undo Last Move",action:"undo",enabled:popups.hostWindow.service.canUndo},{separator:true,label:""},{label:"Put Back",action:"restore",enabled:popups.hostWindow.service.path==="trash:" && !!popups.hostWindow.current},{label:"Delete Permanently…",action:"permanent-delete",enabled:popups.hostWindow.service.path==="trash:" && popups.hostWindow.selectedPaths.length>0 && !popups.hostWindow.trashService.busy},{label:"Empty Trash…",action:"empty-trash",enabled:popups.hostWindow.service.path==="trash:" && !popups.hostWindow.trashService.busy},{label:"Trash Results…",action:"trash-results",enabled:popups.hostWindow.service.path==="trash:"},{label:"Move to Trash…",action:"trash",enabled:popups.hostWindow.service.path!=="trash:" && !!popups.hostWindow.current},{separator:true,label:""},{label:"Go to Folder…",action:"goto",enabled:true},{label:popups.hostWindow.service.hidden?"Hide Hidden Files":"Show Hidden Files",action:"hidden",enabled:true},{label:"Refresh",action:"refresh",enabled:true}]
                ControlRow {
                    objectName:"files-action-"+modelData.action
                    required property var modelData;width:208;height:modelData.separator?9:Math.max(30,implicitHeight);
                    text:modelData.label;Rectangle {visible:!!modelData.separator;x:8;width:parent.width-16;height:1;
                        anchors.verticalCenter:parent.verticalCenter;color:Theme.hairline}
                    enabled:!modelData.separator && modelData.enabled && !popups.hostWindow.service.busy
                    onClicked:{
                        const sharing=actions.sharingIntent;
                        const sharingCurrent=FileShareIntent.current(sharing,
                            {path:popups.hostWindow.service.path,tab:popups.hostWindow.activeTabId},
                            popups.hostWindow.selectedPaths,popups.hostWindow.service.rows);
                        actions.close();const a=modelData.action;
                        if(a==="open")popups.hostWindow.openCurrent();
                        else if(a==="copy" || a==="move")popups.hostWindow.stage(a);
                        else if(a==="paste")popups.hostWindow.service.paste();
                        else if(a==="paste-both")popups.hostWindow.service.paste("keep-both");
                        else if(a==="undo")popups.hostWindow.service.undo();
                        else if(a==="new-tab")popups.hostWindow.newTab();
                        else if(a==="new-window")popups.hostWindow.shell.newFilesWindow(popups.hostWindow.service.path);
                        else if(a==="restore")popups.hostWindow.service.startJob("restore",
                            popups.hostWindow.selectedPaths);
                        else if(a==="permanent-delete")popups.hostWindow.prepareDeletion("selected");
                        else if(a==="empty-trash")popups.hostWindow.prepareDeletion("empty");
                        else if(a==="trash-results"){popups.hostWindow.trashService.refresh();trashResults.open();}
                        else if(a==="open-with")popups.hostWindow.service.act("applications",
                            {path:popups.hostWindow.current.path});
                        else if(a==="share"){
                            if(sharingCurrent)shareDialog.openFor(sharing);
                            else popups.hostWindow.service.error=
                                "The sharing selection changed. Select the files and open the menu again.";
                        }
                        else if(a==="nearby-open" && NearbySharingState.available)AppLaunch.run(["lumen-nearby-sharing",
                                "open"]);
                        else if(a==="duplicate")popups.hostWindow.duplicateSelected();
                        else if(a==="make-link")popups.hostWindow.service.act("make-link",
                            {path:popups.hostWindow.current.path});
                        else if(a==="view-options")viewOptions.open();
                        else if(a==="tags")popups.hostWindow.editTags();
                        else if(a==="hidden"){popups.hostWindow.service.hidden=!popups.hostWindow.service.hidden;
                            popups.hostWindow.service.refresh();}
                        else if(a==="refresh")popups.hostWindow.service.refresh();else popups.hostWindow.dialogFor(a);
                    }
                }
            }
        }
    }
    }
}
