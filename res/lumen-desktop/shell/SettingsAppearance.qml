import QtQuick
import QtQuick.Controls
import QtQuick.Window
import Quickshell

Column {
    required property var controller
    visible:controller.page==="Appearance";width:parent.width;spacing:14
    Rectangle {
        width:parent.width;height:145;radius:12;color:Theme.colors.surface;border.color:Theme.hairline
        Row {
            x:14;y:14;width:parent.width-28;spacing:12
            Repeater {
                model:["light","dark","black","auto"]
                AbstractButton {
                    required property string modelData
                    width:(parent.width-36)/4;height:116;
                    enabled:controller.service.available && !controller.interactionBusy
                    objectName:"settings-appearance-"+modelData
                    Accessible.name:modelData==="auto"?"Automatic appearance":modelData+" appearance"
                    onClicked:controller.service.setPreference("mode",modelData)
                    contentItem:Column {
                        spacing:9
                        Rectangle {
                            width:parent.width;height:82;radius:8;clip:true;
                            color:modelData==="black"?"#000000":modelData==="dark"?"#27272a":"#f1f1f4"
                            Rectangle {visible:modelData==="auto";x:parent.width/2;width:parent.width/2;
                                height:parent.height;color:"#27272a"}
                            Rectangle {x:8;y:10;width:parent.width-16;height:8;radius:3;
                                color:["dark","black"].includes(modelData)?"#636368":"#c6c6cd"}
                            Rectangle {x:8;y:26;width:parent.width*.27;height:45;radius:4;
                                color:["dark","black"].includes(modelData)?"#424248":"#d8d8df"}
                            Rectangle {x:parent.width*.4;y:28;width:parent.width*.5;height:6;radius:2;color:"#b1b1b9"}
                            Rectangle {x:parent.width*.4;y:40;width:parent.width*.4;height:6;radius:2;color:"#b1b1b9"}
                            Rectangle {anchors.fill:parent;radius:8;color:"transparent";
                                border.width:controller.service.preferences.mode===modelData?3:1;
                                border.color:controller.service.preferences.mode===modelData?Theme.colors.accent:
                                    Theme.outline}
                        }
                        PanelLabel {width:parent.width;
                            text:modelData==="auto"?"Auto":modelData==="dark"?"Dark":modelData==="black"?"Black":
                                "Light";horizontalAlignment:Text.AlignHCenter;font.pixelSize:Theme.textSize(12)}
                    }
                    background:Rectangle {color:"transparent";
                        border.color:parent.activeFocus?Theme.colors.accent:"transparent";radius:8}
                }
            }
        }
    }
    Rectangle {
        objectName:"settings-accent-colour";activeFocusOnTab:true;width:parent.width;
        height:accentChoices.y+accentChoices.height+14;radius:10;color:Theme.colors.surface;border.color:Theme.hairline
        PanelLabel {id:accentTitle;x:14;y:12;width:parent.width-28;wrapMode:Text.Wrap;text:"Accent colour"}
        Flow {
            id:accentChoices;x:14;y:accentTitle.y+accentTitle.height+12;width:parent.width-28;spacing:12
            Repeater {
                model:[{key:"graphite",color:"#8e8e93"},{key:"blue",color:"#007aff"},{key:"purple",color:"#a855c7"},
                    {key:"pink",color:"#ee5d9b"},{key:"red",color:"#ff453a"},{key:"orange",color:"#ff9f0a"},
                    {key:"yellow",color:"#ffd60a"},{key:"green",color:"#30b65c"}]
                AbstractButton {
                    required property var modelData
                    width:24;height:24;enabled:controller.service.available && !controller.interactionBusy
                    objectName:"settings-accent-"+modelData.key
                    Accessible.name:modelData.key+" accent"
                    onClicked:controller.service.setPreference("accent",modelData.key)
                    background:Rectangle {radius:12;color:parent.modelData.color;
                        border.width:controller.service.preferences.accent===parent.modelData.key || parent.activeFocus?
                            3:0;border.color:Theme.colors.text}
                }
            }
        }
    }
    Rectangle {
        objectName:"settings-icon-style-card";width:parent.width;
        height:iconStyleDescription.y+iconStyleDescription.height+14;radius:10;color:Theme.colors.surface;
        border.color:Theme.hairline
        PanelLabel {id:iconStyleTitle;x:14;y:12;width:parent.width-28;wrapMode:Text.Wrap;text:"Icon style"}
        Flow {
            id:iconStyleChoices;objectName:"settings-icon-style-choices";x:14;
            y:iconStyleTitle.y+iconStyleTitle.height+12;width:parent.width-28;spacing:8
            Repeater {
                model:[{key:"default",label:"Default"},{key:"auto",label:"Automatic"},{key:"dark",label:"Dark"}]
                AbstractButton {
                    required property var modelData
                    width:Math.min(parent.width,Math.max(90,iconChoiceLabel.implicitWidth+20));
                    height:Math.max(29,iconChoiceLabel.implicitHeight+12)
                    enabled:controller.service.available && !controller.interactionBusy
                    objectName:"settings-icon-choice-"+modelData.key
                    Accessible.name:modelData.label+" icon style"
                    onClicked:controller.service.setPreference("iconAppearance",modelData.key)
                    contentItem:PanelLabel {id:iconChoiceLabel;wrapMode:Text.Wrap;elide:Text.ElideNone;
                        text:parent.modelData.label;horizontalAlignment:Text.AlignHCenter;
                        verticalAlignment:Text.AlignVCenter;font.pixelSize:Theme.textSize(12);
                        color:(controller.service.preferences.iconAppearance || "auto")===parent.modelData.key?
                            Theme.colors.selectedText:Theme.colors.text}
                    background:Rectangle {radius:6;
                        color:(controller.service.preferences.iconAppearance || "auto")===parent.modelData.key?
                            Theme.colors.accent:Theme.colors.field;
                        border.color:parent.activeFocus?Theme.colors.accent:"transparent"}
                }
            }
        }
        PanelLabel {id:iconStyleDescription;objectName:"settings-icon-style-description";x:14;
            y:iconStyleChoices.y+iconStyleChoices.height+10;width:parent.width-28;wrapMode:Text.WordWrap;
            font.pixelSize:Theme.textSize(11);color:Theme.colors.muted;
            text:"Automatic follows appearance. Apps without a dark icon keep their original artwork."}
    }
    PanelLabel {width:parent.width;wrapMode:Text.WordWrap;
        text:controller.service.preferences.mode==="auto"?
            "Automatic appearance changes at sunrise and sunset in London.":
            "Automatic sunrise and sunset switching is paused while this appearance is selected.";
        color:Theme.colors.muted;font.pixelSize:Theme.textSize(12)}
    PanelLabel {width:parent.width;wrapMode:Text.WordWrap;
        text:"Sunrise "+Qt.formatDateTime(new Date(controller.service.appearance.sunrise || 0),"h:mm AP")+
            "   ·   Sunset "+Qt.formatDateTime(new Date(controller.service.appearance.sunset || 0),"h:mm AP");
        color:Theme.colors.muted;font.pixelSize:Theme.textSize(12)}
}
