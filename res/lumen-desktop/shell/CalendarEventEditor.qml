import QtQuick
import QtQuick.Controls

Column {
    id: editor
    required property var card
    property alias calendarChoiceField: calendarChoice
    property alias editTitleField: editTitle
    property alias editLocationField: editLocation
    property alias allDayField: allDay
    property alias editStartField: editStart
    property alias editEndField: editEnd
    property alias editNotesField: editNotes
    component CalendarField: DesktopTextField {
        height: Math.max(30, card.textSize(12) + 16)
        font.family: Theme.font
        font.pixelSize: card.textSize(12)
        color: Theme.colors.text
        placeholderTextColor: Theme.colors.muted
        selectionColor: (card.monochrome ? Theme.colors.muted : Theme.colors.accent)
        selectedTextColor: Theme.colors.selectedText
        background: Rectangle {
            radius: 6
            color: Theme.colors.field
            border.color: parent.activeFocus ? (
                card.monochrome ? Theme.colors.muted : Theme.colors.accent) : Theme.hairline
        }
    }
    visible: card.editing
    x: 18
    y: 18
    width: parent.width - 36
    spacing: 8
    PanelLabel {
        text: card.editEvent ? (card.editEvent.recurring ? "Edit this occurrence" : "Edit event") : "New event"
        font.weight: Font.DemiBold
    }
    PanelLabel {
        text: "Calendar"
        color: Theme.colors.muted
        font.pixelSize: card.textSize(11)
    }
    DesktopComboBox {
        id: calendarChoice
        width: parent.width
        model: card.writableCalendars
        textRole: "name"
        enabled: !card.busy && !card.editEvent
        Accessible.name: "Event calendar"
    }
    CalendarField {
        id: editTitle
        width: parent.width
        placeholderText: "Event title"
        enabled: !card.busy
        Accessible.name: "Event title"
        selectByMouse: true
    }
    CalendarField {
        id: editLocation
        width: parent.width
        placeholderText: "Location"
        enabled: !card.busy
        Accessible.name: "Event location"
        selectByMouse: true
    }
    SettingsToggle {
        id: allDay
        width: parent.width
        height: 36
        text: "All day"
        enabled: !card.busy
        onClicked: {
            if (checked) {
                editStart.text = editStart.text.slice(0, 10);
                editEnd.text = editEnd.text.slice(0, 10);
            } else {
                editStart.text = editStart.text.slice(0, 10) + "T09:00";
                editEnd.text = editEnd.text.slice(0, 10) + "T10:00";
            }
        }
    }
    PanelLabel {
        width: parent.width
        wrapMode: Text.WordWrap
        text: allDay.checked ? "All-day dates include the final day." : "Times in " + card.calendarTimeZone
        color: Theme.colors.muted
        font.pixelSize: card.textSize(11)
    }
    DateTimeField {
        id: editStart
        width: parent.width
        label: "Starts"
        allDay: allDay.checked
        enabled: !card.busy
    }
    DateTimeField {
        id: editEnd
        width: parent.width
        label: "Ends"
        allDay: allDay.checked
        enabled: !card.busy
    }
    ScrollView {
        width: parent.width
        height: 90
        clip: true
        TextArea {
            id: editNotes
            font.family: Theme.font
            font.pixelSize: card.textSize(12)
            color: Theme.colors.text
            placeholderTextColor: Theme.colors.muted
            selectionColor: (card.monochrome ? Theme.colors.muted : Theme.colors.accent)
            selectedTextColor: Theme.colors.selectedText
            background: Rectangle {
                radius: 6
                color: Theme.colors.field
                border.color: parent.activeFocus ? (
                    card.monochrome ? Theme.colors.muted : Theme.colors.accent) : Theme.hairline
            }
            placeholderText: "Notes"
            enabled: !card.busy
            wrapMode: TextEdit.Wrap
            Accessible.name: "Event notes"
            selectByMouse: true
        }
    }
    PanelLabel {
        visible: !!card.error
        width: parent.width
        wrapMode: Text.WordWrap
        text: card.error
        textFormat: Text.PlainText
        color: Theme.colors.muted
        font.pixelSize: card.textSize(11)
    }
    Row {
        width: parent.width
        spacing: 8
        DialogButton {
            width: (parent.width - 8) / 2
            text: "Cancel"
            enabled: !card.busy
            onClicked: {
                card.editing = false;
                card.error = "";
            }
        }
        DialogButton {
            width: (parent.width - 8) / 2
            text: card.busy ? "Saving…" : "Save"
            primary: true
            enabled: !card.busy
            onClicked: card.saveEvent()
        }
    }
}
