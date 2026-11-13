import QtQuick
import QtQuick.Controls
import "."

// On/off toggle in the app's colors.
Switch {
    id: control
    padding: 0
    implicitWidth: 42
    implicitHeight: 28
    spacing: 0
    focusPolicy: Qt.StrongFocus
    indicator: Rectangle {
        implicitWidth: 42
        implicitHeight: 24
        x: control.leftPadding
        y: (control.height - height) / 2
        radius: 12
        color: control.checked ? Theme.primary : Theme.subtle
        border.width: control.visualFocus ? 2 : 1
        border.color: control.visualFocus ? Theme.accent : (control.checked ? Theme.primary : Theme.line)
        Behavior on color { enabled: Theme.motion; ColorAnimation { duration: 120 } }
        Rectangle {
            width: 18
            height: 18
            radius: 9
            y: 3
            x: control.checked ? parent.width - width - 3 : 3
            color: control.checked ? Theme.primaryText : (Theme.dark ? Theme.fg : "#ffffff")
            border.width: Theme.dark || control.checked ? 0 : 1
            border.color: Theme.line
            Behavior on x { enabled: Theme.motion; NumberAnimation { duration: 120; easing.type: Easing.OutCubic } }
        }
    }
    contentItem: Item {}
}
