import QtQuick
import QtQuick.Controls
import QtQuick.Window
import Quickshell

Flickable {
    required property var controller
    readonly property alias pageBody: body
    ScreenSaverState {
        id: standaloneSaverPreferences
        active: controller.visible && controller.page === "Screen Saver" && !controller.shell.screenSaverPreferences
    }
    id: scroller
    objectName: "settings-content-scroll"
    clip:true;contentWidth:width;contentHeight:body.height;boundsBehavior:Flickable.StopAtBounds
    onContentHeightChanged:Qt.callLater(controller.revealFocus)
    ScrollBar.vertical:DesktopScrollBar {}
    Rectangle {
        visible:controller.revealedControl!==null && controller.controlId!=="" &&
            controller.revealedControl.ownsSearchHighlight!==true
        x:{if(!controller.revealedControl)return 0;const dependency=controller.revealedControl.x;
            return controller.revealedControl.mapToItem(scroller.contentItem,0,0).x-3;}
        y:{if(!controller.revealedControl)return 0;const dependency=controller.revealedControl.y;
            return controller.revealedControl.mapToItem(scroller.contentItem,0,0).y-3;}
        width:controller.revealedControl?controller.revealedControl.width+6:0
        height:controller.revealedControl?controller.revealedControl.height+6:0
        color:"transparent";border.color:Theme.colors.accent;border.width:2;radius:7;z:5
    }
    Column {
        id:body;width:scroller.width;spacing:16
        PanelLabel {width:parent.width;wrapMode:Text.WordWrap;visible:controller.interactionBusy;
            text:controller.service.applying===true?"Saving your preferences…":"Loading your preferences…";
            font.pixelSize:Theme.textSize(11);color:Theme.colors.muted}
        PanelLabel {width:parent.width;visible:controller.service.deploymentMessage!=="";
            text:controller.service.deploymentMessage;wrapMode:Text.WordWrap;color:Theme.colors.muted}
        PanelLabel {width:parent.width;
            visible:controller.deploymentDetails && controller.service.deployment.state==="failed";
            text:controller.service.deployment.message || "";wrapMode:Text.WordWrap;color:Theme.colors.muted}
        ControlRow {width:parent.width;visible:controller.service.deployment.state==="failed";
            text:controller.deploymentDetails?"Hide Update Details":"Show Update Details";
            onClicked:controller.deploymentDetails=!controller.deploymentDetails}
        ControlRow {width:parent.width;visible:controller.service.deployment.state==="failed";
            text:"Retry System Update";onClicked:controller.service.retryDeployment()}
        PanelLabel {visible:controller.service.error!=="" || controller.service.warning!=="";
            text:controller.service.error || controller.service.warning;wrapMode:Text.WordWrap;width:parent.width;
            color:Theme.colors.muted}
        SettingsAppearance { controller: scroller.controller }
        SettingsDesktop { controller: scroller.controller }
        Column {
            visible:controller.page==="Accessibility";width:parent.width;spacing:12
            PanelLabel {width:parent.width;text:"Interface text size";wrapMode:Text.Wrap;font.weight:Font.DemiBold}
            DesktopComboBox {objectName:"settings-text-size";width:parent.width;model:["Default (100%)","Larger (115%)","Large (130%)","Largest (150%)"];currentIndex:[1,1.15,1.3,1.5].indexOf(controller.service.preferences.textScale || 1);Accessible.name:"Interface text size";enabled:controller.service.available && !controller.interactionBusy;onActivated:index=>controller.service.setPreference("textScale",[1,1.15,1.3,1.5][index])}
            PanelLabel {width:parent.width;wrapMode:Text.Wrap;text:"Enlarges shared desktop text and supported controls. Individual app interfaces and output scaling have separate settings.";color:Theme.colors.muted}
            SettingsToggle {objectName:"settings-increase-contrast";width:parent.width;text:"Increase contrast";
                detail:"Stronger text and boundaries with opaque desktop materials";
                checked:!!controller.service.preferences.increaseContrast;
                enabled:controller.service.available && !controller.interactionBusy;
                onClicked:controller.service.setPreference("increaseContrast",checked)}
            SettingsToggle {objectName:"settings-control-reduce-transparency";width:parent.width;
                text:"Reduce transparency";detail:"Use opaque desktop sidebars and popovers";
                checked:!!controller.service.preferences.reduceTransparency;
                enabled:controller.service.available && !controller.interactionBusy;
                onClicked:controller.service.setPreference("reduceTransparency",checked)}
            SettingsToggle {objectName:"settings-reduce-motion";width:parent.width;text:"Reduce motion";
                detail:"Reduce desktop interface animations";checked:!!controller.service.preferences.reduceMotion;
                enabled:controller.service.available && !controller.interactionBusy;
                onClicked:controller.service.setPreference("reduceMotion",checked)}
            ShortcutEditorPane {width:parent.width;active:controller.visible && controller.page==="Accessibility"}
            Column {
                objectName:"settings-effective-shortcuts";activeFocusOnTab:true;Accessible.role:Accessible.Grouping;
                Accessible.name:"Effective Shortcuts";width:parent.width;spacing:6
                PanelLabel {text:"Effective Shortcuts";font.weight:Font.DemiBold}
                PanelLabel {width:parent.width;wrapMode:Text.Wrap;color:Theme.colors.muted;text:controller.shell.shortcuts && controller.shell.shortcuts.available?"Effective bindings supplied by system configuration. Rebuild the configuration to change them.":controller.shell.shortcuts && controller.shell.shortcuts.error?controller.shell.shortcuts.error:"Configured shortcut information is unavailable."}
                Repeater {
                    model:controller.shell.shortcuts && controller.shell.shortcuts.available?
                        controller.shell.shortcuts.bindings.filter(row=>row.enabled):[]
                    PanelLabel {required property var modelData;width:parent.width;wrapMode:Text.Wrap;
                        textFormat:Text.PlainText;
                        text:modelData.action+" · "+modelData.chord+" · "+modelData.scope+
                            (modelData.appId?" · "+modelData.appId:"")}
                }
            }
        }
        Column {
            visible:controller.page==="General";width:parent.width;spacing:14
            Image {source:"reference-icons/settings.svg";width:70;height:70;sourceSize:Qt.size(140,140)}
            PanelLabel {text:controller.service.system.system || "System information unavailable";width:parent.width;
                wrapMode:Text.WordWrap;font.pixelSize:Theme.textSize(18);font.weight:Font.DemiBold}
            PanelLabel {text:"Desktop · "+(controller.service.system.desktop || "Wayland");width:parent.width;
                wrapMode:Text.WordWrap}
        }
        ScreenSaverPane {visible:controller.page==="Screen Saver";width:parent.width;
            service:controller.shell.screenSaverPreferences || standaloneSaverPreferences;
            onPreviewRequested:if(controller.shell.previewScreenSaver)controller.shell.previewScreenSaver()}
        WallpaperSettingsPane {visible:controller.page==="Wallpaper";active:controller.visible && visible;
            width:parent.width}
        InputSettingsPane {visible:controller.page==="Input Devices";active:controller.visible && visible;
            width:parent.width}
        PrivacySecurityPane {
            visible:controller.page==="Privacy & Security";width:parent.width
            active:controller.visible && visible
        }
        Column {
            visible:controller.page==="Sound";width:parent.width;spacing:12
            SoundControl {width:parent.width;shell:controller.shell}
            SettingsToggle {objectName:"settings-control-mute";width:parent.width;text:"Mute";
                checked:controller.shell.audioState.muted;enabled:controller.shell.audioState.available;
                onClicked:controller.shell.audioState.toggleMute()}
            PanelLabel {text:"Output";font.weight:Font.DemiBold}
            Repeater {
                model:controller.shell.audioState.outputs
                ControlRow {required property var modelData;width:parent.width;
                    text:modelData.nickname || modelData.description || modelData.name;
                    selected:controller.shell.audioState.sink===modelData;
                    onClicked:controller.shell.audioState.selectOutput(modelData)}
            }
            PanelLabel {visible:controller.shell.audioState.outputs.length===0;text:"No output devices available";
                color:Theme.colors.muted}
            PanelLabel {text:"Input";font.weight:Font.DemiBold}
            Repeater {model:controller.shell.audioState.inputs
                ControlRow {required property var modelData;width:parent.width;
                    text:modelData.nickname || modelData.description || modelData.name;
                    selected:controller.shell.audioState.source===modelData;
                    onClicked:controller.shell.audioState.selectInput(modelData)}
            }
            Loader {width:parent.width;active:controller.shell.audioState.inputAvailable;
                sourceComponent:Component {AudioDeviceControl {node:controller.shell.audioState.source}}}
            PanelLabel {text:"Applications";font.weight:Font.DemiBold;
                visible:controller.shell.audioState.streams.length>0}
            Repeater {model:controller.shell.audioState.streams;AudioDeviceControl {required property var modelData;
                    node:modelData}}
            ControlRow {objectName:"settings-control-advanced-sound-settings";width:parent.width;
                text:"Advanced Sound Settings…";detail:"Input devices and per-application volume";
                onClicked:AppLaunch.run(["pavucontrol"])}
        }
        Column {
            visible:controller.page==="Displays";width:parent.width;spacing:14
            Repeater {
                model:Quickshell.screens
                Rectangle {
                    required property var modelData
                    width:parent.width;height:86;radius:10;color:Theme.colors.surface;border.color:Theme.hairline
                    SystemGlyph {x:16;y:22;name:"screen";width:40;height:35;ink:Theme.colors.accent}
                    Column {x:72;y:20;spacing:8
                        PanelLabel {text:modelData.name;font.weight:Font.DemiBold}
                        PanelLabel {text:modelData.width+" × "+modelData.height+" points";color:Theme.colors.muted}
                    }
                }
            }
            Loader {width:parent.width;height:item?item.implicitHeight:0;
                active:controller.visible && controller.page==="Displays";
                sourceComponent:Component{BrightnessControl {width:body.width}}}
            Loader {width:parent.width;height:item?item.implicitHeight:0;
                active:controller.visible && controller.page==="Displays";
                sourceComponent:Component {DisplaySettingsPane {width:body.width}}}
        }
        Loader {width:parent.width;height:item?item.implicitHeight:0;
            active:controller.visible && controller.page==="Internet Accounts";
            sourceComponent:Component {CalendarAccountsPane {width:body.width}}}
        Column {
            visible:controller.page==="Notifications";width:parent.width;spacing:12
            PanelLabel {text:"Show notification previews"}
            DesktopComboBox {objectName:"settings-control-show-notification-previews";width:parent.width;model:["Always","When Unlocked","Never"];currentIndex:["always","when_unlocked","never"].indexOf(controller.service.notificationsPreferences.preview);enabled:controller.service.available && !controller.interactionBusy;Accessible.name:"Show notification previews";onActivated:index=>controller.service.setNotificationPreference("preview",["always","when_unlocked","never"][index])}
            PanelLabel {width:parent.width;wrapMode:Text.WordWrap;text:"Never hides message content and actions while keeping the source application and time visible. Previews while locked also require system permission.";font.pixelSize:Theme.textSize(11);color:Theme.colors.muted}
            SettingsToggle {objectName:"settings-control-do-not-disturb";width:parent.width;text:"Do Not Disturb";
                detail:"Silence banners while keeping notifications in Notification Centre";
                checked:controller.shell.notifications.dnd;enabled:controller.shell.notifications.available;
                onClicked:controller.shell.notifications.command({action:"dnd",enabled:checked})}
            Repeater {model:controller.shell.notifications.applications
                Column {required property var modelData;width:parent.width;spacing:5
                    PanelLabel {width:parent.width;text:modelData.name;textFormat:Text.PlainText;
                        font.weight:Font.DemiBold}
                    DesktopComboBox {width:parent.width;model:["Banners and history","History only","Off"];currentIndex:["banners","silent","off"].indexOf(controller.shell.notifications.policies[parent.modelData.key] || "banners");Accessible.name:parent.modelData.name+" notification policy";onActivated:index=>controller.shell.notifications.command({action:"policy",app:parent.modelData.key,policy:["banners","silent","off"][index]})}
                }
            }
            ControlRow {objectName:"settings-control-open-notification-centre";width:parent.width;
                text:"Open Notification Centre";
                detail:controller.shell.notifications.history.length+" saved notifications";
                onClicked:{controller.visible=false;controller.shell.showMenu("Date");}}
            PanelLabel {width:parent.width;wrapMode:Text.WordWrap;
                text:controller.shell.notifications.available?"Notifications are available.":
                    "Connecting to notifications…";color:Theme.colors.muted}
            PanelLabel {visible:controller.shell.notifications.error!=="";width:parent.width;wrapMode:Text.WordWrap;
                text:controller.shell.notifications.error;color:Theme.colors.muted}
        }
        Loader {
            width:parent.width;height:item?item.height:0
            active:controller.visible && ["Wi-Fi","Bluetooth"].includes(controller.page)
            sourceComponent:Component {ConnectivityPanel {width:body.width;kind:controller.page;
                    controls:controller.shell.systemState;embedded:true}}
        }
        Loader {width:parent.width;height:item?item.implicitHeight:0;
            active:controller.visible && controller.page==="VPN";
            sourceComponent:Component {VpnPanel {width:body.width;service:controller.shell.vpn}}}
        SettingsSearchPane { controller: scroller.controller }
    }
}
