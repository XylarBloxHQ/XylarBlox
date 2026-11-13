import QtQuick
import "."

// Initial of a saved public identity.
Rectangle {
    property string name: ""
    property int size: 36
    width: size
    height: size
    radius: size / 2
    color: Qt.alpha(Theme.accent, Theme.dark ? 0.22 : 0.16)
    Text {
        anchors.centerIn: parent
        text: (parent.name || "?").substring(0, 1).toUpperCase()
        color: Theme.accent
        font.family: Theme.fontFamily
        font.pixelSize: parent.size * 0.44
        font.weight: Font.Bold
    }
}
