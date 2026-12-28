import QtQuick

Column {
    required property Item view
    width: parent.width
    anchors.horizontalCenter: parent.horizontalCenter
    y: Math.round(view.height * 0.092)
    spacing: -6 * view.unit
    Text {
        anchors.horizontalCenter: parent.horizontalCenter
        width: Math.max(1, view.width - 48 * view.unit)
        horizontalAlignment: Text.AlignHCenter
        elide: Text.ElideRight
        textFormat: Text.PlainText
        text: Qt.formatDate(view.now, Qt.locale().dateFormat(Locale.LongFormat).replace("dddd", "ddd"))
        font.family: "Interlude Variable"; font.pixelSize: 24 * view.unit; font.weight: Font.DemiBold
        color: "#d8e7ee"
    }
    Text {
        anchors.horizontalCenter: parent.horizontalCenter
        width: Math.max(1, view.width - 48 * view.unit)
        horizontalAlignment: Text.AlignHCenter
        fontSizeMode: Text.Fit
        minimumPixelSize: Math.round(54 * view.unit)
        textFormat: Text.PlainText
        objectName: "clock"
        text: Qt.formatTime(view.now, Qt.locale().timeFormat(Locale.ShortFormat))
        font.family: "Interlude Variable"; font.pixelSize: Math.round(122 * view.unit); font.weight: Font.Medium
        color: "#c7e1e9"
        renderType: Text.CurveRendering
    }
}
