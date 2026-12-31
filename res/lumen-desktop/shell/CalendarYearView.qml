import QtQuick
import QtQuick.Controls

import "CalendarLogic.js" as CalendarLogic

Grid {
    id: yearView
    required property var controller
    readonly property var calendar: controller.calendarState
    required property var viewport
    visible:controller.view==="Year";y:controller.viewStart;width:parent.width;height:parent.height-y;columns:3;
    rowSpacing:12;columnSpacing:20
    Repeater {model:12
        delegate:Item {id:mini;required property int index;width:(yearView.width-40)/3;
            height:Math.max((parent.height-36)/4,controller.yearTitleHeight+6*controller.yearDayHeight)
            readonly property date first:new Date(controller.selected.getFullYear(),index,1)
            PanelLabel {text:Qt.formatDateTime(mini.first,"MMMM");color:Theme.errorText;
                font.pixelSize:Theme.textRole("subheading");font.weight:Font.Medium}
            Grid {y:controller.yearTitleHeight;width:parent.width;columns:7;
                onPositioningComplete:Qt.callLater(viewport.revealFocus)
                Repeater {model:42;delegate:AbstractButton {required property int index;width:mini.width/7;
                        height:(mini.height-controller.yearTitleHeight)/6
                    readonly property int number:index-CalendarLogic.offset(mini.first,Qt.locale().firstDayOfWeek)+1
                    readonly property bool valid:number>0 && number<=new Date(mini.first.getFullYear(),mini.index+1,
                        0).getDate()
                    enabled:valid
                    contentItem:PanelLabel {text:parent.valid?parent.number:"";horizontalAlignment:Text.AlignHCenter;
                        font.pixelSize:Theme.textRole("caption");
                        color:calendar.iso(new Date(mini.first.getFullYear(),mini.index,parent.number))===calendar.iso(
                            calendar.today)?Theme.errorText:Theme.colors.text}
                    onClicked:{controller.choose(new Date(mini.first.getFullYear(),mini.index,number));
                        controller.view="Month";}
                }}
            }
        }
    }
}
