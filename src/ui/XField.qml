import QtQuick
import QtQuick.Controls
import "."

TextField {
    id: control
    implicitHeight: 40
    font.family: Theme.fontFamily
    font.pixelSize: 13
    color: Theme.fg
    placeholderTextColor: Qt.alpha(Theme.fg, 0.45)
    selectionColor: Theme.accent
    selectedTextColor: Theme.primaryText
    leftPadding: 12
    rightPadding: 12
    selectByMouse: true
    background: Rectangle {
        radius: Theme.radiusSmall
        color: Theme.dark ? Qt.darker(Theme.panel, 1.18) : Theme.bg
        border.width: control.activeFocus ? 2 : 1
        border.color: control.activeFocus ? Theme.accent : Theme.line
    }
}
