import QtQuick

QtObject {
    id: root
    required property url source
    property var initialProperties: ({})
    readonly property var item: loader.item
    signal failed(string message)
    function get() {
        if (!loader.source.toString()) loader.setSource(source, initialProperties);
        loader.active = true;
        if (loader.status === Loader.Error || !loader.item) {
            failed("The window could not be opened.");
            return null;
        }
        return loader.item;
    }
    // URL loading keeps hidden applications and their imports out of shell startup.
    property Loader loader: Loader { active: false }
}
