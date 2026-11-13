import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import "."

// Text button with an optional leading icon. Use `iconOnly` only where the
// icon alone is unambiguous (favorite star, copy); the text becomes a tooltip.
Button {
    id: control
    property bool primary: false
    property bool danger: false
    property bool quiet: false
    property bool compact: false
    property bool large: false
    property bool iconOnly: false
    property bool busy: false
    property string imageSource: ""
    property string iconName: ""
    readonly property color labelColor: primary ? Theme.primaryText : danger ? Theme.danger : Theme.fg
    implicitHeight: large ? 52 : compact ? 34 : 40
    implicitWidth: iconOnly ? implicitHeight : Math.ceil(contentItem.implicitWidth) + (large ? 44 : compact ? 24 : 32)
    Layout.minimumWidth: iconOnly ? implicitHeight : Math.min(implicitWidth, 120)
    Layout.preferredWidth: implicitWidth
    padding: 0
    hoverEnabled: true
    focusPolicy: Qt.StrongFocus
    opacity: enabled ? 1 : 0.4
    // Implicit sizes only flow upwards (children -> row -> button), so a
    // narrow button elides its label instead of re-laying itself out.
    contentItem: Item {
        implicitWidth: row.implicitWidth
        implicitHeight: row.implicitHeight
        RowLayout {
            id: row
            anchors.centerIn: parent
            width: Math.min(implicitWidth, parent.width)
            spacing: control.large ? 10 : 8
            BusyIndicator {
                visible: control.busy
                running: visible
                Layout.preferredWidth: control.large ? 22 : 16
                Layout.preferredHeight: Layout.preferredWidth
            }
            XIcon {
                visible: !control.busy && !!control.iconName && !control.imageSource
                name: control.iconName
                size: control.large ? 20 : control.compact ? 15 : 17
                inverse: control.primary && !Theme.primaryLight
                darkInk: control.primary && Theme.primaryLight
            }
            Image {
                visible: !!control.imageSource
                source: control.imageSource
                Layout.preferredWidth: 20
                Layout.preferredHeight: 20
                sourceSize.width: 48
                fillMode: Image.PreserveAspectFit
            }
            Text {
                id: label
                objectName: "buttonLabel"
                visible: !control.iconOnly && control.text.length > 0
                text: control.text
                color: control.labelColor
                font.family: Theme.fontFamily
                font.pixelSize: control.large ? 16 : control.compact ? 12 : 13
                font.weight: control.primary || control.large ? Font.DemiBold : Font.Medium
                elide: Text.ElideRight
                Layout.fillWidth: true
                Layout.preferredWidth: Math.ceil(implicitWidth) + 1
                Layout.maximumWidth: Layout.preferredWidth
            }
        }
    }
    background: Rectangle {
        radius: control.large ? Math.min(Theme.radius + 2, 14) : Theme.radiusSmall
        color: control.primary
               ? (control.down ? Qt.darker(Theme.primary, 1.12) : control.hovered ? Qt.lighter(Theme.primary, 1.08) : Theme.primary)
               : control.quiet
                 ? (control.down ? Theme.subtle : control.hovered ? Qt.alpha(Theme.subtle, 0.7) : "transparent")
                 : (control.down ? Qt.darker(Theme.subtle, 1.1) : control.hovered ? Qt.lighter(Theme.subtle, Theme.dark ? 1.15 : 1.02) : Qt.alpha(Theme.subtle, Theme.glass ? 0.6 : 0.85))
        border.width: control.visualFocus ? 2 : (control.danger && !control.primary ? 1 : 0)
        border.color: control.visualFocus ? Theme.accent : Qt.alpha(Theme.danger, 0.45)
        Behavior on color { enabled: Theme.motion; ColorAnimation { duration: 90 } }
    }
    ToolTip.visible: control.iconOnly && (hovered || visualFocus) && control.text.length > 0
    ToolTip.delay: 400
    ToolTip.text: control.text
    Accessible.name: control.text || control.iconName
}
