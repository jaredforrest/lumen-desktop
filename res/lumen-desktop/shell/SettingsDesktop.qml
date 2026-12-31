import QtQuick
import QtQuick.Controls
import QtQuick.Window
import Quickshell

Column {
    required property var controller
    visible:controller.page==="Desktop & Dock";width:parent.width;spacing:12
    ClockSettings {width:parent.width;service:controller.service}
    HotCornerSettings {width:parent.width}
    PanelLabel {text:"Desktop files";font.weight:Font.DemiBold}
    SpaceSettingsPane {width:parent.width;policy:controller.shell.displaySpaces || null}
    SettingsToggle {objectName:"settings-control-show-files-on-the-desktop";width:parent.width;
        text:"Show files on the desktop";detail:"Display the configured Desktop folder on the primary display";
        checked:controller.service.desktopPreferences.showFiles===true;
        enabled:controller.service.available && !controller.interactionBusy;
        onClicked:controller.service.setDesktopPreference("showFiles",checked)}
    DesktopComboBox {objectName:"settings-control-sort-desktop-files";width:parent.width;
        model:["Name","Modified","Size","Kind"];
        currentIndex:["name","modified","size","kind"].indexOf(controller.service.desktopPreferences.fileSort ||
                "name");enabled:controller.service.available && !controller.interactionBusy;
        Accessible.name:"Sort desktop files";
        onActivated:index=>controller.service.setDesktopPreference("fileSort",["name","modified","size","kind"][index])}
    SettingsToggle {objectName:"settings-control-descending-desktop-order";width:parent.width;
        text:"Descending desktop order";checked:controller.service.desktopPreferences.fileDescending===true;
        enabled:controller.service.available && !controller.interactionBusy;
        onClicked:controller.service.setDesktopPreference("fileDescending",checked)}
    PanelLabel {text:"Windows";font.weight:Font.DemiBold}
    PanelLabel {text:"Application windows in a group"}
    DesktopComboBox {
        objectName:"settings-control-group-window-presentation";width:parent.width
        model:["All together","One at a time"]
        currentIndex:["all_together","one_at_a_time"].indexOf(controller.service.windowsPreferences.groupWindowMode ||
                "all_together")
        enabled:controller.service.available && !controller.interactionBusy &&
            !!controller.shell.windowGroupPresentation && controller.shell.windowGroupPresentation.available===true &&
            controller.shell.windowGroupPresentation.presentationSupported===true &&
            controller.shell.windowGroupPresentation.locked===false
        Accessible.name:"Application windows in a group"
        Accessible.description:"Show each application's windows all together or one at a time in the selected group"
        onActivated:index=>controller.service.setWindowPreference("groupWindowMode",
            ["all_together","one_at_a_time"][index])
    }
    PanelLabel {width:parent.width;wrapMode:Text.WordWrap;color:Theme.colors.muted;font.pixelSize:Theme.textSize(11);text:!controller.shell.windowGroupPresentation || controller.shell.windowGroupPresentation.presentationSupported!==true?"This desktop session does not support group window presentation.":controller.shell.windowGroupPresentation.locked?"Group window presentation is unavailable while locked.":"One at a time keeps the most recently focused window of each application and its dialogs visible. Other windows retain their placement."}
    PanelLabel {width:parent.width;wrapMode:Text.WordWrap;visible:!!controller.shell.windowGroupPresentationError;
        text:controller.shell.windowGroupPresentationError || "";color:Theme.errorText}
    Button {text:"Retry group presentation";visible:!!controller.shell.windowGroupPresentationError;
        enabled:!!controller.shell.windowGroupPresentation &&
            controller.shell.windowGroupPresentation.available===true &&
            controller.shell.windowGroupPresentation.presentationSupported===true &&
            controller.shell.windowGroupPresentation.locked===false;onClicked:controller.shell.retryGroupPresentation();
        Accessible.name:"Retry group presentation"}
    SettingsToggle {objectName:"settings-control-leave-margins-around-tiled-windows";width:parent.width;
        text:"Leave margins around tiled windows";checked:controller.service.windowsPreferences.tileMargins!==false;
        enabled:controller.service.available && !controller.interactionBusy;
        onClicked:controller.service.setWindowPreference("tileMargins",checked)}
    SettingsToggle {objectName:"settings-control-drag-windows-to-screen-edges-to-tile";width:parent.width;
        text:"Drag windows to screen edges to tile";checked:controller.service.windowsPreferences.edgeTiling!==false;
        enabled:controller.service.available && !controller.interactionBusy;
        onClicked:controller.service.setWindowPreference("edgeTiling",checked)}
    SettingsToggle {objectName:"settings-control-hold-option-while-dragging-to-tile";width:parent.width;
        text:"Hold Option while dragging to tile";checked:controller.service.windowsPreferences.optionTiling!==false;
        enabled:controller.service.available && !controller.interactionBusy;
        onClicked:controller.service.setWindowPreference("optionTiling",checked)}
    SettingsToggle {objectName:"settings-control-drag-windows-to-the-menu-bar-to-fill-the-screen";width:parent.width;
        text:"Drag windows to the menu bar to fill the screen";
        checked:controller.service.windowsPreferences.topEdgeFill!==false;
        enabled:controller.service.available && !controller.interactionBusy;
        onClicked:controller.service.setWindowPreference("topEdgeFill",checked)}
    SettingsToggle {objectName:"settings-control-hold-a-window-at-the-top-edge-to-open-overview";width:parent.width;
        text:"Hold a window at the top edge to open Overview";
        checked:controller.service.windowsPreferences.topEdgeOverview!==false;
        enabled:controller.service.available && !controller.interactionBusy;
        onClicked:controller.service.setWindowPreference("topEdgeOverview",checked)}
    PanelLabel {text:"Tile gap: "+Math.round(tileGapSlider.value)}
    SystemSlider {objectName:"settings-control-tile-gap";id:tileGapSlider;width:parent.width;from:0;to:32;stepSize:1;
        value:controller.service.windowsPreferences.tileGap ?? 8;
        enabled:controller.service.available && !controller.interactionBusy &&
            controller.service.windowsPreferences.tileMargins!==false;Accessible.name:"Tile gap";
        onMoved:if(!pressed)controller.service.setWindowPreference("tileGap",Math.round(value));
        onPressedChanged:if(!pressed && Math.round(value)!==(
                controller.service.windowsPreferences.tileGap ?? 8))controller.service.setWindowPreference("tileGap",
            Math.round(value))}
    SettingsToggle {objectName:"settings-control-remember-owned-window-geometry";width:parent.width;
        text:"Remember Settings and Calendar window placement";
        checked:!!controller.service.windowsPreferences.rememberOwnedGeometry;
        enabled:controller.service.available && !controller.interactionBusy;
        onClicked:controller.service.setWindowPreference("rememberOwnedGeometry",checked)}
    PanelLabel {text:"Double-click a title bar to"}
    DesktopComboBox {objectName:"settings-control-title-bar-double-click-action";width:parent.width;
        model:["Fill","Zoom","Minimize","Do nothing"];
        currentIndex:["fill","zoom","minimize",
            "none"].indexOf(controller.service.windowsPreferences.titlebarDoubleClick || "fill");
        enabled:controller.service.available && !controller.interactionBusy;
        Accessible.name:"Title bar double-click action";
        onActivated:index=>controller.service.setWindowPreference("titlebarDoubleClick",
            ["fill","zoom","minimize","none"][index])}
    PanelLabel {text:"Dock position"}
    DesktopComboBox {objectName:"settings-control-dock-position";width:parent.width;model:["Bottom","Left","Right"];
        currentIndex:["bottom","left","right"].indexOf(controller.service.preferences.dockPosition || "bottom");
        enabled:controller.service.available && !controller.interactionBusy;Accessible.name:"Dock position";
        onActivated:index=>controller.service.setPreference("dockPosition",["bottom","left","right"][index])}
    PanelLabel {text:"Dock size"}
    DesktopComboBox {objectName:"settings-control-dock-size";width:parent.width;model:["Small","Medium","Large"];
        currentIndex:(controller.service.preferences.dockSize || 48)<40?0:(controller.service.preferences.dockSize ||
                48)>60?2:1;enabled:controller.service.available && !controller.interactionBusy;
        Accessible.name:"Dock size";onActivated:index=>controller.service.setPreference("dockSize",[32,48,72][index])}
    PanelLabel {text:"Minimized windows";font.pixelSize:13;color:Theme.colors.text}
    DesktopComboBox {objectName:"settings-control-minimized-window-destination";width:parent.width;
        model:["In application icon","Separate window entries"];
        currentIndex:controller.service.preferences.dockMinimizeDestination==="windows"?1:0;
        enabled:controller.service.available && !controller.interactionBusy;
        Accessible.name:"Minimized window destination";
        onActivated:index=>controller.service.setPreference("dockMinimizeDestination",["application","windows"][index])}
    SettingsToggle {objectName:"settings-control-automatically-hide-the-dock";width:parent.width;
        text:"Automatically hide the Dock";checked:!!controller.service.preferences.dockAutoHide;
        enabled:controller.service.available && !controller.interactionBusy;
        onClicked:controller.service.setPreference("dockAutoHide",checked)}
    PanelLabel {text:"Dock files";font.weight:Font.DemiBold}
    Repeater {model:controller.service.preferences.dockFiles || []
        Row {required property string modelData;required property int index;width:parent.width;spacing:8
            PanelLabel {width:parent.width-90;height:30;verticalAlignment:Text.AlignVCenter;text:modelData;
                textFormat:Text.PlainText;elide:Text.ElideMiddle}
            DialogButton {width:82;text:"Remove";enabled:controller.service.available && !controller.interactionBusy;
                onClicked:controller.service.setPreference("dockFiles",
                    controller.service.preferences.dockFiles.filter((_,i)=>i!==index))}
        }
    }
    Row {width:parent.width;spacing:8
        DesktopTextField {objectName:"settings-control-add-file-to-dock";id:dockFilePath;width:parent.width-90;
            placeholderText:"/absolute/file/path";Accessible.name:"Add file to Dock";color:Theme.colors.text;
            background:Rectangle {radius:6;color:Theme.colors.field;
                border.color:dockFilePath.activeFocus?Theme.colors.accent:Theme.hairline}}
        DialogButton {width:82;text:"Add File";
            enabled:controller.service.available && !controller.interactionBusy && dockFilePath.text.startsWith("/") &&
                !(controller.service.preferences.dockFiles || []).includes(dockFilePath.text);
            onClicked:{controller.service.setPreference("dockFiles",
                    (controller.service.preferences.dockFiles || []).concat([dockFilePath.text]));
                dockFilePath.text="";}}
    }
    PanelLabel {text:"Dock folders";font.weight:Font.DemiBold}
    Repeater {model:controller.service.preferences.dockFolders || []
        Column {required property var modelData;required property int index;width:parent.width;spacing:4
            PanelLabel {width:parent.width;text:modelData.path;textFormat:Text.PlainText;elide:Text.ElideMiddle}
            Row {width:parent.width;spacing:5
                DesktopComboBox {width:(parent.width-10)/3;model:["Name","Modified","Size","Type"];
                    currentIndex:["name","modified","size","type"].indexOf(modelData.sort || "modified");
                    enabled:controller.service.available && !controller.interactionBusy;
                    Accessible.name:"Sort folder "+modelData.path;
                    onActivated:choice=>{const folders=controller.service.preferences.dockFolders.slice();
                        folders[index]=Object.assign({},modelData,{sort:["name","modified","size","type"][choice]});
                        controller.service.setPreference("dockFolders",folders);}}
                DesktopComboBox {width:(parent.width-10)/3;model:["Automatic","List","Grid"];
                    currentIndex:["auto","list","grid"].indexOf(modelData.presentation || "auto");
                    enabled:controller.service.available && !controller.interactionBusy;
                    Accessible.name:"Folder presentation "+modelData.path;
                    onActivated:choice=>{const folders=controller.service.preferences.dockFolders.slice();
                        folders[index]=Object.assign({},modelData,{presentation:["auto","list","grid"][choice]});
                        controller.service.setPreference("dockFolders",folders);}}
                DialogButton {width:(parent.width-10)/3;text:"Remove";
                    enabled:controller.service.available && !controller.interactionBusy;
                    onClicked:controller.service.setPreference("dockFolders",
                        controller.service.preferences.dockFolders.filter((_,i)=>i!==index))}
            }
        }
    }
    Row {width:parent.width;spacing:8
        DesktopTextField {objectName:"settings-control-add-folder-to-dock";id:dockFolderPath;width:parent.width-90;
            placeholderText:"/absolute/folder/path";Accessible.name:"Add folder to Dock";color:Theme.colors.text;
            background:Rectangle {radius:6;color:Theme.colors.field;
                border.color:dockFolderPath.activeFocus?Theme.colors.accent:Theme.hairline}}
        DialogButton {width:82;text:"Add Folder";enabled:controller.service.available && !controller.interactionBusy && dockFolderPath.text.startsWith("/") && !(controller.service.preferences.dockFolders || []).some(f=>f.path===dockFolderPath.text);onClicked:{controller.service.setPreference("dockFolders",(controller.service.preferences.dockFolders || []).concat([{path:dockFolderPath.text,sort:"modified",descending:true,presentation:"auto"}]));dockFolderPath.text="";}}
    }
    PanelLabel {text:"Show scroll bars"}
    DesktopComboBox {objectName:"settings-control-show-scroll-bars";width:parent.width;
        model:["Automatically","When scrolling","Always"];
        currentIndex:["auto","when_scrolling","always"].indexOf(controller.service.preferences.scrollbars || "auto");
        enabled:controller.service.available && !controller.interactionBusy;Accessible.name:"Show scroll bars";
        onActivated:index=>controller.service.setPreference("scrollbars",["auto","when_scrolling","always"][index])}
    PanelLabel {text:"Sidebar icon size"}
    DesktopComboBox {objectName:"settings-control-sidebar-icon-size";width:parent.width;
        model:["Small","Medium","Large"];
        currentIndex:["small","medium","large"].indexOf(controller.service.preferences.sidebarIconSize || "medium");
        enabled:controller.service.available && !controller.interactionBusy;Accessible.name:"Sidebar icon size";
        onActivated:index=>controller.service.setPreference("sidebarIconSize",["small","medium","large"][index])}
    SettingsToggle {objectName:"settings-control-show-recent-applications";width:parent.width;
        text:"Show recent applications";detail:"Include recently used apps after pinned apps";
        checked:controller.service.preferences.dockRecentApps!==false;
        enabled:controller.service.available && !controller.interactionBusy;
        onClicked:controller.service.setPreference("dockRecentApps",checked)}
    SettingsToggle {objectName:"settings-control-show-indicators-for-open-applications";width:parent.width;
        text:"Show indicators for open applications";checked:controller.service.preferences.dockIndicators!==false;
        enabled:controller.service.available && !controller.interactionBusy;
        onClicked:controller.service.setPreference("dockIndicators",checked)}
    SettingsToggle {objectName:"settings-control-magnification";width:parent.width;text:"Magnification";
        detail:"Enlarge Dock icons when you move the pointer over them";
        checked:!!controller.service.preferences.dockMagnification;
        enabled:controller.service.available && !controller.interactionBusy;
        onClicked:controller.service.setPreference("dockMagnification",checked)}
}
