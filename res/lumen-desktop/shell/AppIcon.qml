import QtQuick

Image {
    id: root
    property url iconSource
    property string fallbackName: ""
    readonly property bool monogram: fallbackName.length > 0 && !calendarFallback &&
        (failed || !String(desiredSource) || String(desiredSource) === String(Qt.resolvedUrl("icons/application.svg")))
    Rectangle {
        visible: root.monogram
        anchors.centerIn: parent
        width: parent.width * 0.86; height: width; radius: width * 0.24
        readonly property int hue: root.fallbackName ?
            (root.fallbackName.charCodeAt(0)*47 + root.fallbackName.length*17)%360 : 0
        gradient: Gradient {
            GradientStop { position: 0; color: Qt.hsla(parentTile.hue/360,0.68,0.54,1) }
            GradientStop { position: 1; color: Qt.hsla(parentTile.hue/360,0.8,0.31,1) }
        }
        id: parentTile
        Text { anchors.centerIn:parent; text:root.fallbackName.trim().charAt(0).toUpperCase()
            font.family:Theme.font; font.weight:Font.DemiBold;
            font.pixelSize:Math.max(1,parent.width*0.61); color:"white" }
    }
    property date calendarDate: new Date()
    readonly property string variantName: {
        const match=String(iconSource).match(/\/reference-icons\/(calendar|notes|reminders)\.(png|svg)$/);
        return match ? match[1] : "";
    }
    readonly property bool usingDarkVariant: variantName !== "" && (Theme.iconAppearance === "dark" ||
            (Theme.iconAppearance === "auto" && Theme.dark))
    readonly property url desiredSource: usingDarkVariant ? Qt.resolvedUrl("reference-icons/dark/"+variantName+".svg") :
        iconSource
    readonly property string referencePrefix: String(Qt.resolvedUrl("reference-icons/"))
    readonly property url cachedSource: String(desiredSource).startsWith(referencePrefix)
        && Theme.cachedReferenceIcons.includes(String(desiredSource).substring(referencePrefix.length))
        ? String(desiredSource) + ".png" : desiredSource
    property bool cacheFailed: false
    property bool failed: false
    readonly property bool calendarFallback:failed && variantName === "calendar"
    onDesiredSourceChanged: { failed = false; cacheFailed = false; }
    source: monogram || calendarFallback ? "" : failed || String(desiredSource)==="" ?
        Qt.resolvedUrl("icons/application.svg") :
        cacheFailed ? desiredSource : cachedSource
    onStatusChanged: if (status === Image.Error && !failed) {
        const expected=String(desiredSource);
        Qt.callLater(()=>{
            if(root.status!==Image.Error || String(root.desiredSource)!==expected)return;
            if(!root.cacheFailed && String(root.cachedSource)!==String(root.desiredSource))root.cacheFailed=true;
            else root.failed=true;
        });
    }

    // Magnification and fractional output scales shrink the same texture by
    // different amounts. Linear filtering alone undersamples curved edges and
    // fine details. Mipmaps keep those transitions stable without recolouring
    // or adding a mask around the original artwork.
    mipmap: true
    smooth: true
    fillMode: Image.PreserveAspectFit
    sourceSize.width: 192
    sourceSize.height: 192

    Rectangle {
        visible:root.calendarFallback
        x:root.width*3/68;y:root.height*3/68
        width:root.width*62/68;height:root.height*62/68;radius:root.width*15/68
        color:root.usingDarkVariant?"#45454b":"#f5f5f7"
        border.color:root.usingDarkVariant?"#6c6c74":"#b9b9c1";border.width:Math.max(1,root.width/68)
    }

    // Both appearances of Calendar are background-only assets. Keep its live
    // labels here so Dock and launcher always render the complete icon.
    Text {
        visible: root.variantName === "calendar"
        anchors.horizontalCenter: parent.horizontalCenter
        y: parent.height * 0.14
        text: root.calendarDate.toLocaleDateString(Qt.locale(), "ddd")
        font.family: Theme.font; font.pixelSize: parent.height * 0.17; font.weight: Font.DemiBold
        color: root.usingDarkVariant ? "#f16d68" : "#b93931"
    }
    Text {
        visible: root.variantName === "calendar"
        anchors.horizontalCenter: parent.horizontalCenter
        y: parent.height * 0.29
        text: root.calendarDate.toLocaleDateString(Qt.locale(), "d")
        font.family: Theme.font; font.pixelSize: parent.height * 0.55
        color: root.usingDarkVariant ? "#f5f5f7" : "#171717"
    }
}
