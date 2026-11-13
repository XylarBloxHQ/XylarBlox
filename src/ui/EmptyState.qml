import QtQuick
import QtQuick.Layouts
import "."

// Calm placeholder with an optional next step.
XCard {
    id: empty
    property string iconName: "library-big"
    property string heading: ""
    property string description: ""
    property alias actions: actionRow.data
    Layout.fillWidth: true
    padding: 32
    spacing: 10
    XIcon {
        name: empty.iconName
        size: 26
        Layout.alignment: Qt.AlignHCenter
    }
    XLabel {
        text: empty.heading
        color: Theme.fg
        font.pixelSize: 15
        font.weight: Font.DemiBold
        Layout.alignment: Qt.AlignHCenter
    }
    XLabel {
        visible: text.length > 0
        text: empty.description
        Layout.fillWidth: true
        Layout.maximumWidth: 460
        Layout.alignment: Qt.AlignHCenter
        horizontalAlignment: Text.AlignHCenter
    }
    RowLayout {
        id: actionRow
        visible: children.length > 0
        Layout.alignment: Qt.AlignHCenter
        Layout.topMargin: 6
        spacing: 8
    }
}
