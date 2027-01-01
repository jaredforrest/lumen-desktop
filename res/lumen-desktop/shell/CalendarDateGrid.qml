import QtQuick
import QtQuick.Controls
import "CalendarLogic.js" as CalendarLogic

Grid {
    id: dateGrid
    required property var card
    visible: !card.detailsOnly && !card.agendaOnly
    objectName: "calendar-grid"
    width: parent.width
    columns: 7
    rowSpacing: 5
    focus: card.compact
    activeFocusOnTab: true
    Accessible.role: Accessible.Pane
    Accessible.name: "Calendar, " + Qt.formatDateTime(card.selected, "dddd d MMMM yyyy")
    Keys.onPressed: event => {
        if (card.moveDate(event.key))
            event.accepted = true;
    }
    Repeater {
        model: CalendarLogic.weekdayNames(Qt.locale(), card.firstDayOfWeek, Locale.ShortFormat)
        PanelLabel {
            required property string modelData
            width: parent.width / 7
            height: Math.max(18, implicitHeight)
            text: modelData
            horizontalAlignment: Text.AlignHCenter
            color: Theme.colors.muted
            font.pixelSize: card.textSize(11)
        }
    }
    Repeater {
        model: 7 * card.weekCount
        delegate: AbstractButton {
            id: cell
            objectName: valid ? "calendar-day-" + card.iso(dateValue) : ""
            required property int index
            width: parent.width / 7
            height: card.dayDiameter + 4
            readonly property int day: index - CalendarLogic.offset(card.month, card.firstDayOfWeek) + 1
            readonly property bool valid: day > 0 && day <= new Date(card.month.getFullYear(),
                card.month.getMonth() + 1, 0).getDate()
            readonly property date dateValue: new Date(card.month.getFullYear(), card.month.getMonth(), day)
            readonly property bool current: valid && card.iso(dateValue) === card.iso(card.today)
            readonly property bool selected: valid && card.iso(dateValue) === card.iso(card.selected)
            readonly property color dayFill: current ? (
                card.monochrome ? Theme.colors.muted : Theme.calendarTodayFill) : selected ? (card.monochrome ?
                    Theme.colors.muted : Theme.colors.accent) : hovered ? Theme.colors.hover : "transparent"
            enabled: valid && !card.busy
            activeFocusOnTab: false
            Accessible.role: Accessible.Button
            Accessible.checkable: true
            Accessible.checked: selected
            Accessible.name: valid ? Qt.formatDateTime(dateValue,
                "dddd d MMMM yyyy") + (current ? ", today" : "") + (selected ? ", selected" : "") + (
                card.dayEvents(dateValue).length ? ", " + card.dayEvents(dateValue).length + " events" : "") : ""
            property var activationDate: null
            // A midnight refresh disables the delegate and cancels its press.
            onPressed: {
                activationDate = new Date(dateValue);
                card.dayHeld = true;
            }
            onPressedChanged: if (!pressed) {
                card.dayHeld = false;
                Qt.callLater(card.syncToday);
            }
            onCanceled: activationDate = null
            onClicked: {
                const day = activationDate || new Date(dateValue);
                activationDate = null;
                card.selectDate(day);
                dateGrid.forceActiveFocus();
            }
            background: Item {
                Rectangle {
                    anchors.horizontalCenter: parent.horizontalCenter
                    width: card.dayDiameter
                    height: card.dayDiameter
                    radius: width / 2
                    color: cell.dayFill
                    border.width: cell.activeFocus || (dateGrid.activeFocus && cell.selected) ? 2 : 0
                    border.color: Theme.colors.text
                }
                Row {
                    anchors.horizontalCenter: parent.horizontalCenter
                    y: card.dayDiameter + 2
                    spacing: 2
                    visible: cell.valid
                    Repeater {
                        model: cell.valid ? card.dayColors(cell.dateValue) : []
                        Rectangle {
                            required property string modelData
                            width: 3
                            height: 3
                            radius: 2
                            color: card.monochrome ? Theme.colors.muted : modelData
                        }
                    }
                }
            }
            contentItem: PanelLabel {
                height: card.dayDiameter
                text: cell.valid ? cell.day : ""
                color: cell.current && !card.monochrome ? Theme.calendarTodayText :
                    cell.current || cell.selected ? Theme.textOnOpaqueFill(cell.dayFill) : Theme.colors.text
                font.pixelSize: card.textSize(12)
                horizontalAlignment: Text.AlignHCenter
                verticalAlignment: Text.AlignTop
                topPadding: 5
            }
        }
    }
}
