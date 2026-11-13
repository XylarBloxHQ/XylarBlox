import QtQuick
import QtQuick.Controls
import "."

// Sidebar destination. Icon only by default (the name shows as a tooltip);
// `showLabel` adds the name next to the icon.
AbstractButton {
    id: control
    property string iconName: "house"
    property bool selected: false
    property bool attention: false
    property bool showLabel: false
    implicitHeight: 44
    hoverEnabled: true
    focusPolicy: Qt.StrongFocus
    Accessible.role: Accessible.PageTab
    Accessible.name: text
    ToolTip.visible: !showLabel && (hovered || visualFocus)
    ToolTip.delay: 300
    ToolTip.text: text
    background: Rectangle {
        radius: Theme.radiusSmall
        color: control.selected ? Qt.alpha(Theme.accent, Theme.dark ? 0.16 : 0.12)
                                : control.hovered ? Qt.alpha(Theme.subtle, 0.7) : "transparent"
        border.width: control.visualFocus ? 2 : 0
        border.color: Theme.accent
        Behavior on color { enabled: Theme.motion; ColorAnimation { duration: 90 } }
        // Active-page marker on the left edge.
        Rectangle {
            visible: control.selected
            width: 3
            height: 18
            radius: 2
            x: -1
            anchors.verticalCenter: parent.verticalCenter
            color: Theme.accent
        }
    }
    contentItem: Item {
        XIcon {
            id: icon
            x: control.showLabel ? 12 : (parent.width - width) / 2
            anchors.verticalCenter: parent.verticalCenter
            name: control.iconName
            size: 20
            opacity: control.selected ? 1 : 0.85
        }
        Text {
            visible: control.showLabel
            anchors.left: icon.right
            anchors.leftMargin: 12
            anchors.right: dot.left
            anchors.rightMargin: 8
            anchors.verticalCenter: parent.verticalCenter
            text: control.text
            color: control.selected ? Theme.fg : Qt.alpha(Theme.fg, 0.78)
            font.family: Theme.fontFamily
            font.pixelSize: 13
            font.weight: control.selected ? Font.DemiBold : Font.Normal
            elide: Text.ElideRight
        }
        Rectangle {
            id: dot
            width: 7
            height: 7
            radius: 4
            x: control.showLabel ? parent.width - width - 12 : parent.width - width - 6
            y: control.showLabel ? (parent.height - height) / 2 : 6
            color: Theme.accent
            visible: control.attention
        }
    }
}
