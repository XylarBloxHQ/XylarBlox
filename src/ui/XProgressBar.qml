import QtQuick
import QtQuick.Controls
import "."

// Thin progress bar. Indeterminate only when no measured value exists.
ProgressBar {
    id: bar
    background: Rectangle {
        implicitHeight: 6
        radius: 3
        color: Theme.subtle
    }
    contentItem: Item {
        implicitHeight: 6
        clip: true
        Rectangle {
            visible: !bar.indeterminate
            width: bar.visualPosition * parent.width
            height: parent.height
            radius: 3
            color: Theme.primary
            Behavior on width {
                enabled: Theme.motion
                NumberAnimation { duration: 220; easing.type: Easing.OutCubic }
            }
        }
        Rectangle {
            id: sweep
            visible: bar.indeterminate
            width: parent.width * 0.3
            height: parent.height
            radius: 3
            color: Theme.primary
            NumberAnimation on x {
                running: bar.indeterminate && bar.visible
                loops: Animation.Infinite
                from: -sweep.width
                to: bar.width
                duration: 1300
            }
        }
    }
}
