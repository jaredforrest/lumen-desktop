import QtQuick

QtObject {
    id: root
    required property url source
    property var initialProperties: ({})
    property Item visualParent: null
    property bool requested: false
    property bool initialized: false
    readonly property var item: loader.item
    signal failed(string message)
    function get() {
        if (!loader.source.toString()) loader.setSource(source, initialProperties);
        loader.active = true;
        if (loader.status === Loader.Error || !loader.item) {
            failed("The window could not be opened.");
            return null;
        }
        if (visualParent) loader.item.parent = visualParent;
        return loader.item;
    }
    // URL loading keeps hidden applications and their imports out of shell startup.
    property Loader loader: Loader { active: false }
    onRequestedChanged: if (initialized && requested) get()
    Component.onCompleted: { initialized = true; if (requested) get(); }
}
