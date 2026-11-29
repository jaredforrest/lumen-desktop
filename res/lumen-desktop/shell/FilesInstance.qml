import QtQuick

QtObject {
    id: root
    required property var shell
    property FilesState state: FilesState {}
    property FilesWindow window: FilesWindow { shell: root.shell; service: root.state }
}
