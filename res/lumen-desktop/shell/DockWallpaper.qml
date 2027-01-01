import QtQuick
import QtQuick.Effects
Item {
    required property var controller
    required property var wallpaperState
    required property var surface
    Image {
        id: backdrop
        width: (controller.screen ? controller.screen.width : 1440)
        height: (controller.screen ? controller.screen.height : 1000)
        source: {
            const row = wallpaperState.outputs.find(item => controller.screen && item.name === controller.screen.name);
            return row && row.image && !row.fallback ? "file://" + encodeURI(row.image).replace(/#/g,
                "%23").replace(/\?/g, "%3F") : Qt.resolvedUrl("wallpaper.png");
        }
        fillMode: Image.PreserveAspectCrop
        visible: false
    }
    ShaderEffectSource {
        id: slice
        sourceItem: backdrop
        sourceRect: Qt.rect(((controller.screen ? controller.screen.width : 1440) - controller.width) / 2,
            (controller.screen ? controller.screen.height : 1000) - controller.shelfThickness - 7,
                surface.width, controller.shelfThickness)
        width: surface.width
        height: controller.shelfThickness
        visible: false
    }
    Rectangle {
        id: roundedMask
        width: surface.width
        height: controller.shelfThickness
        radius: 22
        layer.enabled: GraphicsInfo.api !== GraphicsInfo.Software
        visible: false
    }
    MultiEffect {
        anchors.fill: parent
        source: slice
        blurEnabled: true
        blurMax: 32
        blur: 0.7
        maskEnabled: true
        maskSource: roundedMask
        autoPaddingEnabled: false
    }
}
