import QtQuick
import "."

// Vendored Lucide icon. On primary fills, `inverse` draws it white and
// `darkInk` draws it dark, whatever the theme.
Item {
    id: control
    property string name: "package"
    property int size: 18
    property bool inverse: false
    property bool darkInk: false
    implicitWidth: size
    implicitHeight: size
    Image {
        anchors.fill: parent
        sourceSize.width: control.size * 2
        sourceSize.height: control.size * 2
        source: !control.name ? "" : "qrc:/icons/" + (control.inverse ? "inverse/" : control.darkInk || !Theme.dark ? "light/" : "dark/") + control.name + ".svg"
        fillMode: Image.PreserveAspectFit
        smooth: true
    }
    Accessible.ignored: true
}
